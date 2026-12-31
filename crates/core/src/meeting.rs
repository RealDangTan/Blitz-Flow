//! A meeting is two recordings, the microphone and what the computer plays, merged into one conversation. A sound file
//! brought in from elsewhere is kept the same way, as a meeting in one room.
use crate::{asr::Word, tr};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub me: bool,
    pub at: f32,
    pub text: String,
}

/// Up to 0.1.5 the Vietnamese names themselves were saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Who {
    #[serde(alias = "Bạn")]
    Me,
    #[serde(alias = "Bên kia")]
    Them,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Todo {
    pub text: String,
    pub who: Who,
    #[serde(default)]
    pub done: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Meeting {
    pub id: u64,
    /// Empty until the AI names it; the screens then go by the time of day.
    pub title: String,
    pub secs: f32,
    /// In person: one microphone hears everybody, so every line stands under `me` and has no name.
    pub room: bool,
    /// Brought in as a file, whose name is the title.
    pub file: bool,
    /// The name that file had.
    pub from: String,
    /// Times the app was closed since this last got further.
    pub tries: u8,
    pub lines: Vec<Line>,
    /// Seconds each side spoke in each of 36 equal slices.
    pub me: Vec<f32>,
    pub them: Vec<f32>,
    pub summary: String,
    pub todos: Vec<Todo>,
    /// Still being turned into text.
    pub busy: bool,
    pub error: String,
}

const SLICES: usize = 36;
/// Seconds after which somebody who never pauses gets a new line, at the end of a sentence. Only in a file: it may be a
/// lecture of an hour.
const LONG: f32 = 20.0;

/// The two sides, as the transcript for the AI calls them.
pub fn me() -> &'static str {
    tr("You", "Bạn")
}
pub fn them() -> &'static str {
    tr("Them", "Bên kia")
}

fn slices(w: &[Word], secs: f32) -> Vec<f32> {
    let mut o = vec![0.0; SLICES];
    for x in w {
        let i = ((x.s / secs.max(0.1) * SLICES as f32) as usize).min(SLICES - 1);
        o[i] += (x.e - x.s).max(0.12);
    }
    o
}

impl Meeting {
    pub fn fill(&mut self, me: &[Word], them: &[Word], secs: f32) {
        self.secs = secs;
        self.me = slices(me, secs);
        self.them = slices(them, secs);
        let mut all: Vec<(bool, &Word)> = me.iter().map(|w| (true, w)).chain(them.iter().map(|w| (false, w))).collect();
        all.sort_by(|a, b| a.1.s.total_cmp(&b.1.s));
        // each side's words form a line until it pauses for 1.2 s or the other side gets a whole line in
        let mut lines: Vec<(Line, f32)> = vec![];
        for (side, w) in all {
            let n = lines.len();
            let open = (n.saturating_sub(2)..n).rev().find(|&k| lines[k].0.me == side && w.s - lines[k].1 < 1.2).filter(|&k| !(self.file && w.s - lines[k].0.at > LONG && lines[k].0.text.ends_with(['.', '?', '!', '…', '。', '？', '！', '।', '؟'])));
            match open {
                Some(k) => {
                    lines[k].0.text.push(' ');
                    lines[k].0.text.push_str(&w.t);
                    lines[k].1 = w.e;
                }
                None => lines.push((Line { me: side, at: w.s, text: w.t.clone() }, w.e)),
            }
        }
        self.lines = lines.into_iter().map(|l| l.0).collect();
    }
    pub fn transcript(&self) -> String {
        let name = |l: &Line| if self.room { String::new() } else { format!("{}: ", if l.me { me() } else { them() }) };
        self.lines.iter().map(|l| format!("[{}:{:02}] {}{}", l.at as u32 / 60, l.at as u32 % 60, name(l), l.text)).collect::<Vec<_>>().join("\n")
    }
    pub fn apply(&mut self, v: &serde_json::Value) {
        if let Some(t) = v["title"].as_str().filter(|t| !self.file && !t.trim().is_empty()) {
            self.title = t.trim().chars().take(60).collect();
        }
        self.summary = v["summary"].as_str().unwrap_or("").trim().into();
        self.todos = v["todos"].as_array().into_iter().flatten().filter_map(|t| Some(Todo { text: t["text"].as_str()?.trim().into(), who: if matches!(t["who"].as_str(), Some("Them" | "Bên kia")) { Who::Them } else { Who::Me }, done: false })).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(t: &str, s: f32) -> Word {
        Word { t: t.into(), s, e: s + 0.3, v: 0.5 }
    }
    #[test]
    fn weaves_two_sides_into_turns() {
        let mut m = Meeting::default();
        m.fill(&[w("chào", 0.0), w("anh", 0.4), w("vâng", 5.2), w("được", 9.0)], &[w("chào", 2.0), w("em,", 2.4), w("làm", 5.0), w("nhé", 5.5)], 10.0);
        let l: Vec<_> = m.lines.iter().map(|l| (l.me, l.text.as_str())).collect();
        assert_eq!(l, [(true, "chào anh"), (false, "chào em,"), (false, "làm nhé"), (true, "vâng"), (true, "được")]);
        assert_eq!(m.me.len(), 36);
        assert!(m.transcript().starts_with("[0:00] You: chào anh\n[0:02] Them: chào em,"));
        m.apply(&serde_json::json!({"title": "Họp", "summary": "Xong.", "todos": [{"text": "Gửi", "who": "Them"}, {"who": "x"}]}));
        assert_eq!((m.title.as_str(), m.todos.len(), m.todos[0].who), ("Họp", 1, Who::Them));
        m.room = true;
        assert!(m.transcript().starts_with("[0:00] chào anh\n"));
        m.fill(&[], &[], 0.0);
        assert!(m.lines.is_empty());
    }
    #[test]
    fn a_file_keeps_its_name_and_a_long_speech_gets_lines() {
        let mut m = Meeting { room: true, file: true, title: "Bài 1".into(), ..Default::default() };
        let all: Vec<Word> = (0..100).map(|i| w(if i % 7 == 6 { "xong." } else { "nói" }, i as f32 * 0.5)).collect();
        m.fill(&all, &[], 50.0);
        assert_eq!(m.lines.iter().map(|l| l.at).collect::<Vec<_>>(), [0.0, 21.0, 42.0]);
        m.apply(&serde_json::json!({"title": "Họp", "summary": "Xong."}));
        assert_eq!((m.title.as_str(), m.summary.as_str()), ("Bài 1", "Xong."));
        m.file = false;
        m.fill(&all, &[], 50.0);
        assert_eq!(m.lines.len(), 1);
    }
}

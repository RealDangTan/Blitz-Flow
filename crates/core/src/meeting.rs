//! A meeting is two recordings, the microphone and what the computer plays, merged into one conversation. A sound file
//! brought in from elsewhere is kept the same way, as a meeting in one room.
use crate::{asr::Word, llm::Voices, tr};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub me: bool,
    pub at: f32,
    pub text: String,
    /// Which of the recording's `names` says it, counted from 1. 0: nobody knows.
    #[serde(default)]
    pub by: u8,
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
    /// In person: one microphone hears everybody, so every line stands under `me`, and only the AI can tell who says it.
    pub room: bool,
    /// Who speaks in a room, as the AI guessed or the user wrote. One name: nobody else was found. None: nobody looked.
    pub names: Vec<String>,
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
    /// Its sound is kept and can be played.
    pub audio: bool,
    pub error: String,
}

const SLICES: usize = 36;
/// Seconds after which somebody who never pauses gets a new line, at the end of a sentence. Only in a file: it may be a
/// lecture of an hour.
const LONG: f32 = 20.0;
/// Words after which a piece ends even without a comma.
const PIECE: usize = 15;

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

/// Ends a sentence, in any of the languages.
const STOPS: [char; 9] = ['.', '?', '!', '…', '。', '？', '！', '।', '؟'];
const COMMAS: [char; 7] = [',', ';', ':', '，', '、', '；', '،'];

/// The pieces as the AI gets them.
pub fn numbered(p: &[(usize, Line)]) -> String {
    p.iter().enumerate().map(|(i, (_, l))| format!("{}| {}", i + 1, l.text)).collect::<Vec<_>>().join("\n")
}

/// Reads who speaks each of `n` pieces out of the AI's answer: the names, and for each piece the number of one.
pub fn turns(v: &Value, n: usize) -> Option<(Vec<String>, Vec<u8>)> {
    let names: Vec<String> = v["speakers"].as_array()?.iter().map(|s| s.as_str().map(|s| s.trim().chars().take(40).collect::<String>()).filter(|s| !s.is_empty())).collect::<Option<_>>()?;
    let mut all: Vec<(usize, u8)> = v["turns"].as_array()?.iter().filter_map(|t| Some((t[0].as_u64()? as usize, u8::try_from(t[1].as_u64()?).ok()?))).filter(|t| (1..=n).contains(&t.0) && (1..=names.len()).contains(&(t.1 as usize))).collect();
    all.sort_by_key(|t| t.0);
    let first = all.first()?.1;
    let mut by = vec![first; n];
    for (from, who) in all {
        by[from - 1..].fill(who);
    }
    Some((names, by))
}

impl Meeting {
    /// The lines cut wherever somebody else may have begun, each with the number of its line. When a piece was said is
    /// reckoned from the letters before it: the times of single words are not kept.
    pub fn pieces(&self) -> Vec<(usize, Line)> {
        let mut out = vec![];
        for (i, l) in self.lines.iter().enumerate() {
            let all = l.text.chars().count().max(1) as f32;
            let end = self.lines.get(i + 1).map_or(self.secs, |n| n.at);
            // what follows a line may be silence; nobody speaks slower than this
            let long = (end - l.at).clamp(0.0, all * 0.09);
            let (mut done, mut text, mut n) = (0, String::new(), 0);
            let mut words = l.text.split_whitespace().peekable();
            while let Some(w) = words.next() {
                if n > 0 {
                    text.push(' ');
                }
                text.push_str(w);
                n += 1;
                if n == PIECE || words.peek().is_none() || w.ends_with(STOPS) || w.ends_with(COMMAS) {
                    let len = text.chars().count() + 1;
                    out.push((i, Line { me: l.me, at: l.at + long * done as f32 / all, text: std::mem::take(&mut text), by: l.by }));
                    (done, n) = (done + len, 0);
                }
            }
        }
        out
    }
    /// Gives every piece to its speaker and joins what one of them says in a row. Names nobody speaks under are left out.
    pub fn tell_apart(&mut self, names: &[String], by: &[u8]) {
        let p = self.pieces();
        if p.len() != by.len() {
            return;
        }
        let used: Vec<u8> = (1..=names.len() as u8).filter(|k| by.contains(k)).collect();
        self.names = used.iter().map(|k| names[*k as usize - 1].clone()).collect();
        let mut lines: Vec<(usize, Line)> = vec![];
        for ((i, l), k) in p.into_iter().zip(by) {
            let by = used.iter().position(|u| u == k).map_or(0, |n| n as u8 + 1);
            match lines.last_mut() {
                Some((j, last)) if *j == i && last.by == by => {
                    last.text.push(' ');
                    last.text.push_str(&l.text);
                }
                _ => lines.push((i, Line { by, ..l })),
            }
        }
        self.lines = lines.into_iter().map(|l| l.1).collect();
    }
    pub fn voices(&self) -> Voices {
        if !self.room { Voices::Sides } else if self.names.len() > 1 { Voices::Named } else { Voices::Room }
    }
    pub fn fill(&mut self, me: &[Word], them: &[Word], secs: f32) {
        self.secs = secs;
        self.names.clear();
        self.me = slices(me, secs);
        self.them = slices(them, secs);
        let mut all: Vec<(bool, &Word)> = me.iter().map(|w| (true, w)).chain(them.iter().map(|w| (false, w))).collect();
        all.sort_by(|a, b| a.1.s.total_cmp(&b.1.s));
        // each side's words form a line until it pauses for 1.2 s or the other side gets a whole line in
        let mut lines: Vec<(Line, f32)> = vec![];
        for (side, w) in all {
            let n = lines.len();
            let open = (n.saturating_sub(2)..n).rev().find(|&k| lines[k].0.me == side && w.s - lines[k].1 < 1.2).filter(|&k| !(self.file && w.s - lines[k].0.at > LONG && lines[k].0.text.ends_with(STOPS)));
            match open {
                Some(k) => {
                    lines[k].0.text.push(' ');
                    lines[k].0.text.push_str(&w.t);
                    lines[k].1 = w.e;
                }
                None => lines.push((Line { me: side, at: w.s, text: w.t.clone(), by: 0 }, w.e)),
            }
        }
        self.lines = lines.into_iter().map(|l| l.0).collect();
    }
    pub fn transcript(&self) -> String {
        let name = |l: &Line| match self.voices() {
            Voices::Sides => format!("{}: ", if l.me { me() } else { them() }),
            Voices::Named => self.names.get((l.by as usize).wrapping_sub(1)).map_or(String::new(), |n| format!("{n}: ")),
            Voices::Room => String::new(),
        };
        self.lines.iter().map(|l| format!("[{}:{:02}] {}{}", l.at as u32 / 60, l.at as u32 % 60, name(l), l.text)).collect::<Vec<_>>().join("\n")
    }
    pub fn apply(&mut self, v: &Value) {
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
    fn the_ai_tells_the_people_in_one_recording_apart() {
        let text = |t: &str, at| Line { me: true, at, text: t.into(), by: 0 };
        let mut m = Meeting { room: true, file: true, secs: 60.0, lines: vec![text("Alo, em chào anh ạ. Ừ chào em. Kết quả có rồi", 0.0), text("thế à?", 9.0)], ..Default::default() };
        let p = m.pieces();
        assert_eq!(p.iter().map(|p| (p.0, p.1.text.as_str())).collect::<Vec<_>>(), [(0, "Alo,"), (0, "em chào anh ạ."), (0, "Ừ chào em."), (0, "Kết quả có rồi"), (1, "thế à?")]);
        assert!(p.windows(2).all(|w| w[0].1.at < w[1].1.at) && p[3].1.at < 4.5, "{p:?}");
        assert!(numbered(&p).starts_with("1| Alo,\n2| em chào"));
        // a name nobody speaks under, numbers out of range and out of order
        let v = serde_json::json!({"speakers": ["Y tá", "Ai đó", " Anh Tấn "], "turns": [[1, 1], [5, 3], [3, 3], [4, 1], [9, 1], [2, 7], "x"]});
        let (names, by) = turns(&v, p.len()).unwrap();
        assert_eq!(by, [1, 1, 3, 1, 3]);
        m.tell_apart(&names, &by);
        assert_eq!(m.names, ["Y tá", "Anh Tấn"]);
        assert_eq!(m.lines.iter().map(|l| (l.by, l.text.as_str())).collect::<Vec<_>>(), [(1, "Alo, em chào anh ạ."), (2, "Ừ chào em."), (1, "Kết quả có rồi"), (2, "thế à?")]);
        assert!(m.transcript().starts_with("[0:00] Y tá: Alo, em chào anh ạ.\n"), "{}", m.transcript());
        assert_eq!(m.voices(), Voices::Named);
        // told apart once more, by somebody who hears only one person: the words stay
        m.tell_apart(&["Diễn giả".into()], &vec![1; m.pieces().len()]);
        assert_eq!((m.voices(), m.lines.len()), (Voices::Room, 4));
        assert!(m.transcript().starts_with("[0:00] Alo"));
        for bad in [serde_json::json!({}), serde_json::json!({"speakers": ["A"], "turns": []}), serde_json::json!({"speakers": [1], "turns": [[1, 1]]}), serde_json::json!({"speakers": [], "turns": [[1, 1]]})] {
            assert!(turns(&bad, 3).is_none(), "{bad}");
        }
        // nothing but a long breath
        m.lines = vec![text(&"a ".repeat(40), 0.0)];
        assert_eq!(m.pieces().len(), 3);
        assert!(Meeting::default().pieces().is_empty());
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

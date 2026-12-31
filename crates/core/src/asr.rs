//! Speech to words with TinyASR: works out the language, decodes while you speak, and checks for dropped speech.
use crate::{packs::{self, PACKS, SHARED}, tr};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tinyasr::{Event, Models, Options, Session, Transcription};

const SR: usize = 16_000;
/// Silence added after the audio. Without it the model can drop the last word (tinyasr issue 107).
const TAIL: usize = SR * 9 / 10;

/// Listen for whichever of the user's languages it is.
pub const AUTO: &str = "auto";

/// One word with its loudness (0 quiet, 1 loud, relative to the rest of the utterance).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub t: String,
    pub s: f32,
    pub e: f32,
    #[serde(default)]
    pub v: f32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Transcript {
    pub lang: String,
    pub words: Vec<Word>,
}

impl Transcript {
    pub fn text(&self) -> String {
        self.words.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// Loads each model the first time it is needed, so nobody pays for a language they do not speak.
pub struct Engine {
    /// What came with the app.
    base: PathBuf,
    /// Languages fetched later. May be the same folder.
    more: PathBuf,
    threads: usize,
    loaded: Mutex<HashMap<&'static str, Arc<Models>>>,
    lid: Mutex<Option<Arc<tinyasr::lid::Model>>>,
}

/// Every file that can belong to TinyASR.
fn names() -> impl Iterator<Item = String> {
    SHARED.into_iter().map(|s| s.0.to_string()).chain(PACKS.iter().map(|p| p.name()))
}

impl Engine {
    pub fn new(base: impl AsRef<Path>, more: impl AsRef<Path>) -> Self {
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).div_ceil(2).clamp(1, 4);
        Self { base: base.as_ref().into(), more: more.as_ref().into(), threads, loaded: Mutex::default(), lid: Mutex::default() }
    }
    /// Files this engine cannot work without.
    pub fn missing(&self) -> Vec<String> {
        SHARED.into_iter().map(|s| s.0.to_string()).chain([format!("{}.tzf", packs::BASE)]).filter(|f| self.path(f).is_none()).collect()
    }
    pub fn more(&self) -> &Path {
        &self.more
    }
    /// Where a file is, if it is anywhere.
    pub fn path(&self, name: &str) -> Option<PathBuf> {
        [&self.more, &self.base].into_iter().map(|d| d.join(name)).find(|f| f.is_file())
    }
    fn shared(&self, name: &str) -> PathBuf {
        self.path(name).unwrap_or_else(|| self.base.join(name))
    }
    pub fn has(&self, lang: &str) -> bool {
        packs::of(lang).is_some_and(|p| self.path(&p.name()).is_some())
    }
    /// Bytes on disk.
    pub fn size(&self) -> u64 {
        names().filter_map(|n| self.path(&n)?.metadata().ok()).map(|m| m.len()).sum()
    }
    /// Deletes all of it. The error names what would not go.
    pub fn forget(&self) -> Result<(), String> {
        self.keep_only(&[]);
        *self.lid.lock().unwrap_or_else(|e| e.into_inner()) = None;
        for n in names() {
            for d in [&self.more, &self.base] {
                std::fs::remove_file(d.join(&n)).ok();
            }
        }
        let left: Vec<String> = names().filter(|n| self.path(n).is_some()).collect();
        if left.is_empty() { Ok(()) } else { Err(tr!("Could not delete {}.", "Không xóa được {}.", left.join(", "))) }
    }
    pub fn models(&self, lang: &str) -> Result<Arc<Models>, String> {
        let p = packs::of(lang).ok_or(tr("There is no such language.", "Không có ngôn ngữ này."))?;
        let mut g = self.loaded.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = g.get(p.file) {
            return Ok(m.clone());
        }
        let f = self.path(&p.name()).ok_or(tr("This language is not downloaded yet. Open Settings, Spoken languages.", "Chưa tải ngôn ngữ này. Mở Cài đặt, Ngôn ngữ."))?;
        let mut m = Models::load_file(f, self.shared("silero_vad.onnx")).map_err(|e| format!("{}: {e}", p.name()))?;
        m.set_threads(self.threads);
        m.set_para_file(Some(&self.shared("tinypar.tpar"))).ok();
        let m = Arc::new(m);
        g.insert(p.file, m.clone());
        Ok(m)
    }
    /// Frees every model none of these languages use; each takes about 100 MB.
    pub fn keep_only(&self, langs: &[String]) {
        self.loaded.lock().unwrap_or_else(|e| e.into_inner()).retain(|f, _| langs.iter().any(|l| packs::of(l).is_some_and(|p| p.file == *f)));
    }
    /// Deletes the fetched files that none of these languages use.
    pub fn drop_unused(&self, langs: &[String]) {
        self.keep_only(langs);
        for p in PACKS.iter().filter(|p| p.file != packs::BASE && !langs.iter().any(|l| p.langs.contains(&l.as_str()))) {
            for d in [&self.more, &self.base] {
                std::fs::remove_file(d.join(p.name())).ok();
            }
        }
    }
    fn lid(&self) -> Result<Arc<tinyasr::lid::Model>, String> {
        let mut g = self.lid.lock().unwrap_or_else(|e| e.into_inner());
        if g.is_none() {
            let mut m = tinyasr::lid::Model::from_file(self.shared("tinylid.bin")).map_err(|e| format!("tinylid: {e}"))?;
            m.set_threads(self.threads);
            m.set_vad(&std::fs::read(self.shared("silero_vad.onnx")).map_err(|e| e.to_string())?)?;
            *g = Some(Arc::new(m));
        }
        Ok(g.clone().unwrap())
    }
    /// The language of this audio, out of the ones the user speaks. English has to be clearly English: a Vietnamese
    /// sentence full of tech words stays Vietnamese.
    pub fn pick(&self, audio: &[f32], want: &str, langs: &[String]) -> String {
        if want != AUTO {
            return want.into();
        }
        let have: Vec<&str> = langs.iter().map(String::as_str).filter(|l| self.has(l)).collect();
        if have.len() < 2 {
            return have.first().copied().unwrap_or("en").into();
        }
        // a long recording may begin with silence, which has no language
        let from = if audio.len() > 30 * SR { speech(audio).first().map_or(0, |s| (s.0 * SR as f32) as usize) } else { 0 };
        let x = tinyasr::lid::first_30s(&audio[from.min(audio.len())..], 16_000);
        let hear = |c: &[&str]| self.lid().ok().and_then(|m| m.detect(x, c));
        let others: Vec<&str> = have.iter().copied().filter(|l| *l != "en").collect();
        match hear(&have) {
            Some((l, p)) if l == "en" && p < 0.7 => if others.len() == 1 { others[0].into() } else { hear(&others).map_or(others[0].into(), |r| r.0) },
            Some((l, _)) => l,
            None => others[0].into(),
        }
    }
    pub fn transcribe(&self, audio: &[f32], want: &str, langs: &[String], hot: &[String]) -> Result<Transcript, String> {
        let audio = &level(audio)[..];
        let lang = self.pick(audio, want, langs);
        let m = self.models(&lang)?;
        let mut d = Decoder::new(&m, &lang, hot)?;
        d.push(audio);
        Ok(d.finish(audio))
    }
}

/// Quiet microphones cost words, so speech is brought to a common level first.
pub fn level(audio: &[f32]) -> Vec<f32> {
    let g = gain(audio);
    audio.iter().map(|v| (v * g).clamp(-1.0, 1.0)).collect()
}

/// Gain that puts the louder parts at about -17 dBFS. Never lowers, never lifts more than 12x (that would be noise).
pub fn gain(audio: &[f32]) -> f32 {
    let mut e: Vec<f32> = audio.chunks(640).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    if e.is_empty() {
        return 1.0;
    }
    e.sort_by(f32::total_cmp);
    let loud = e[(e.len() - 1) * 9 / 10];
    if loud < 0.002 { 1.0 } else { (0.14 / loud).clamp(1.0, 12.0) }
}

fn phrases(hot: &[String]) -> Vec<&str> {
    hot.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect()
}

/// Decodes finished sentences while the speaker goes on, so only the last one is left to do at release.
pub struct Decoder<'m> {
    m: &'m Models,
    lang: String,
    hot: Vec<String>,
    t: Transcription<'m>,
    words: Vec<tinyasr::Word>,
}

impl<'m> Decoder<'m> {
    pub fn new(m: &'m Models, lang: &str, hot: &[String]) -> Result<Self, String> {
        let mut t = Transcription::new(m, lang, tinyasr::DEFAULT_BEAM)?;
        t.set_context_phrases(&phrases(hot), 0.0);
        Ok(Self { m, lang: lang.into(), hot: hot.to_vec(), t, words: vec![] })
    }
    pub fn push(&mut self, x: &[f32]) {
        self.t.push(x);
        while let Some(w) = self.t.next() {
            self.words.extend(w);
        }
    }
    /// `audio` is everything that was pushed.
    pub fn finish(mut self, audio: &[f32]) -> Transcript {
        self.t.push(&vec![0.0; TAIL]);
        self.t.finish();
        while let Some(w) = self.t.next() {
            self.words.extend(w);
        }
        self.recover(audio);
        let mut words: Vec<Word> = Vec::with_capacity(self.words.len());
        for w in &mut self.words {
            // Spanish sometimes comes with line breaks inside a word
            if w.text.contains(char::is_whitespace) {
                w.text = w.text.split_whitespace().collect::<Vec<_>>().join(" ");
            }
            match words.last_mut() {
                Some(l) if w.join => {
                    l.t.push_str(&w.text);
                    l.e = w.end;
                }
                _ => words.push(Word { t: w.text.clone(), s: w.start, e: w.end, v: 0.0 }),
            }
        }
        loudness(audio, &mut words);
        Transcript { lang: self.lang, words }
    }
    /// Fast speech can lose a whole stretch (tinyasr issue 91). Any speech with no words on it is decoded again alone.
    fn recover(&mut self, audio: &[f32]) {
        for (a, b) in gaps(&speech(audio), &self.words) {
            let pad = SR / 5;
            let (i, j) = (((a * SR as f32) as usize).saturating_sub(pad), ((b * SR as f32) as usize + pad).min(audio.len()));
            // greedy on purpose: the beam search prefers writing nothing, which is what lost these words
            let Ok(mut t) = Transcription::new(self.m, &self.lang, 1) else { return };
            t.set_context_phrases(&phrases(&self.hot), 0.0);
            t.push(&audio[i..j]);
            t.push(&vec![0.0; TAIL]);
            t.finish();
            let off = i as f32 / SR as f32;
            let mut found: Vec<_> = t.flatten().map(|mut w| { w.start += off; w.end += off; w }).filter(|w| { let c = (w.start + w.end) / 2.0; c > a && c < b }).collect();
            let at = self.words.partition_point(|w| w.start < a);
            trim_seam(&mut found, at.checked_sub(1).map(|k| &self.words[k]), self.words.get(at));
            // a full stop the short decode added in the middle of a sentence
            if let (Some(l), Some(n)) = (found.last_mut(), self.words.get(at)) && n.text.starts_with(char::is_lowercase) {
                l.text = l.text.trim_end_matches(['.', '?', '!']).into();
            }
            self.words.splice(at..at, found);
        }
    }
}

/// Stretches of clear speech (s), from energy: 1 = well above the quiet parts of this recording.
pub(crate) fn speech(audio: &[f32]) -> Vec<(f32, f32)> {
    const N: usize = 640; // 40 ms
    let e: Vec<f32> = audio.chunks(N).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    if e.is_empty() {
        return vec![];
    }
    let mut s = e.clone();
    s.sort_by(f32::total_cmp);
    let (lo, hi) = (s[s.len() / 10], s[s.len() * 9 / 10]);
    let th = (lo + (hi - lo) * 0.25).max(0.004);
    let (mut out, mut start, mut quiet) = (vec![], None, 0);
    for (i, v) in e.iter().chain(std::iter::repeat_n(&0.0, 8)).enumerate() {
        if *v > th {
            start.get_or_insert(i);
            quiet = 0;
        } else if let Some(a) = start {
            quiet += 1;
            if quiet >= 6 {
                out.push((a as f32 * 0.04, (i + 1 - quiet) as f32 * 0.04));
                start = None;
                quiet = 0;
            }
        }
    }
    out
}

/// Between two words (or before the first, after the last): stretches holding at least 0.9 s of speech, pauses not
/// counted, that nobody wrote down.
fn gaps(speech: &[(f32, f32)], words: &[tinyasr::Word]) -> Vec<(f32, f32)> {
    let mut out = vec![];
    let mut from = 0.0f32;
    let ends = words.iter().map(|w| (w.start, w.end)).chain([(f32::MAX, f32::MAX)]);
    for (start, end) in ends {
        let inside: Vec<_> = speech.iter().map(|&(a, b)| (a.max(from), b.min(start))).filter(|(a, b)| b > a).collect();
        if inside.iter().map(|(a, b)| b - a).sum::<f32>() >= 0.9 {
            out.push((inside[0].0, inside[inside.len() - 1].1));
        }
        from = from.max(end);
    }
    out
}

/// The same word at the seam, heard by both passes, is kept once.
fn trim_seam(found: &mut Vec<tinyasr::Word>, before: Option<&tinyasr::Word>, after: Option<&tinyasr::Word>) {
    let same = |a: &tinyasr::Word, b: &tinyasr::Word| {
        let k = |s: &str| s.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        k(&a.text) == k(&b.text) && (a.start - b.start).abs() < 0.6
    };
    if let (Some(b), Some(f)) = (before, found.first()) && same(f, b) {
        found.remove(0);
    }
    if let (Some(a), Some(f)) = (after, found.last()) && same(f, a) {
        found.pop();
    }
}

pub(crate) fn loudness(audio: &[f32], words: &mut [Word]) {
    let db: Vec<f32> = words
        .iter()
        .map(|w| {
            let (i, j) = (((w.s * SR as f32) as usize).min(audio.len()), ((w.e * SR as f32) as usize).min(audio.len()));
            let x = &audio[i.min(j)..j];
            10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).max(1e-9).log10()
        })
        .collect();
    let (lo, hi) = db.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    for (w, d) in words.iter_mut().zip(db) {
        // under 6 dB between quietest and loudest is an even voice: do not blow it up into a false contrast
        w.v = if hi - lo < 0.1 { 0.5 } else { (0.5 + (d - (hi + lo) / 2.0) / (hi - lo).max(6.0)).clamp(0.0, 1.0) };
    }
}

/// Words while you are still speaking, for the listening screen only. The pasted text comes from [`Decoder`].
pub struct Live<'m> {
    s: Session<'m>,
    done: Vec<tinyasr::Word>,
    open: Vec<tinyasr::Word>,
}

impl<'m> Live<'m> {
    pub fn new(m: &'m Models, lang: &str) -> Result<Self, String> {
        Ok(Self { s: Session::new(m, lang, Options { low_cpu: true, ..Default::default() })?, done: vec![], open: vec![] })
    }
    /// Returns true when the words changed.
    pub fn push(&mut self, x: &[f32]) -> bool {
        let ev = self.s.push(x);
        let mut ch = false;
        for e in ev {
            match e {
                Event::Commit(w) => {
                    self.done.extend(w);
                    self.open.clear();
                    ch = true;
                }
                Event::Replace(w) => self.done = w,
                Event::Partial { open, tail } => {
                    self.open = open.into_iter().chain(tail).collect();
                    ch = true;
                }
                Event::Eou { .. } => {}
            }
        }
        ch
    }
    pub fn words(&self, audio: &[f32], last: usize) -> Vec<Word> {
        let all: Vec<_> = self.done.iter().chain(&self.open).collect();
        let mut w: Vec<Word> = all[all.len().saturating_sub(last)..].iter().map(|w| Word { t: w.text.clone(), s: w.start, e: w.end, v: 0.5 }).collect();
        loudness(audio, &mut w);
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(s: f32, e: f32) -> tinyasr::Word {
        tinyasr::Word { text: "x".into(), start: s, end: e, join: false }
    }
    #[test]
    fn finds_speech_nobody_transcribed() {
        assert_eq!(gaps(&[(0.0, 6.0)], &[w(0.1, 1.0), w(1.0, 2.0), w(4.0, 5.5)]), [(2.0, 4.0)]);
        // two short bursts with a pause between them count together
        assert_eq!(gaps(&[(1.0, 1.6), (2.0, 2.5), (3.0, 3.5)], &[w(3.0, 3.5)]), [(1.0, 2.5)]);
        assert_eq!(gaps(&[(0.0, 3.0)], &[]), [(0.0, 3.0)]);
        assert!(gaps(&[(0.0, 0.8)], &[]).is_empty());
        assert!(gaps(&[(0.0, 3.0)], &[w(0.0, 1.0), w(1.5, 2.9)]).is_empty());
    }
    #[test]
    fn deletes_every_file_wherever_it_is() {
        let d = std::env::temp_dir().join(format!("blitz-asr-{}", std::process::id()));
        let (base, more) = (d.join("base"), d.join("more"));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&more).unwrap();
        let e = Engine::new(&base, &more);
        assert_eq!(e.missing().len(), 4);
        // fetched again, they are in the other folder
        for (dir, n) in [(&more, "silero_vad.onnx"), (&more, "tinylid.bin"), (&base, "tinypar.tpar"), (&base, "en-es-it-pt.tzf"), (&more, "vi.tzf"), (&more, "mine.txt")] {
            std::fs::write(dir.join(n), b"1234").unwrap();
        }
        assert!(e.missing().is_empty() && e.has("vi") && e.has("pt") && !e.has("ja"));
        assert_eq!(e.size(), 20);
        e.forget().unwrap();
        assert_eq!((e.size(), e.missing().len()), (0, 4));
        assert!(more.join("mine.txt").is_file());
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn energy_marks_the_loud_part() {
        let mut a = vec![0.0; SR];
        a.extend((0..SR * 2).map(|i| (i as f32 * 0.1).sin() * 0.3));
        a.extend(vec![0.0; SR]);
        let s = speech(&a);
        assert_eq!(s.len(), 1);
        assert!((s[0].0 - 1.0).abs() < 0.1 && (s[0].1 - 3.0).abs() < 0.1, "{s:?}");
        assert!(speech(&[]).is_empty() && speech(&vec![0.0; SR]).is_empty());
    }
}

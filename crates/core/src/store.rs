//! Everything the app remembers: three small files in one folder. History is one line per dictation, so saving a new
//! one never rewrites the old ones.
use crate::{asr::{AUTO, Word}, cloud::Stt, dock::Dock, hotkey::Binds, i18n, llm::{OPENROUTER, Source, Tone}, meeting::Meeting, text::{Pair, Rules}, tr};
use chrono::{Days, Local, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub name: String,
    pub what: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// What the screens are written in, "en" unless the user chose "vi".
    pub ui: String,
    /// "auto", or one of `langs`.
    pub lang: String,
    /// The languages the user speaks. Empty only until the app has started once.
    pub langs: Vec<String>,
    /// Empty: whatever the system uses.
    pub mic: String,
    pub binds: Binds,
    pub dock: Dock,
    /// Show the button when the pointer nears its edge while idle.
    pub show_dock: bool,
    pub rules: Rules,
    /// 0 word for word, 1 light, 2 tidy, 3 shortest. 2 and 3 need the AI.
    pub level: u8,
    pub ai: bool,
    pub ai_from: Source,
    /// The address of the API; `model` and `think_off` belong to it.
    pub api: String,
    pub model: String,
    pub think_off: bool,
    /// The models of the two plans; empty is a small, fast one.
    pub claude: String,
    pub codex: String,
    /// Speech is recognized by `stt` on OpenRouter, not on this device.
    pub cloud: bool,
    pub stt: Stt,
    /// The user deleted TinyASR. An update of the app brings its files back, so this has to be remembered.
    pub no_local: bool,
    /// Meetings are held on this computer, so its sound is recorded too.
    pub meet_online: bool,
    /// App name to tone; "*" is every other app.
    pub tones: BTreeMap<String, Tone>,
    pub templates: Vec<Template>,
    pub autostart: bool,
    /// Days to keep recordings, meetings included, and text; 0 keeps text for ever and recordings not at all.
    pub audio_days: u32,
    pub text_days: u32,
    pub welcomed: bool,
    /// Fetch and install new versions without being asked.
    pub auto_update: bool,
    /// When the release page was last read, in milliseconds.
    pub checked: u64,
    /// The version last installed automatically: never tried twice, in case it does not take.
    pub tried: String,
}

/// What a new user finds, in English and in Vietnamese.
const TEMPLATES: [[(&str, &str); 2]; 3] = [
    [("Polish the text", "Make it clear, correct and concise. Keep the meaning."), ("Trau chuốt", "Sửa câu cho gọn và đúng, giữ nguyên ý.")],
    [("Turn into a prompt", "Turn these loose thoughts into a clear request for an AI."), ("Thành prompt", "Biến ý nói lộn xộn thành yêu cầu rõ ràng cho AI.")],
    [("Translate to English", "Translate into natural English. Keep names as they are."), ("Dịch sang tiếng Anh", "Dịch tự nhiên sang tiếng Anh, giữ nguyên tên riêng.")],
];
fn template((name, what): (&str, &str)) -> Template {
    Template { name: name.into(), what: what.into() }
}

impl Settings {
    /// Puts everything people read into the language of `ui`, with the templates they never changed.
    pub fn speak(&mut self) {
        let vi = self.ui == "vi";
        i18n::speak(vi);
        for t in &mut self.templates {
            if let Some(both) = TEMPLATES.iter().find(|b| b.iter().any(|x| *t == template(*x))) {
                *t = template(both[vi as usize]);
            }
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ui: "en".into(),
            lang: AUTO.into(),
            langs: vec![],
            mic: String::new(),
            binds: Binds::default(),
            dock: Dock::default(),
            show_dock: true,
            rules: Rules::default(),
            level: 1,
            ai: false,
            ai_from: Source::Api,
            api: OPENROUTER.into(),
            model: String::new(),
            think_off: false,
            claude: String::new(),
            codex: String::new(),
            cloud: false,
            stt: Stt::default(),
            no_local: false,
            meet_online: true,
            tones: BTreeMap::new(),
            templates: TEMPLATES.map(|b| template(b[i18n::vi() as usize])).into(),
            autostart: false,
            audio_days: 7,
            text_days: 0,
            welcomed: false,
            auto_update: true,
            checked: 0,
            tried: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    /// Milliseconds since 1970, also its identity.
    pub id: u64,
    pub app: String,
    pub text: String,
    pub words: Vec<Word>,
    pub secs: f32,
    pub lang: String,
    pub ai: bool,
    /// It could not be put into any app and nobody has copied it yet.
    pub loose: bool,
    /// Nothing was recognized. Up to 0.1.5 these were kept; they are no longer shown and go like any other.
    pub failed: bool,
    /// Something was said that nobody could turn into text yet, for one because OpenRouter was out of reach. It can be tried again.
    pub waiting: bool,
    pub audio: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: u64,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub words: u32,
    pub secs: f32,
    pub apps: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Data {
    pub dict: Vec<Pair>,
    pub snips: Vec<Pair>,
    pub notes: Vec<Note>,
    pub meetings: Vec<Meeting>,
    pub days: BTreeMap<NaiveDate, Day>,
    /// What the AI cost, by day and model.
    pub spend: BTreeMap<NaiveDate, BTreeMap<String, Spend>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spend {
    pub calls: u32,
    /// US dollars.
    pub usd: f64,
}

/// This app's own count, by the calendar of this machine.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Bill {
    pub today: f64,
    pub month: f64,
    pub total: f64,
    /// All time, dearest first.
    pub models: Vec<(String, Spend)>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Stats {
    pub total: u32,
    /// The last 30 days, oldest first.
    pub days: Vec<(NaiveDate, u32)>,
    pub per_minute: u32,
    pub streak: u32,
    /// Share of the words in percent, at most the top three and "Other".
    pub apps: Vec<(String, u32)>,
}

pub struct Store {
    dir: PathBuf,
    pub settings: Settings,
    pub data: Data,
    /// Oldest first.
    pub history: Vec<Item>,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn day(ms: u64) -> NaiveDate {
    Local.timestamp_millis_opt(ms as i64).single().unwrap_or_else(Local::now).date_naive()
}

/// Writes beside the file, then swaps: a crash or full disk never leaves half a file.
pub fn save(p: &Path, b: &[u8]) -> std::io::Result<()> {
    let t = p.with_extension("tmp");
    let mut f = std::fs::File::create(&t)?;
    f.write_all(b)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&t, p)
}

/// A file that cannot be read is set aside, not overwritten.
fn load<T: DeserializeOwned + Default>(p: &Path) -> T {
    let Ok(b) = std::fs::read(p) else { return T::default() };
    serde_json::from_slice(&b).unwrap_or_else(|_| {
        std::fs::rename(p, p.with_extension("broken")).ok();
        T::default()
    })
}

impl Store {
    pub fn open(dir: impl AsRef<Path>) -> std::io::Result<Self> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(dir.join("audio"))?;
        let mut settings: Settings = load(&dir.join("settings.json"));
        settings.speak();
        let mut data: Data = load(&dir.join("data.json"));
        for m in &mut data.meetings {
            // whatever still has its sound goes on by itself (`left` in meet.rs)
            if m.busy && !["src", "me.wav", "them.wav"].iter().any(|n| dir.join("audio").join(format!("m{}-{n}", m.id)).exists()) {
                m.busy = false;
                m.error = if m.file { tr("BlitzFlow was closed before it had read this file. Choose the file again.", "App đã tắt trước khi đọc xong file này. Chọn lại file.") } else { tr("BlitzFlow was closed before this recording was written down.", "App đã tắt trước khi viết xong bản ghi này.") }.into();
            }
            // also up to 0.1.5: what the screens now say by themselves, in either language
            if ["Cuộc họp sáng", "Cuộc họp trưa", "Cuộc họp chiều", "Cuộc họp tối"].contains(&m.title.as_str()) {
                m.title.clear();
            }
            if m.error == "Không nghe thấy ai nói." {
                m.error.clear();
            }
        }
        let history = std::fs::read_to_string(dir.join("history.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
        Ok(Self { settings, data, history, dir })
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    pub fn audio(&self, id: u64) -> PathBuf {
        self.dir.join("audio").join(format!("{id}.wav"))
    }
    /// The sound of a meeting, once it is written down.
    pub fn meeting(&self, id: u64) -> PathBuf {
        self.dir.join("audio").join(format!("m{id}.opus"))
    }
    pub fn save_settings(&self) -> std::io::Result<()> {
        save(&self.dir.join("settings.json"), &serde_json::to_vec_pretty(&self.settings)?)
    }
    pub fn save_data(&self) -> std::io::Result<()> {
        save(&self.dir.join("data.json"), &serde_json::to_vec(&self.data)?)
    }
    fn save_history(&self) -> std::io::Result<()> {
        let mut b = vec![];
        for i in &self.history {
            serde_json::to_writer(&mut b, i)?;
            b.push(b'\n');
        }
        save(&self.dir.join("history.jsonl"), &b)
    }
    pub fn add(&mut self, i: Item) -> std::io::Result<()> {
        // text the AI wrote from a selection was not spoken, and what is not text yet has no words
        if i.secs > 0.0 && !i.waiting {
            let n = i.text.split_whitespace().count() as u32;
            let d = self.data.days.entry(day(i.id)).or_default();
            d.words += n;
            d.secs += i.secs;
            *d.apps.entry(i.app.clone()).or_default() += n;
            self.save_data()?;
        }
        let mut b = serde_json::to_vec(&i)?;
        b.push(b'\n');
        std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("history.jsonl"))?.write_all(&b)?;
        self.history.push(i);
        Ok(())
    }
    pub fn paid(&mut self, day: NaiveDate, model: &str, usd: f64) -> std::io::Result<()> {
        let s = self.data.spend.entry(day).or_default().entry(model.into()).or_default();
        s.calls += 1;
        s.usd += usd;
        self.save_data()
    }
    pub fn bill(&self, today: NaiveDate) -> Bill {
        let (mut b, mut by) = (Bill::default(), BTreeMap::<&String, Spend>::new());
        let month = |d: &NaiveDate| d.format("%Y%m").to_string();
        for (d, models) in &self.data.spend {
            for (m, s) in models {
                b.total += s.usd;
                b.today += if *d == today { s.usd } else { 0.0 };
                b.month += if month(d) == month(&today) { s.usd } else { 0.0 };
                let e = by.entry(m).or_default();
                e.calls += s.calls;
                e.usd += s.usd;
            }
        }
        b.models = by.into_iter().map(|(m, s)| (m.clone(), s)).collect();
        b.models.sort_by(|a, b| b.1.usd.total_cmp(&a.1.usd));
        b
    }
    pub fn edit(&mut self, id: u64, f: impl FnOnce(&mut Item)) -> std::io::Result<()> {
        if let Some(i) = self.history.iter_mut().rev().find(|i| i.id == id) {
            f(i);
            self.save_history()?;
        }
        Ok(())
    }
    pub fn remove(&mut self, id: u64) -> std::io::Result<()> {
        std::fs::remove_file(self.audio(id)).ok();
        self.history.retain(|i| i.id != id);
        self.save_history()
    }
    /// Drops what is past its keeping time.
    pub fn purge(&mut self, now: u64) -> std::io::Result<()> {
        const DAY: u64 = 86_400_000;
        let (a, t) = (now.saturating_sub(self.settings.audio_days as u64 * DAY), now.saturating_sub(self.settings.text_days as u64 * DAY));
        let mut ch = false;
        if self.settings.text_days > 0 {
            for i in self.history.iter().filter(|i| i.id < t && i.audio) {
                std::fs::remove_file(self.audio(i.id)).ok();
            }
            let n = self.history.len();
            self.history.retain(|i| i.id >= t);
            ch = n != self.history.len();
        }
        let dir = self.dir.join("audio");
        for i in self.history.iter_mut().filter(|i| i.audio && i.id < a) {
            std::fs::remove_file(dir.join(format!("{}.wav", i.id))).ok();
            i.audio = false;
            ch = true;
        }
        // without its sound nothing is left to turn into text
        self.history.retain(|i| i.audio || !i.waiting);
        let old: Vec<u64> = self.data.meetings.iter_mut().filter(|m| m.audio && m.id < a).map(|m| { m.audio = false; m.id }).collect();
        if !old.is_empty() {
            old.iter().for_each(|id| { std::fs::remove_file(self.meeting(*id)).ok(); });
            self.save_data()?;
        }
        if ch { self.save_history() } else { Ok(()) }
    }
    /// Newest first. Finds words with or without Vietnamese marks.
    pub fn find(&self, q: &str, skip: usize, n: usize) -> Vec<&Item> {
        let q = plain(q.trim());
        self.history.iter().rev().filter(|i| !i.failed && (q.is_empty() || plain(&i.text).contains(&q) || plain(&i.app).contains(&q))).skip(skip).take(n).collect()
    }
    pub fn stats(&self, today: NaiveDate) -> Stats {
        let days: Vec<_> = (0..30).rev().filter_map(|k| today.checked_sub_days(Days::new(k))).map(|d| (d, self.data.days.get(&d).map_or(0, |x| x.words))).collect();
        let seen: Vec<&Day> = days.iter().filter_map(|(d, _)| self.data.days.get(d)).collect();
        let (total, secs) = (seen.iter().map(|d| d.words).sum::<u32>(), seen.iter().map(|d| d.secs).sum::<f32>());
        let mut sum: BTreeMap<&str, u32> = BTreeMap::new();
        for d in &seen {
            for (a, n) in &d.apps {
                *sum.entry(a).or_default() += n;
            }
        }
        let mut apps: Vec<(String, u32)> = sum.into_iter().filter(|(a, _)| !a.is_empty()).map(|(a, n)| (a.into(), n)).collect();
        apps.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        apps.truncate(3);
        for a in &mut apps {
            a.1 = (a.1 * 100 + total / 2) / total.max(1);
        }
        apps.retain(|a| a.1 > 0);
        let rest = 100u32.saturating_sub(apps.iter().map(|a| a.1).sum());
        if rest > 0 && total > 0 {
            apps.push((tr("Other", "Khác").into(), rest));
        }
        // a day that has only just begun does not break the run
        let used = |d: &NaiveDate| self.data.days.get(d).is_some_and(|x| x.words > 0);
        let start = if used(&today) { 0 } else { 1 };
        let streak = (start..).map_while(|k| today.checked_sub_days(Days::new(k)).filter(used)).count() as u32;
        Stats { total, days, per_minute: if secs > 1.0 { (total as f32 * 60.0 / secs) as u32 } else { 0 }, streak, apps }
    }
    pub fn today(&self) -> u32 {
        self.data.days.get(&today()).map_or(0, |d| d.words)
    }
    /// Written forms the recognizer should expect.
    pub fn hot(&self) -> Vec<String> {
        self.data.dict.iter().map(|p| p.to.clone()).collect()
    }
}

/// Lower case without Vietnamese marks.
pub fn plain(s: &str) -> String {
    const T: [(&str, char); 7] = [("àáảãạăằắẳẵặâầấẩẫậ", 'a'), ("èéẻẽẹêềếểễệ", 'e'), ("ìíỉĩị", 'i'), ("òóỏõọôồốổỗộơờớởỡợ", 'o'), ("ùúủũụưừứửữự", 'u'), ("ỳýỷỹỵ", 'y'), ("đ", 'd')];
    s.to_lowercase().chars().map(|c| if c.is_ascii() { c } else { T.iter().find(|(a, _)| a.contains(c)).map_or(c, |t| t.1) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }
    fn tmp(n: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("blitz-store-{n}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        Tmp(d)
    }
    fn item(id: u64, app: &str, text: &str) -> Item {
        Item { id, app: app.into(), text: text.into(), secs: 6.0, audio: true, ..Default::default() }
    }
    #[test]
    fn what_still_has_its_sound_stays_in_line() {
        let t = tmp("line");
        let mut s = Store::open(&t.0).unwrap();
        s.data.meetings = (1..=3).map(|id| crate::meeting::Meeting { id, file: id != 3, busy: true, ..Default::default() }).collect();
        s.save_data().unwrap();
        std::fs::write(t.0.join("audio/m1-src"), "x").unwrap();
        std::fs::write(t.0.join("audio/m3-me.wav"), "x").unwrap();
        let s = Store::open(&t.0).unwrap();
        assert_eq!(s.data.meetings.iter().map(|m| (m.busy, m.error.is_empty())).collect::<Vec<_>>(), [(true, true), (false, false), (true, true)]);
    }
    #[test]
    fn survives_a_restart_and_a_damaged_file() {
        let t = tmp("restart");
        let mut s = Store::open(&t.0).unwrap();
        s.add(item(now(), "Slack", "Mai họp nhé")).unwrap();
        s.settings.level = 0;
        s.save_settings().unwrap();
        let s = Store::open(&t.0).unwrap();
        assert_eq!((s.history.len(), s.settings.level, s.today()), (1, 0, 3));
        std::fs::write(t.0.join("settings.json"), "{oops").unwrap();
        std::fs::OpenOptions::new().append(true).open(t.0.join("history.jsonl")).unwrap().write_all(b"{\"id\": 5, \"te").unwrap();
        let s = Store::open(&t.0).unwrap();
        assert_eq!((s.history.len(), s.settings.level), (1, 1));
        assert!(t.0.join("settings.broken").exists());
        // settings written by an older version, with fields missing
        assert!(serde_json::from_str::<Settings>("{\"level\":2}").unwrap().show_dock);
    }
    #[test]
    fn old_recordings_go() {
        let t = tmp("purge");
        let mut s = Store::open(&t.0).unwrap();
        let d = 86_400_000u64;
        let n = now();
        for k in [40, 10, 1] {
            let i = item(n - k * d, "", "x");
            std::fs::write(s.audio(i.id), b"x").unwrap();
            s.add(i).unwrap();
        }
        s.data.meetings = [10, 1].map(|k| crate::meeting::Meeting { id: n - k * d, audio: true, ..Default::default() }).into();
        s.data.meetings.iter().for_each(|m| std::fs::write(s.meeting(m.id), b"x").unwrap());
        s.purge(n).unwrap();
        assert_eq!(s.history.iter().map(|i| i.audio).collect::<Vec<_>>(), [false, false, true]);
        // of a meeting only the sound goes
        assert_eq!(Store::open(&t.0).unwrap().data.meetings.iter().map(|m| (m.audio, s.meeting(m.id).exists())).collect::<Vec<_>>(), [(false, false), (true, true)]);
        assert!(!s.audio(n - 10 * d).exists() && s.audio(n - d).exists());
        s.settings.text_days = 30;
        s.purge(n).unwrap();
        assert_eq!(s.history.len(), 2);
        s.remove(n - d).unwrap();
        assert!(!s.audio(n - d).exists() && s.history.len() == 1);
    }
    #[test]
    fn what_was_not_recognized_is_never_listed() {
        let t = tmp("failed");
        let mut s = Store::open(&t.0).unwrap();
        s.add(item(1, "Slack", "a")).unwrap();
        s.add(Item { failed: true, ..item(2, "Slack", "") }).unwrap();
        assert_eq!(s.find("", 0, 9).iter().map(|i| i.id).collect::<Vec<_>>(), [1]);
        assert_eq!(s.find("slack", 0, 9).len(), 1);
        // what only has to be tried again is
        s.add(Item { waiting: true, ..item(3, "Slack", "") }).unwrap();
        assert_eq!(s.find("", 0, 9).iter().map(|i| i.id).collect::<Vec<_>>(), [3, 1]);
        // until its sound is deleted
        s.purge(now()).unwrap();
        assert_eq!(s.find("", 0, 9).iter().map(|i| i.id).collect::<Vec<_>>(), [1]);
    }
    #[test]
    fn search_ignores_marks() {
        let t = tmp("find");
        let mut s = Store::open(&t.0).unwrap();
        s.add(item(1, "Slack", "Họp lúc Ba giờ")).unwrap();
        s.add(item(2, "Gmail", "Đường đi")).unwrap();
        assert_eq!(s.find("hop luc", 0, 9)[0].id, 1);
        assert_eq!(s.find("duong", 0, 9)[0].id, 2);
        assert_eq!(s.find("", 0, 1)[0].id, 2);
        assert_eq!(s.find("SLACK", 0, 9).len(), 1);
    }
    #[test]
    fn counts_days_streaks_and_apps() {
        let t = tmp("stats");
        let mut s = Store::open(&t.0).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();
        for (k, w, a) in [(0, 0, "Slack"), (1, 100, "Slack"), (2, 50, "Gmail"), (4, 50, "Code"), (3, 0, "x"), (60, 999, "Old")] {
            let d = s.data.days.entry(today - Days::new(k)).or_default();
            d.words = w;
            d.secs = w as f32 * 0.5;
            d.apps.insert(a.into(), w);
        }
        let r = s.stats(today);
        assert_eq!((r.total, r.streak, r.per_minute, r.days.len()), (200, 2, 120, 30));
        assert_eq!(r.apps[0], ("Slack".into(), 50));
        assert_eq!(r.apps.iter().map(|a| a.1).sum::<u32>(), 100);
        assert_eq!(Store { dir: t.0.clone(), settings: Settings::default(), data: Data::default(), history: vec![] }.stats(today).total, 0);
    }
    #[test]
    fn adds_up_what_the_ai_cost() {
        let t = tmp("bill");
        let mut s = Store::open(&t.0).unwrap();
        let d = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        for (day, m, usd) in [(d(11, 30), "a/x", 0.5), (d(12, 1), "a/x", 0.25), (d(12, 31), "b/y", 1.0), (d(12, 31), "b/y", 1.0)] {
            s.paid(day, m, usd).unwrap();
        }
        let b = Store::open(&t.0).unwrap().bill(d(12, 31));
        assert_eq!((b.today, b.month, b.total), (2.0, 2.25, 2.75));
        assert_eq!(b.models, vec![("b/y".into(), Spend { calls: 2, usd: 2.0 }), ("a/x".into(), Spend { calls: 2, usd: 0.75 })]);
    }
}

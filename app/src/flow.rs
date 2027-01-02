//! One dictation from the first sound to text in the other app. Runs the same on every system.
use crate::{mic, os};
use blitz_core::{asr::{self, Engine, Transcript}, cli::{self, Cli}, cloud, hotkey::Kind, llm::{self, Client, Source, Task, Tone}, store::{self, Item, Settings, Store}, text, tr};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, mpsc};
use std::time::{Duration, Instant};

const SR: usize = 16_000;
/// People let go of the key while still finishing the last syllable.
const AFTER: Duration = Duration::from_millis(180);
const LONGEST: Duration = Duration::from_secs(20 * 60);
/// By now it is somebody speaking and not a tap on the key.
const SURE: Duration = Duration::from_millis(400);

/// The AI as it is set up now.
pub enum Ai {
    Api(Client),
    Plan(Cli),
}

#[derive(Clone, Copy, PartialEq)]
enum Ctl {
    Stop,
    Cancel,
    Free,
}

struct Now {
    id: u64,
    ctl: mpsc::Sender<Ctl>,
}

pub struct Core {
    pub store: Mutex<Store>,
    pub engine: Engine,
    now: Mutex<Option<Now>>,
    ids: AtomicU64,
    /// Somebody is looking at the listening screen, so words are worth decoding live.
    pub watched: AtomicBool,
    /// One key for each API address; none is ever sent to another address.
    pub keys: Mutex<BTreeMap<String, String>>,
    pub meeting: Mutex<Option<crate::meet::Running>>,
    /// The recordings being turned into text right now, and how far each one is in percent.
    pub writing: Mutex<BTreeMap<u64, u8>>,
    /// The recordings whose speakers the AI is telling apart right now.
    pub sorting: Mutex<BTreeSet<u64>>,
    pub emit: OnceLock<Box<dyn Fn(&str, Value) + Send + Sync>>,
}

static CORE: OnceLock<Arc<Core>> = OnceLock::new();

/// Opens the one shared state. Later calls return the same.
pub fn core(data: &Path, models: &Path) -> Arc<Core> {
    CORE.get_or_init(|| {
        let store = Store::open(data).or_else(|_| Store::open(std::env::temp_dir().join("BlitzFlow"))).expect("no folder to write to");
        let sealed = os::unseal(&std::fs::read(store.dir().join("key")).unwrap_or_default());
        // up to 0.1.5 the file held one key, OpenRouter's
        let keys = serde_json::from_str(&sealed).unwrap_or_else(|_| BTreeMap::from([(llm::OPENROUTER.to_string(), sealed)]));
        let c = Arc::new(Core { store: Mutex::new(store), engine: Engine::new(models, data.join("models")), now: Mutex::default(), ids: AtomicU64::new(1), watched: AtomicBool::new(false), keys: Mutex::new(keys), meeting: Mutex::default(), writing: Mutex::default(), sorting: Mutex::default(), emit: OnceLock::new() });
        c.store().purge(store::now()).ok();
        // counted now: a file may be chosen while the model still loads, and that one is not left over
        let left = c.left();
        let e = c.clone();
        // the first dictation should not wait for the model to load
        std::thread::spawn(move || {
            crate::langs::begin(&e);
            let gone = e.store().settings.no_local;
            if gone && e.far().is_some() {
                // an update of the app has put the files back
                e.engine.forget().ok();
            }
            e.warm();
            left.into_iter().for_each(|id| e.meet_write(id));
        });
        c
    })
    .clone()
}

pub fn get() -> Option<Arc<Core>> {
    CORE.get().cloned()
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the brain hands back: everything recorded, levelled, its words, and why OpenRouter could not write them, if this
/// device had to step in.
type Heard = Result<(Vec<f32>, Transcript, Option<String>), String>;

impl Core {
    pub fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }
    /// The language to have ready before anything was said.
    pub fn first(&self) -> String {
        let s = self.store();
        if s.settings.lang != asr::AUTO {
            return s.settings.lang.clone();
        }
        s.settings.langs.iter().find(|l| *l != "en" && self.engine.has(l)).cloned().unwrap_or("en".into())
    }
    /// Loads the model the next dictation needs, unless OpenRouter does that work.
    pub fn warm(&self) {
        if self.far().is_none() {
            self.engine.models(&self.first()).ok();
        }
    }
    pub fn say(&self, name: &str, v: Value) {
        if let Some(f) = self.emit.get() {
            f(name, v);
        }
    }
    /// Keeps the key of an address, or forgets it. Gives back the addresses that have one.
    pub fn set_key(&self, api: String, k: &str) -> Result<Vec<String>, String> {
        let p = self.store().dir().join("key");
        let mut keys = lock(&self.keys).clone();
        keys.insert(api, k.trim().into());
        keys.retain(|_, k| !k.is_empty());
        if keys.is_empty() {
            std::fs::remove_file(p).ok();
        } else {
            let b = os::seal(&json!(keys).to_string())?;
            std::fs::write(&p, b).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600)).ok();
            }
        }
        *lock(&self.keys) = keys;
        Ok(self.keyed())
    }
    /// The addresses that have a key.
    pub fn keyed(&self) -> Vec<String> {
        lock(&self.keys).iter().filter(|(_, k)| !k.is_empty()).map(|(a, _)| a.clone()).collect()
    }
    pub fn key(&self, api: &str) -> String {
        lock(&self.keys).get(api).cloned().unwrap_or_default()
    }
    /// The AI, only if the user turned it on and it can work.
    pub fn ai(&self) -> Result<Ai, String> {
        let s = self.store().settings.clone();
        if !s.ai {
            return Err(tr("This needs AI. Turn it on in Settings, AI.", "Phần này cần AI. Bật ở Cài đặt, mục AI.").into());
        }
        if s.ai_from != Source::Api {
            return self.cli(s.ai_from).map(Ai::Plan);
        }
        let key = self.key(&s.api);
        if key.is_empty() && !llm::keyless(&s.api) {
            Err(tr("There is no API key yet. Add one in Settings, AI.", "Chưa có khóa API. Thêm ở Cài đặt, mục AI.").into())
        } else if s.model.is_empty() {
            Err(tr("No AI model is chosen. Choose one in Settings, AI.", "Chưa chọn model AI. Chọn ở Cài đặt, mục AI.").into())
        } else {
            Ok(Ai::Api(Client { base: s.api, key, model: s.model, think_off: s.think_off }))
        }
    }
    fn cli(&self, who: Source) -> Result<Cli, String> {
        let (model, dir) = { let s = self.store(); (if who == Source::Claude { &s.settings.claude } else { &s.settings.codex }.clone(), s.dir().join("empty")) };
        Cli::find(who, &model, dir)
    }
    /// Whether a plan can be used here, and with which models.
    pub fn plan(&self, who: Source) -> Result<Value, String> {
        let c = self.cli(who)?;
        if !c.signed_in() {
            let run = if who == Source::Claude { "claude" } else { "codex" };
            return Err(tr!("{} is not signed in. Open a terminal, run {run} and sign in.", "{} chưa đăng nhập. Mở cửa sổ dòng lệnh, chạy {run} rồi đăng nhập.", cli::name(who)));
        }
        Ok(json!({"models": cli::models(who), "now": c.model}))
    }
    /// The program behind a plan takes as long to start as to answer, so it starts while somebody is still speaking.
    fn prepare(&self, app: &str, command: bool) -> Option<cli::Ready> {
        let s = self.store().settings.clone();
        if !command && (s.level < 2 || tone(&s, app) == Tone::Raw) {
            return None;
        }
        match self.ai() {
            Ok(Ai::Plan(c)) => c.start().ok(),
            _ => None,
        }
    }
    /// Asks the AI and writes down what it cost.
    pub fn ask_ai(&self, task: &Task, text: &str, terms: &[String], wait: Duration, ready: Option<cli::Ready>) -> Result<String, String> {
        match self.ai()? {
            Ai::Plan(c) => c.run(ready, task, text, terms, wait),
            Ai::Api(c) => {
                let mut paid = None;
                let r = c.run(task, text, terms, wait, &mut paid);
                if let Some(usd) = paid {
                    self.store().paid(store::today(), &c.model, usd).ok();
                }
                r
            }
        }
    }
    /// The speech model on OpenRouter, if the user chose one over the model on this device.
    pub fn far(&self) -> Option<cloud::Client> {
        let stt = { let s = self.store(); s.settings.cloud.then(|| s.settings.stt.clone())? };
        let key = self.key(llm::OPENROUTER);
        (!key.is_empty() && !stt.model.is_empty()).then(|| cloud::Client { base: llm::OPENROUTER.into(), key, stt })
    }
    /// Whether this device can recognize speech right now.
    fn ready(&self, want: &str) -> Result<(), String> {
        crate::langs::wait(want)?;
        let missing = self.engine.missing();
        if missing.is_empty() {
            Ok(())
        } else if self.store().settings.no_local {
            Err(tr("There is no speech model on this device. Open Settings, Speech recognition.", "Máy này không có model nhận dạng. Mở Cài đặt, Nhận dạng giọng nói.").into())
        } else {
            Err(tr!("Speech files are missing: {}. Reinstall BlitzFlow.", "Thiếu file nhận dạng: {}. Cài lại BlitzFlow.", missing.join(", ")))
        }
    }
    /// Speech to words, where the user wants it done. The second value says why OpenRouter could not, if this device stepped in.
    pub fn hear(&self, audio: &[f32]) -> Result<(Transcript, Option<String>), String> {
        let (want, langs, hot) = { let s = self.store(); (s.settings.lang.clone(), s.settings.langs.clone(), s.hot()) };
        let mut why = None;
        if let Some(c) = self.far() {
            match c.transcribe(audio, &want, &langs, &hot, |usd| { self.store().paid(store::today(), &c.stt.model, usd).ok(); }) {
                Ok(t) => return Ok((t, None)),
                Err(e) => why = Some(e),
            }
        }
        match self.ready(&want).and_then(|_| self.engine.transcribe(audio, &want, &langs, &hot)) {
            Ok(t) => Ok((t, why)),
            Err(e) => Err(why.unwrap_or(e)),
        }
    }
    /// What OpenRouter itself says about its key.
    pub fn account(&self) -> Result<llm::Account, String> {
        let key = self.key(llm::OPENROUTER);
        if key.is_empty() {
            return Err(tr("There is no OpenRouter key yet.", "Chưa có khóa OpenRouter.").into());
        }
        llm::account(llm::OPENROUTER, &key)
    }
    pub fn listening(&self) -> bool {
        lock(&self.now).is_some()
    }

    pub fn start(self: &Arc<Self>, kind: Kind, free: bool) {
        let mut now = lock(&self.now);
        if now.is_some() {
            return;
        }
        let id = self.ids.fetch_add(1, SeqCst);
        let (ctl, rx) = mpsc::channel();
        *now = Some(Now { id, ctl });
        drop(now);
        let c = self.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.run(id, kind, free, rx)));
            c.end(id);
            if r.is_err() {
                c.phase(id, json!({"phase": "error", "text": tr("Something went wrong while recording. Try again.", "Có lỗi khi ghi. Thử nói lại.")}));
            }
        });
    }
    fn send(&self, x: Ctl) {
        if let Some(n) = &*lock(&self.now) {
            n.ctl.send(x).ok();
        }
    }
    pub fn stop(&self) {
        self.send(Ctl::Stop)
    }
    /// Gives way at once: the second press of a double press comes before the microphone has even opened.
    pub fn cancel(&self) {
        if let Some(n) = lock(&self.now).take() {
            n.ctl.send(Ctl::Cancel).ok();
        }
    }
    pub fn hands_free(&self) {
        self.send(Ctl::Free)
    }
    fn end(&self, id: u64) {
        let mut n = lock(&self.now);
        if n.as_ref().is_some_and(|n| n.id == id) {
            *n = None;
            drop(n);
            os::listening(false);
        }
    }
    /// Tells the screens, unless a newer dictation already owns them.
    fn phase(&self, id: u64, mut v: Value) {
        if lock(&self.now).as_ref().is_some_and(|n| n.id != id) && v["phase"] != "loose" {
            return;
        }
        v["session"] = id.into();
        self.say("state", v);
    }

    fn run(self: &Arc<Self>, id: u64, kind: Kind, free: bool, ctl: mpsc::Receiver<Ctl>) {
        let to = os::target();
        let command = kind == Kind::Command;
        if command && let Err(e) = self.ai() {
            return self.phase(id, json!({"phase": "error", "text": e}));
        }
        let buf: Arc<Mutex<Vec<f32>>> = Arc::default();
        let b = buf.clone();
        let name = self.store().settings.mic.clone();
        let mic = match mic::open(mic::From::Mic(name), Box::new(move |x| lock(&b).extend_from_slice(x))) {
            Ok(m) => m,
            Err(e) => return self.phase(id, json!({"phase": "error", "text": e, "mic": true})),
        };
        let show = |free: bool| self.phase(id, json!({"phase": "listening", "free": free, "command": command, "app": to.app}));
        show(free);
        let (done, brain) = self.think(buf.clone());
        let begin = Instant::now();
        let (mut at, mut helper) = (0, None);
        let cancelled = loop {
            match ctl.recv_timeout(Duration::from_millis(50)) {
                Ok(Ctl::Cancel) => break true,
                Ok(Ctl::Stop) => break false,
                Ok(Ctl::Free) => {
                    show(true);
                }
                Err(_) => {}
            }
            if begin.elapsed() > LONGEST || lock(&mic.lost).is_some() {
                break false;
            }
            if helper.is_none() && begin.elapsed() > SURE {
                let (c, app) = (self.clone(), to.app.clone());
                helper = Some(std::thread::spawn(move || c.prepare(&app, command)));
            }
            let x = lock(&buf);
            let new = &x[at.min(x.len())..];
            let rms = (new.iter().map(|v| v * v).sum::<f32>() / new.len().max(1) as f32).sqrt();
            at = x.len();
            drop(x);
            self.say("level", json!(rms));
        };
        if cancelled {
            done.store(2, SeqCst);
            self.end(id);
            return self.phase(id, json!({"phase": "idle"}));
        }
        std::thread::sleep(AFTER);
        let lost = lock(&mic.lost).clone();
        drop(mic);
        done.store(1, SeqCst);
        // from here a new dictation may begin while this one is still being written
        self.phase(id, json!({"phase": "writing"}));
        self.end(id);
        let heard = brain.join().unwrap_or(Err(tr("Speech recognition failed.", "Bộ nhận dạng gặp lỗi.").into()));
        let peak = lock(&buf).iter().fold(0f32, |a, v| a.max(v.abs()));
        let ready = helper.and_then(|w| w.join().ok().flatten());
        match heard {
            // nothing worth keeping, or nothing may be kept
            Err(e) if command || peak < 0.012 || self.store().settings.audio_days == 0 => self.phase(id, json!({"phase": "error", "text": e})),
            Err(e) => {
                // what was said is not lost: History can try again
                let x = asr::level(&lock(&buf));
                let item = self.keep(Item { app: to.app.clone(), waiting: true, ..Default::default() }, &x);
                self.say("history", json!(null));
                self.phase(id, json!({"phase": "error", "text": tr!("{e} The recording is kept in History.", "{e} Bản ghi được giữ trong Lịch sử."), "item": item}))
            }
            Ok((_, t, _)) if t.words.is_empty() && peak < 0.012 => self.phase(id, json!({"phase": "error", "text": lost.unwrap_or(tr("No sound was heard.", "Không nghe thấy tiếng.").into()), "mic": true})),
            Ok((audio, t, _)) if command => self.command(id, &to, &audio, t, ready),
            Ok((audio, t, far)) => self.finish(id, &to, &audio, t, far, ready),
        }
    }

    /// Decodes on the side while the microphone fills `buf`. The flag: 0 go on, 1 finish, 2 throw away.
    fn think(self: &Arc<Self>, buf: Arc<Mutex<Vec<f32>>>) -> (Arc<AtomicU64>, std::thread::JoinHandle<Heard>) {
        let done = Arc::new(AtomicU64::new(0));
        let (c, d) = (self.clone(), done.clone());
        let h = std::thread::spawn(move || -> Heard {
            let copy = |from: usize| { let b = lock(&buf); b[from.min(b.len())..].to_vec() };
            if c.far().is_some() {
                while d.load(SeqCst) == 0 {
                    std::thread::sleep(Duration::from_millis(30));
                }
                if d.load(SeqCst) == 2 {
                    return Ok(Default::default());
                }
                let x = asr::level(&copy(0));
                let (t, why) = c.hear(&x)?;
                return Ok((x, t, why));
            }
            let (want, langs, hot) = { let s = c.store(); (s.settings.lang.clone(), s.settings.langs.clone(), s.hot()) };
            c.ready(&want)?;
            // the language needs a couple of seconds of speech to be sure
            let mut live_at = 0;
            let first = c.first();
            let live_model = c.watched.load(SeqCst).then(|| c.engine.models(&first)).transpose()?;
            let mut live = live_model.as_deref().and_then(|m| asr::Live::new(m, &first).ok());
            let show = |live: &mut Option<asr::Live>, at: &mut usize| {
                if let Some(l) = live {
                    let x = copy(*at);
                    *at += x.len();
                    if l.push(&x) {
                        c.say("live", json!(l.words(&lock(&buf), 14)));
                    }
                }
            };
            while d.load(SeqCst) == 0 && lock(&buf).len() < SR * 5 / 2 {
                std::thread::sleep(Duration::from_millis(60));
                show(&mut live, &mut live_at);
            }
            if d.load(SeqCst) == 2 {
                return Ok(Default::default());
            }
            if d.load(SeqCst) == 1 && lock(&buf).len() < SR * 5 / 2 {
                let x = asr::level(&copy(0));
                let t = c.engine.transcribe(&x, &want, &langs, &hot)?;
                return Ok((x, t, None));
            }
            let mut all = copy(0);
            let g = asr::gain(&all);
            all.iter_mut().for_each(|v| *v = (*v * g).clamp(-1.0, 1.0));
            let lang = c.engine.pick(&all, &want, &langs);
            let m = c.engine.models(&lang)?;
            let mut dec = asr::Decoder::new(&m, &lang, &hot)?;
            dec.push(&all);
            loop {
                let state = d.load(SeqCst);
                if state == 2 {
                    return Ok(Default::default());
                }
                let mut x = copy(all.len());
                x.iter_mut().for_each(|v| *v = (*v * g).clamp(-1.0, 1.0));
                dec.push(&x);
                all.extend(x);
                if state == 1 {
                    break;
                }
                show(&mut live, &mut live_at);
                std::thread::sleep(Duration::from_millis(120));
            }
            let t = dec.finish(&all);
            Ok((all, t, None))
        });
        (done, h)
    }

    /// Raw words to finished text. The second value says whether the AI did it, the third why it could not.
    pub fn polish(&self, t: &Transcript, app: &str, ready: Option<cli::Ready>) -> (String, bool, Option<String>) {
        let (s, dict, snips) = { let s = self.store(); (s.settings.clone(), s.data.dict.clone(), s.data.snips.clone()) };
        let tone = tone(&s, app);
        let raw = t.text();
        let exact = tone == Tone::Raw || s.level == 0;
        // "um" is a filler in English and a real word in German: these rules only know two languages
        let known = matches!(t.lang.as_str(), "vi" | "en");
        let mut out = text::clean(&raw, (!exact && known).then_some(s.rules), &dict, &snips);
        if exact || out.is_empty() {
            return (out, false, None);
        }
        let same = |a: &str, b: &str| store::plain(a.trim_matches(|c: char| !c.is_alphanumeric())) == store::plain(b.trim());
        let snippet = snips.iter().any(|p| same(&raw, &p.from));
        if s.ai && s.level >= 2 && !snippet {
            let terms: Vec<String> = dict.iter().map(|p| p.to.clone()).collect();
            match self.ask_ai(&Task::Tidy { tone, strong: s.level >= 3 }, &out, &terms, s.ai_from.patience(), ready) {
                Ok(x) => return (x, true, None),
                Err(e) => return (out, false, Some(e)),
            }
        }
        if tone == Tone::Casual && !snippet && out.ends_with('.') && !out.ends_with("..") {
            out.pop();
        }
        (out, false, None)
    }

    fn keep(&self, mut i: Item, audio: &[f32]) -> u64 {
        let mut s = self.store();
        i.id = store::now().max(s.history.last().map_or(0, |l| l.id + 1));
        i.audio = !audio.is_empty() && s.settings.audio_days > 0 && blitz_core::wav::write(&s.audio(i.id), audio).is_ok();
        i.secs = audio.len() as f32 / SR as f32;
        let id = i.id;
        if let Err(e) = s.add(i) {
            eprintln!("history: {e}");
        }
        id
    }

    fn finish(&self, id: u64, to: &os::Target, audio: &[f32], t: Transcript, far: Option<String>, ready: Option<cli::Ready>) {
        let (text, ai, why) = self.polish(&t, &to.app, ready);
        if text.is_empty() {
            return self.phase(id, json!({"phase": "error", "text": tr("Couldn’t make that out. Try again.", "Chưa nghe ra. Bạn nói lại nhé.")}));
        }
        let base = Item { app: to.app.clone(), words: t.words, lang: t.lang, ..Default::default() };
        let local = far.is_some();
        self.deliver(id, to, text, ai, far.or(why), local, base, audio)
    }

    /// `why`: what the AI or OpenRouter could not do. `local`: that was the speech, not the rewriting.
    #[allow(clippy::too_many_arguments)]
    fn deliver(&self, id: u64, to: &os::Target, text: String, ai: bool, why: Option<String>, local: bool, base: Item, audio: &[f32]) {
        let how = if to.own { os::Paste::Done } else { os::paste(&text, to) };
        let loose = how != os::Paste::Done;
        let words = text.split_whitespace().count();
        let item = self.keep(Item { text: text.clone(), ai, loose, ..base }, audio);
        self.say("history", json!(null));
        if to.own {
            // spoken inside BlitzFlow itself: its own page puts the text where the cursor is
            self.say("insert", json!(text));
        }
        let mut v = json!({"phase": if loose { "loose" } else { "done" }, "item": item, "text": text, "words": words, "app": to.app, "ai": ai, "note": why, "local": local, "own": to.own});
        if loose {
            v["why"] = match how {
                os::Paste::Moved => tr("You switched to another app", "Bạn đã chuyển sang app khác"),
                os::Paste::Locked => tr("This app runs as administrator, so pasting is blocked", "App này chạy quyền quản trị nên không dán được"),
                _ => tr("There is no text box to paste into", "Chưa có ô nào để dán"),
            }.into();
        }
        self.phase(id, v);
    }

    /// Spoken order about the selected text.
    fn command(&self, id: u64, to: &os::Target, audio: &[f32], t: Transcript, ready: Option<cli::Ready>) {
        let said = t.text();
        if said.is_empty() {
            return self.phase(id, json!({"phase": "error", "text": tr("Couldn’t make out the command.", "Chưa nghe ra lệnh.")}));
        }
        let picked = os::selection(to).unwrap_or_default();
        self.rewrite(id, to, &Task::Command(&said), &picked, Item { app: to.app.clone(), words: t.words.clone(), lang: t.lang.clone(), ..Default::default() }, audio, ready)
    }
    #[allow(clippy::too_many_arguments)]
    fn rewrite(&self, id: u64, to: &os::Target, task: &Task, picked: &str, base: Item, audio: &[f32], ready: Option<cli::Ready>) {
        let hot = self.store().hot();
        match self.ask_ai(task, picked, &hot, Duration::from_secs(30), ready) {
            Ok(x) => self.deliver(id, to, x, true, None, false, base, audio),
            Err(e) => self.phase(id, json!({"phase": "error", "text": e})),
        }
    }
    /// Alt+1…: runs a saved template on the selected text.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn template(self: &Arc<Self>, n: usize) {
        let c = self.clone();
        std::thread::spawn(move || {
            let id = c.ids.fetch_add(1, SeqCst);
            let Some(t) = c.store().settings.templates.get(n).cloned() else { return };
            if let Err(e) = c.ai() {
                return c.phase(id, json!({"phase": "error", "text": e}));
            }
            let to = os::target();
            let Some(picked) = os::selection(&to).filter(|s| !s.trim().is_empty()) else {
                return c.phase(id, json!({"phase": "error", "text": tr("Select some text first, then press again.", "Bôi đen chữ trước rồi bấm lại.")}));
            };
            c.phase(id, json!({"phase": "writing", "name": t.name}));
            c.rewrite(id, &to, &Task::Template(&t.what), &picked, Item { app: to.app.clone(), ..Default::default() }, &[], None);
        });
    }

    /// Puts an earlier text where the cursor is now. `None` means the latest one.
    pub fn paste_again(self: &Arc<Self>, item: Option<u64>) {
        let c = self.clone();
        std::thread::spawn(move || {
            let found = { let s = c.store(); s.history.iter().rev().find(|i| !i.failed && !i.waiting && item.is_none_or(|x| x == i.id)).map(|i| (i.id, i.text.clone())) };
            let Some((item, text)) = found else { return };
            let to = os::target();
            let id = c.ids.fetch_add(1, SeqCst);
            let ok = !to.own && os::paste(&text, &to) == os::Paste::Done;
            c.store().edit(item, |i| i.loose = !ok && i.loose).ok();
            c.say("history", json!(null));
            let n = text.split_whitespace().count();
            c.phase(id, if ok { json!({"phase": "done", "item": item, "text": text, "words": n, "app": to.app}) } else { json!({"phase": "loose", "item": item, "text": text, "words": n, "why": tr("There is no text box to paste into", "Chưa có ô nào để dán")}) });
        });
    }

    /// Runs recognition again on a kept recording.
    pub fn retry(&self, item: u64) -> Result<(), String> {
        let (p, app, waiting) = {
            let s = self.store();
            let i = s.history.iter().find(|i| i.id == item).ok_or(tr("This text is no longer here.", "Không còn câu này."))?;
            (s.audio(item), i.app.clone(), i.waiting)
        };
        let x = asr::level(&blitz_core::wav::read(&p).map_err(|_| tr("The recording is no longer here.", "Bản ghi âm không còn."))?);
        let (t, far) = self.hear(&x)?;
        let (text, ai, why) = self.polish(&t, &app, None);
        if text.is_empty() {
            return Err(if waiting { tr("No words were recognized in this recording.", "Bản ghi này không nhận ra chữ nào.") } else { tr("No words were recognized this time. The text stays as it was.", "Lần này không nhận ra chữ nào. Giữ nguyên chữ cũ.") }.into());
        }
        // a recording that had to wait was never pasted anywhere
        self.store().edit(item, |i| { (i.text, i.ai, i.words, i.lang, i.waiting) = (text, ai, t.words, t.lang, false); i.loose |= waiting; }).map_err(|e| e.to_string())?;
        self.say("history", json!(null));
        far.map(|e| tr!("Recognized on this device. {e}", "Đã nhận dạng trên máy. {e}")).or(why).map_or(Ok(()), Err)
    }
}

fn tone(s: &Settings, app: &str) -> Tone {
    s.tones.get(app).or(s.tones.get("*")).copied().unwrap_or_default()
}

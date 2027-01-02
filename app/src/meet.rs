//! Recording a meeting: two files while it runs, words afterwards, a summary if the AI is on. Sound files from elsewhere
//! join in at the words.
use crate::{flow::{Core, lock}, mic};
use blitz_core::{asr::Word, llm::{self, Task, Voices}, meeting::{self, Meeting}, sound, store, tr, wav};
use serde_json::json;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Running {
    pub id: u64,
    pub start: Instant,
    /// Meant to be in person: only the microphone.
    pub room: bool,
    /// The sound of the computer should be recorded and cannot; why.
    pub alone: Option<String>,
    tracks: Vec<Track>,
}

type Out = Arc<Mutex<Option<(wav::Writer, u64)>>>;

struct Track {
    from: mic::From,
    mic: mic::Mic,
    out: Out,
}

/// Fills up to `due` samples with silence: a loopback device sends nothing at all while nothing plays.
fn pad(w: &mut (wav::Writer, u64), due: u64, slack: u64) {
    if w.1 + slack < due {
        let n = due - w.1;
        for _ in 0..n / 16_000 {
            w.0.push(&[0.0; 16_000]).ok();
        }
        w.0.push(&vec![0.0; (n % 16_000) as usize]).ok();
        w.1 = due;
    }
}

/// Opens the device and adds what it hears to the file, where the clock says it belongs.
fn listen(from: mic::From, out: Out, start: Instant) -> Result<mic::Mic, String> {
    mic::open(from, Box::new(move |x| {
        if let Some(w) = &mut *lock(&out) {
            let due = (start.elapsed().as_secs_f64() * 16_000.0) as u64;
            pad(w, due.saturating_sub(x.len() as u64), 8_000);
            w.0.push(x).ok();
            w.1 += x.len() as u64;
        }
    }))
}

fn track(from: mic::From, p: PathBuf, start: Instant) -> Result<Track, String> {
    let w = wav::Writer::create(&p).map_err(|e| tr!("Could not write the file ({e}).", "Không ghi được file ({e})."))?;
    let out = Arc::new(Mutex::new(Some((w, 0u64))));
    Ok(Track { mic: listen(from.clone(), out.clone(), start)?, from, out })
}

fn file(c: &Core, id: u64, what: &str) -> PathBuf {
    c.store().dir().join("audio").join(format!("m{id}-{what}"))
}
fn files(c: &Core, id: u64) -> [PathBuf; 2] {
    [file(c, id, "me.wav"), file(c, id, "them.wav")]
}

/// How often the app may close on one recording without getting further. A file that brings the app down must not do so for ever.
const TRIES: u8 = 5;
/// How much of a conversation the AI sorts by speaker at a time, in pieces. Its answer has to fit.
const SORT: usize = 400;

impl Core {
    pub fn meet_start(self: &Arc<Self>) -> Result<(), String> {
        let mut r = lock(&self.meeting);
        if r.is_some() {
            return Ok(());
        }
        let id = store::now();
        let [a, b] = files(self, id);
        let start = Instant::now();
        let (name, online) = { let s = self.store(); (s.settings.mic.clone(), s.settings.meet_online) };
        let room = !online || cfg!(target_os = "android");
        let me = track(mic::From::Mic(name), a, start)?;
        let (mut tracks, mut alone) = (vec![me], None);
        if !room {
            match track(mic::From::Computer, b.clone(), start) {
                Ok(t) => tracks.push(t),
                Err(e) => {
                    std::fs::remove_file(b).ok();
                    alone = Some(e);
                }
            }
        }
        *r = Some(Running { id, start, room, alone, tracks });
        let c = self.clone();
        std::thread::spawn(move || while c.meet_mend(id) { std::thread::sleep(Duration::from_secs(2)) });
        Ok(())
    }

    /// Somebody plugs in headphones half way: the old device goes quiet, so what it recorded goes on with the new one.
    /// False once this meeting is over.
    fn meet_mend(&self, id: u64) -> bool {
        let (start, gone): (_, Vec<_>) = match &*lock(&self.meeting) {
            Some(r) if r.id == id => (r.start, r.tracks.iter().enumerate().filter(|(_, t)| lock(&t.mic.lost).is_some()).map(|(i, t)| (i, t.from.clone(), t.out.clone())).collect()),
            _ => return false,
        };
        for (i, from, out) in gone {
            // opening can take seconds, and the screens ask about the meeting meanwhile
            if let Ok(m) = listen(from, out, start)
                && let Some(r) = lock(&self.meeting).as_mut().filter(|r| r.id == id)
            {
                r.tracks[i].mic = m;
            }
        }
        true
    }

    pub fn meet_stop(self: &Arc<Self>) -> Result<(), String> {
        let Some(r) = lock(&self.meeting).take() else { return Ok(()) };
        let (secs, room) = (r.start.elapsed().as_secs_f32(), r.tracks.len() == 1);
        for t in r.tracks {
            if let Some(mut w) = lock(&t.out).take() {
                pad(&mut w, (secs * 16_000.0) as u64, 0);
                w.0.finish().ok();
            }
        }
        {
            let mut s = self.store();
            s.data.meetings.insert(0, Meeting { id: r.id, secs, room, busy: true, ..Default::default() });
            s.save_data().map_err(|e| e.to_string())?;
        }
        self.say("meeting", json!(r.id));
        let c = self.clone();
        std::thread::spawn(move || c.meet_write(r.id));
        Ok(())
    }

    /// Takes in sound files, each with its name. They are written down one after another; the screens hear at once.
    /// A copy is kept until the words are there: the app may be closed and the user's file moved before its turn comes.
    pub fn bring(self: &Arc<Self>, files: Vec<(File, String)>) -> Result<(), String> {
        let mut todo = vec![];
        {
            let mut s = self.store();
            for (f, name) in files {
                let id = store::now().max(s.data.meetings.iter().map(|m| m.id + 1).max().unwrap_or(0));
                let title = Path::new(&name).file_stem().map_or(name.clone(), |n| n.to_string_lossy().trim().chars().take(60).collect());
                s.data.meetings.insert(0, Meeting { id, title, room: true, file: true, from: name.clone(), busy: true, ..Default::default() });
                todo.push((id, f, name));
            }
            s.save_data().map_err(|e| e.to_string())?;
        }
        if todo.is_empty() {
            return Ok(());
        }
        self.say("brought", json!(todo.iter().map(|t| t.0).collect::<Vec<_>>()));
        let c = self.clone();
        std::thread::spawn(move || {
            let mut ids = vec![];
            for (id, mut f, name) in todo {
                let to = file(&c, id, "src");
                let part = to.with_extension("part");
                match File::create(&part).and_then(|mut o| std::io::copy(&mut f, &mut o)).and_then(|_| std::fs::rename(&part, &to)) {
                    Ok(()) => ids.push(id),
                    Err(e) => c.refuse(id, &name, &tr!("Could not write the file ({e}).", "Không ghi được file ({e}).")),
                }
            }
            ids.into_iter().for_each(|id| c.meet_write(id));
        });
        Ok(())
    }
    /// A file that cannot become text leaves nothing behind but the reason.
    fn refuse(&self, id: u64, name: &str, why: &str) {
        let gone = !self.wanted(id);
        self.meet_delete(id).ok();
        self.say("meeting", json!(id));
        if !gone {
            self.say("oops", json!(format!("{name}: {why}")));
        }
    }
    /// Turns the copy of a file into a recording of our own, if that has not happened yet.
    fn take_in(&self, id: u64, name: &str) -> Result<(), String> {
        let (src, [to, _]) = (file(self, id, "src"), files(self, id));
        if src.exists() && !to.exists() {
            let part = to.with_extension("part");
            let secs = sound::convert(File::open(&src).map_err(|e| e.to_string())?, name, &part, || self.wanted(id))?;
            self.meet_edit(id, |m| m.secs = secs);
            std::fs::rename(part, to).map_err(|e| e.to_string())?;
        }
        std::fs::remove_file(src).ok();
        Ok(())
    }
    /// What was not finished when the app was last closed, oldest first.
    pub fn left(&self) -> Vec<u64> {
        let mut s = self.store();
        let had = s.data.meetings.iter().any(|m| m.busy);
        for m in s.data.meetings.iter_mut().filter(|m| m.busy) {
            m.tries += 1;
            if m.tries > TRIES {
                (m.busy, m.tries) = (false, 0);
                m.error = tr("BlitzFlow was closed several times while writing this down. The recording is still here.", "App đã tắt nhiều lần khi đang viết bản ghi này. Bản ghi vẫn còn.").into();
            }
        }
        if had {
            s.save_data().ok();
        }
        s.data.meetings.iter().rev().filter(|m| m.busy).map(|m| m.id).collect()
    }
    /// Removes the sound a recording was made with and all that was made from it on the way. What can be played stays.
    fn clear(&self, id: u64) {
        let (dir, name) = (self.store().dir().join("audio"), format!("m{id}-"));
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with(&name)) {
            std::fs::remove_file(f.path()).ok();
        }
    }
    /// Removes all of it.
    fn forget(&self, id: u64) {
        self.clear(id);
        std::fs::remove_file(self.store().meeting(id)).ok();
    }
    /// Keeps the sound to be played again, for as long as the settings say.
    fn meet_keep(&self, id: u64, tracks: &[PathBuf]) {
        let to = self.store().meeting(id);
        if tracks.is_empty() || to.exists() || self.store().settings.audio_days == 0 {
            return;
        }
        let part = file(self, id, "opus");
        if let Err(e) = sound::pack(tracks, &part, || self.wanted(id)).and_then(|_| std::fs::rename(&part, &to).map_err(|e| e.to_string())) {
            eprintln!("meeting {id} cannot be played again: {e}");
        }
    }
    /// Nobody deleted it meanwhile.
    fn wanted(&self, id: u64) -> bool {
        self.store().data.meetings.iter().any(|m| m.id == id)
    }
    fn wrote(&self, id: u64, pct: u8) {
        lock(&self.writing).insert(id, pct);
        self.say("wrote", json!([id, pct]));
    }

    /// The words of one recording. `far` hears which part of it is done. Every few minutes of sound the words so far are
    /// saved beside it, and the next attempt goes on from there.
    fn words(&self, id: u64, p: &Path, far: impl Fn(f32)) -> Result<Vec<Word>, String> {
        let so_far = p.with_extension("json");
        let (from, mut words): (u64, Vec<Word>) = std::fs::read(&so_far).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let mut parts = wav::Parts::open(p, from).map_err(|e| e.to_string())?;
        let all = parts.all.max(1) as f32;
        far(parts.at as f32 / all);
        while let Some(part) = parts.next() {
            let (at, x) = part.map_err(|e| e.to_string())?;
            if !self.wanted(id) {
                break;
            }
            words.extend(self.hear(&x)?.0.words.into_iter().map(|w| Word { s: w.s + at, e: w.e + at, ..w }));
            if let Ok(b) = serde_json::to_vec(&(parts.at, &words)) {
                store::save(&so_far, &b).ok();
            }
            self.store().data.meetings.iter_mut().filter(|m| m.id == id).for_each(|m| m.tries = 0);
            far(parts.at as f32 / all);
        }
        Ok(words)
    }

    /// Turns the recordings into a conversation. Also used to try again.
    pub fn meet_write(&self, id: u64) {
        /// Two files at a time would only slow each other down.
        static LINE: Mutex<()> = Mutex::new(());
        let look = || self.store().data.meetings.iter().find(|m| m.id == id).map(|m| (m.secs, m.file, m.from.clone()));
        let Some((_, file, name)) = look() else { return self.forget(id) };
        let _turn = file.then(|| lock(&LINE));
        if !self.wanted(id) {
            return self.forget(id);
        }
        // done while this waited: a second time would find no sound and wipe the words
        if !self.store().data.meetings.iter().any(|m| m.id == id && m.busy) {
            return;
        }
        self.wrote(id, 0);
        if file && let Err(e) = self.take_in(id, &name) {
            return self.refuse(id, &name, &e);
        }
        let Some((secs, ..)) = look() else { return self.forget(id) };
        let there = files(self, id).map(|p| p.exists().then_some(p));
        let n = there.iter().flatten().count();
        let mut err = (file && n == 0).then(|| tr("The recording is no longer here. Choose the file again.", "Bản ghi không còn. Chọn lại file.").to_string());
        let mut done = 0;
        let tracks: Vec<PathBuf> = there.iter().flatten().cloned().collect();
        // both take their time, and neither needs the other
        let [me, them] = std::thread::scope(|s| {
            let kept = s.spawn(|| self.meet_keep(id, &tracks));
            let words = there.map(|p| {
                let Some(p) = p else { return vec![] };
                let r = self.words(id, &p, |part| self.wrote(id, ((done as f32 + part) / n as f32 * 100.0) as u8));
                done += 1;
                r.unwrap_or_else(|e| { err = Some(e); vec![] })
            });
            // whatever goes wrong there, the words are safe
            kept.join().ok();
            words
        });
        lock(&self.writing).remove(&id);
        if !self.wanted(id) {
            return self.forget(id);
        }
        let audio = self.store().meeting(id).exists();
        self.meet_edit(id, |m| {
            m.tries = 0;
            m.fill(&me, &them, secs);
            (m.busy, m.audio) = (false, audio);
            m.error = err.clone().unwrap_or_default();
        });
        if err.is_none() {
            // the words are kept, the hours of sound are not
            self.clear(id);
        }
        if self.ai().is_ok() {
            // the names make the summary better, but it does not need them
            self.meet_who(id).ok();
            if let Err(e) = self.meet_sum(id) {
                self.meet_edit(id, |m| m.error = e);
            }
        }
    }
    pub fn meet_edit(&self, id: u64, f: impl FnOnce(&mut Meeting)) {
        let mut s = self.store();
        if let Some(m) = s.data.meetings.iter_mut().find(|m| m.id == id) {
            f(m);
            s.save_data().ok();
        }
        drop(s);
        self.say("meeting", json!(id));
    }
    /// Lets the AI work out from the words who speaks when one microphone heard everybody.
    pub fn meet_who(&self, id: u64) -> Result<(), String> {
        if !lock(&self.sorting).insert(id) {
            return Ok(());
        }
        self.say("meeting", json!(id));
        let r = self.who(id);
        lock(&self.sorting).remove(&id);
        self.meet_edit(id, |m| if let Ok((names, by)) = &r { m.tell_apart(names, by) });
        r.map(|_| ())
    }
    /// The names, and for each piece of the recording the number of one.
    fn who(&self, id: u64) -> Result<(Vec<String>, Vec<u8>), String> {
        let Some(p) = self.store().data.meetings.iter().find(|m| m.id == id && m.room).map(Meeting::pieces).filter(|p| !p.is_empty()) else { return Ok((vec![], vec![])) };
        let (mut names, mut by) = (vec![], vec![]);
        for part in p.chunks(SORT) {
            let r = self.ask_ai(&Task::Speakers { known: &names, last: by.last().copied().unwrap_or(0) }, &meeting::numbered(part), &[], Duration::from_secs(90), None)?;
            let (all, who) = llm::json_in(&r).and_then(|v| meeting::turns(&v, part.len())).ok_or(tr("The AI could not tell the speakers apart. Try again.", "AI chưa tách được người nói. Thử lại."))?;
            if all.len() < names.len() {
                return Err(tr("The AI could not tell the speakers apart. Try again.", "AI chưa tách được người nói. Thử lại.").into());
            }
            names = all;
            by.extend(who);
        }
        Ok((names, by))
    }
    fn meet_text(&self, id: u64) -> Result<(String, Voices), String> {
        self.store().data.meetings.iter().find(|m| m.id == id).map(|m| (m.transcript(), m.voices())).filter(|t| !t.0.is_empty()).ok_or(tr("This meeting has no text yet.", "Cuộc họp này chưa có chữ.").into())
    }
    pub fn meet_sum(&self, id: u64) -> Result<(), String> {
        let (t, who) = self.meet_text(id)?;
        let r = self.ask_ai(&Task::Summary(who), &t, &[], Duration::from_secs(90), None)?;
        let v = llm::json_in(&r).ok_or(tr("The AI sent a summary BlitzFlow can’t read. Try again.", "AI tóm tắt sai định dạng. Thử lại."))?;
        self.meet_edit(id, |m| { m.apply(&v); m.error.clear(); });
        Ok(())
    }
    pub fn meet_ask(&self, id: u64, q: &str) -> Result<String, String> {
        let (t, who) = self.meet_text(id)?;
        self.ask_ai(&Task::Ask { q, who }, &t, &[], Duration::from_secs(60), None)
    }
    pub fn meet_delete(&self, id: u64) -> Result<(), String> {
        lock(&self.writing).remove(&id);
        self.forget(id);
        let mut s = self.store();
        s.data.meetings.retain(|m| m.id != id);
        s.save_data().map_err(|e| e.to_string())
    }
}


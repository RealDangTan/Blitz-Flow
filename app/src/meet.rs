//! Recording a meeting: two files while it runs, words afterwards, a summary if the AI is on.
use crate::{flow::{Core, lock}, mic};
use blitz_core::{llm::{self, Task}, meeting::Meeting, store, tr, wav};
use serde_json::json;
use std::path::PathBuf;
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

fn files(c: &Core, id: u64) -> [PathBuf; 2] {
    let s = c.store();
    [s.dir().join("audio").join(format!("m{id}-me.wav")), s.dir().join("audio").join(format!("m{id}-them.wav"))]
}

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

    /// Turns the two recordings into a conversation. Also used to try again.
    pub fn meet_write(&self, id: u64) {
        let secs = self.store().data.meetings.iter().find(|m| m.id == id).map_or(0.0, |m| m.secs);
        let mut err = None;
        let [me, them] = files(self, id).map(|p| {
            if !p.exists() {
                return vec![];
            }
            let r = wav::read(&p).map_err(|e| e.to_string()).and_then(|x| self.hear(&x));
            r.map(|t| t.0.words).unwrap_or_else(|e| { err = Some(e); vec![] })
        });
        self.meet_edit(id, |m| {
            m.fill(&me, &them, secs);
            m.busy = false;
            m.error = err.clone().unwrap_or_default();
        });
        if err.is_none() {
            // the words are kept, the hours of sound are not
            files(self, id).iter().for_each(|p| { std::fs::remove_file(p).ok(); });
        }
        if self.ai().is_ok() && let Err(e) = self.meet_sum(id) {
            self.meet_edit(id, |m| m.error = e);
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
    fn meet_text(&self, id: u64) -> Result<(String, bool), String> {
        self.store().data.meetings.iter().find(|m| m.id == id).map(|m| (m.transcript(), m.room)).filter(|t| !t.0.is_empty()).ok_or(tr("This meeting has no text yet.", "Cuộc họp này chưa có chữ.").into())
    }
    pub fn meet_sum(&self, id: u64) -> Result<(), String> {
        let (t, room) = self.meet_text(id)?;
        let r = self.ask_ai(&Task::Summary { room }, &t, &[], Duration::from_secs(90), None)?;
        let v = llm::json_in(&r).ok_or(tr("The AI sent a summary BlitzFlow can’t read. Try again.", "AI tóm tắt sai định dạng. Thử lại."))?;
        self.meet_edit(id, |m| { m.apply(&v); m.error.clear(); });
        Ok(())
    }
    pub fn meet_ask(&self, id: u64, q: &str) -> Result<String, String> {
        let (t, room) = self.meet_text(id)?;
        self.ask_ai(&Task::Ask { q, room }, &t, &[], Duration::from_secs(60), None)
    }
    pub fn meet_delete(&self, id: u64) -> Result<(), String> {
        files(self, id).iter().for_each(|p| { std::fs::remove_file(p).ok(); });
        let mut s = self.store();
        s.data.meetings.retain(|m| m.id != id);
        s.save_data().map_err(|e| e.to_string())
    }
}


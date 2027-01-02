//! Plays what was kept: a dictated text from its start, a meeting from anywhere. The page could do it too, but Windows has one
//! volume for the web pages of all apps together, and once that is turned down to nothing a page stays silent without a word.
use crate::flow::{Core, lock};
use blitz_core::tr;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// Dropping it ends the playback.
static NOW: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);
static COUNT: AtomicU64 = AtomicU64::new(0);

pub fn stop() {
    *lock(&NOW) = None;
}

/// Plays and tells the pages at which second it is, then nothing at the end. The answer is the number these messages carry.
/// `from` is the second of a meeting to start at; without it, `id` is a dictated text.
pub fn play(c: &Arc<Core>, id: u64, from: Option<f64>) -> Result<u64, String> {
    stop();
    let p = from.map_or_else(|| c.store().audio(id), |_| c.store().meeting(id));
    if !p.exists() {
        return Err(tr("The recording is no longer here.", "Bản ghi âm không còn.").into());
    }
    let (n, c, from) = (COUNT.fetch_add(1, Relaxed) + 1, c.clone(), from.unwrap_or(0.0).max(0.0));
    let (tx, stopped) = mpsc::channel::<()>();
    let (up, ready) = mpsc::channel();
    // the stream lives on its own thread, which some systems require
    std::thread::spawn(move || {
        let mut out = match device::Out::open(&p, from) {
            Ok(o) => o,
            Err(e) => return drop(up.send(Err(e))),
        };
        up.send(Ok(())).ok();
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(Duration::from_millis(50)) {
            let Some(at) = out.at() else { break };
            c.say("play", json!({"n": n, "at": from + at}));
        }
        drop(out);
        c.say("play", json!({"n": n, "at": null}));
    });
    *lock(&NOW) = Some(tx);
    ready.recv_timeout(Duration::from_secs(4)).map_err(|_| tr("The speakers do not respond.", "Loa không phản hồi."))??;
    Ok(n)
}

#[cfg(target_os = "android")]
mod device {
    use super::*;
    /// Android's own player.
    pub struct Out(f64);
    impl Out {
        pub fn open(p: &Path, from: f64) -> Result<Self, String> {
            crate::os::play(p, from).map(|_| Out(from))
        }
        /// Seconds played so far; nothing at the end.
        pub fn at(&mut self) -> Option<f64> {
            crate::os::played().map(|at| (at - self.0).max(0.0))
        }
    }
    impl Drop for Out {
        fn drop(&mut self) {
            crate::os::play_stop();
        }
    }
}

#[cfg(not(target_os = "android"))]
mod device {
    use super::*;
    use blitz_core::{sound::Sound, wav};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Error, ErrorKind, FromSample, SampleFormat, SizedSample};
    use std::sync::atomic::AtomicBool;

    #[derive(Default)]
    struct State {
        /// Samples handed to the device.
        at: AtomicU64,
        lost: AtomicBool,
    }

    /// Gives the sound piece by piece, at the rate of the device. Hours of it would not fit in memory.
    type Source = Box<dyn FnMut() -> Option<Vec<f32>>>;

    pub struct Out {
        _stream: cpal::Stream,
        state: Arc<State>,
        rate: f64,
        from: Source,
        to: mpsc::SyncSender<Vec<f32>>,
        /// What found no room yet.
        next: Option<Vec<f32>>,
        sent: u64,
    }

    fn say(e: &Error) -> String {
        match e.kind() {
            ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => tr("No speakers were found.", "Không thấy loa nào.").into(),
            ErrorKind::DeviceBusy => tr("Another app is using the speakers.", "App khác đang giữ loa.").into(),
            _ => tr!("Could not play the sound ({e}).", "Không phát được tiếng ({e})."),
        }
    }

    fn build<T: SizedSample + FromSample<f32> + Send + 'static>(d: &cpal::Device, c: cpal::StreamConfig, rx: mpsc::Receiver<Vec<f32>>, s: Arc<State>) -> Result<cpal::Stream, Error> {
        let (ch, bad) = (c.channels.max(1) as usize, s.clone());
        let mut x = vec![].into_iter();
        d.build_output_stream(
            c,
            move |out: &mut [T], _: &_| {
                let mut n = 0;
                for f in out.chunks_mut(ch) {
                    let mut v = x.next();
                    while v.is_none() && let Ok(more) = rx.try_recv() {
                        x = more.into_iter();
                        v = x.next();
                    }
                    n += v.is_some() as u64;
                    f.fill(<T as FromSample<f32>>::from_sample_(v.unwrap_or(0.0)));
                }
                s.at.fetch_add(n, Relaxed);
            },
            move |e| {
                if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                    bad.lost.store(true, Relaxed);
                }
            },
            None,
        )
    }

    /// Our own short recordings are read whole, the small files of meetings bit by bit.
    fn source(p: &Path, from: f64, rate: u32) -> Result<Source, String> {
        let gone = |_| tr("The recording is no longer here.", "Bản ghi âm không còn.").to_string();
        if p.extension().is_some_and(|e| e == "wav") {
            let mut x = Some(wav::at_rate(&wav::read(p).map_err(gone)?, rate));
            return Ok(Box::new(move || x.take()));
        }
        let mut f = Sound::open(std::fs::File::open(p).map_err(gone)?, &p.to_string_lossy())?;
        if from > 0.0 && !f.seek(from) {
            return Ok(Box::new(|| None));
        }
        let mut down = None::<(u32, wav::Resampler)>;
        Ok(Box::new(move || {
            let (own, x) = f.next().ok()??;
            if down.as_ref().is_none_or(|d| d.0 != own) {
                down = Some((own, wav::Resampler::between(own, rate)));
            }
            let mut y = vec![];
            down.as_mut()?.1.push(&x, &mut y);
            Some(y)
        }))
    }

    impl Out {
        pub fn open(p: &Path, from: f64) -> Result<Self, String> {
            let d = cpal::default_host().default_output_device().ok_or(tr("No speakers were found.", "Không thấy loa nào."))?;
            let c = d.default_output_config().map_err(|e| say(&e))?;
            let (f, c) = (c.sample_format(), cpal::StreamConfig::from(c));
            let (rate, from) = (c.sample_rate, source(p, from, c.sample_rate)?);
            // a packet lasts 20 ms and `at` comes by every 50: this is enough for a second of other work
            let (to, rx) = mpsc::sync_channel(50);
            let state = Arc::new(State::default());
            let s = state.clone();
            let r = match f {
                SampleFormat::F32 => build::<f32>(&d, c, rx, s),
                SampleFormat::I16 => build::<i16>(&d, c, rx, s),
                SampleFormat::I32 => build::<i32>(&d, c, rx, s),
                SampleFormat::U16 => build::<u16>(&d, c, rx, s),
                SampleFormat::I8 => build::<i8>(&d, c, rx, s),
                SampleFormat::U8 => build::<u8>(&d, c, rx, s),
                _ => return Err(tr("These speakers use an unknown sound format.", "Loa này dùng định dạng âm thanh lạ.").into()),
            }
            .map_err(|e| say(&e))?;
            let mut o = Out { _stream: r, state, rate: rate as f64, from, to, next: None, sent: 0 };
            o.feed();
            o._stream.play().map_err(|e| say(&e))?;
            Ok(o)
        }
        /// Hands over as much as there is room for. True once all of it is.
        fn feed(&mut self) -> bool {
            loop {
                let Some(x) = self.next.take().or_else(|| (self.from)()) else { return true };
                let n = x.len() as u64;
                match self.to.try_send(x) {
                    Ok(()) => self.sent += n,
                    Err(mpsc::TrySendError::Full(x)) => {
                        self.next = Some(x);
                        return false;
                    }
                    Err(_) => return true,
                }
            }
        }
        /// Seconds played so far; nothing at the end.
        pub fn at(&mut self) -> Option<f64> {
            let (all, at) = (self.feed(), self.state.at.load(Relaxed));
            if all && at >= self.sent {
                // the last of it is still on its way to the loudspeaker
                std::thread::sleep(Duration::from_millis(150));
                return None;
            }
            (!self.state.lost.load(Relaxed)).then_some(at as f64 / self.rate)
        }
    }
}

//! Plays a kept recording. The page could do it too, but Windows has one volume for the web pages of all apps together,
//! and once that is turned down to nothing a page stays silent without a word.
use crate::flow::{Core, lock};
use blitz_core::{tr, wav};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Error, ErrorKind, FromSample, SampleFormat, SizedSample};
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// Dropping it ends the playback.
static NOW: Mutex<Option<mpsc::Sender<()>>> = Mutex::new(None);
static COUNT: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct State {
    /// Samples handed to the device.
    at: AtomicUsize,
    lost: AtomicBool,
}

fn say(e: &Error) -> String {
    match e.kind() {
        ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => tr("No speakers were found.", "Không thấy loa nào.").into(),
        ErrorKind::DeviceBusy => tr("Another app is using the speakers.", "App khác đang giữ loa.").into(),
        _ => tr!("Could not play the sound ({e}).", "Không phát được tiếng ({e})."),
    }
}

fn build<T: SizedSample + FromSample<f32> + Send + 'static>(d: &cpal::Device, c: cpal::StreamConfig, x: Vec<f32>, s: Arc<State>) -> Result<cpal::Stream, Error> {
    let (ch, bad) = (c.channels.max(1) as usize, s.clone());
    d.build_output_stream(
        c,
        move |out: &mut [T], _: &_| {
            let mut n = s.at.load(Relaxed);
            for f in out.chunks_mut(ch) {
                f.fill(<T as FromSample<f32>>::from_sample_(x.get(n).copied().unwrap_or(0.0)));
                n += 1;
            }
            s.at.store(n, Relaxed);
        },
        move |e| {
            if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                bad.lost.store(true, Relaxed);
            }
        },
        None,
    )
}

/// Starts the sound. The number is how many samples there are.
fn open(x: &[f32], s: Arc<State>) -> Result<(cpal::Stream, usize), String> {
    let d = cpal::default_host().default_output_device().ok_or(tr("No speakers were found.", "Không thấy loa nào."))?;
    let c = d.default_output_config().map_err(|e| say(&e))?;
    let (f, c) = (c.sample_format(), cpal::StreamConfig::from(c));
    let x = wav::at_rate(x, c.sample_rate);
    let n = x.len();
    let r = match f {
        SampleFormat::F32 => build::<f32>(&d, c, x, s),
        SampleFormat::I16 => build::<i16>(&d, c, x, s),
        SampleFormat::I32 => build::<i32>(&d, c, x, s),
        SampleFormat::U16 => build::<u16>(&d, c, x, s),
        SampleFormat::I8 => build::<i8>(&d, c, x, s),
        SampleFormat::U8 => build::<u8>(&d, c, x, s),
        _ => return Err(tr("These speakers use an unknown sound format.", "Loa này dùng định dạng âm thanh lạ.").into()),
    }
    .map_err(|e| say(&e))?;
    r.play().map_err(|e| say(&e))?;
    Ok((r, n))
}

pub fn stop() {
    *lock(&NOW) = None;
}

/// Plays from the start and tells the pages how far it is, from 0 to 1, then nothing at the end. The answer is the number these messages carry.
pub fn play(c: &Arc<Core>, id: u64) -> Result<u64, String> {
    stop();
    let p = c.store().audio(id);
    let x = wav::read(&p).map_err(|_| tr("The recording is no longer here.", "Bản ghi âm không còn."))?;
    let (n, c) = (COUNT.fetch_add(1, Relaxed) + 1, c.clone());
    let (tx, stopped) = mpsc::channel::<()>();
    let (up, ready) = mpsc::channel();
    // the stream lives on its own thread, which some systems require
    std::thread::spawn(move || {
        let s = Arc::new(State::default());
        let (stream, all) = match open(&x, s.clone()) {
            Ok(r) => r,
            Err(e) => return drop(up.send(Err(e))),
        };
        up.send(Ok(())).ok();
        while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(Duration::from_millis(50)) {
            let at = s.at.load(Relaxed);
            if at >= all {
                // the last of it is still on its way to the loudspeaker
                std::thread::sleep(Duration::from_millis(150));
                break;
            }
            if s.lost.load(Relaxed) {
                break;
            }
            c.say("play", json!({"n": n, "at": at as f64 / all as f64}));
        }
        drop(stream);
        c.say("play", json!({"n": n, "at": null}));
    });
    *lock(&NOW) = Some(tx);
    ready.recv_timeout(Duration::from_secs(4)).map_err(|_| tr("The speakers do not respond.", "Loa không phản hồi."))??;
    Ok(n)
}

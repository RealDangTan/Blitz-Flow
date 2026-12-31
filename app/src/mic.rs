//! Sound in: the microphone, or what the computer is playing. Always 16 kHz mono.
use blitz_core::tr;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

pub type Sink = Box<dyn FnMut(&[f32]) + Send>;

/// Recording goes on until this is dropped.
pub struct Mic {
    _stop: mpsc::Sender<()>,
    /// Set when the device went away mid-recording.
    pub lost: Arc<Mutex<Option<String>>>,
}

#[cfg_attr(target_os = "android", allow(dead_code))]
#[derive(Clone)]
pub enum From {
    Mic(String),
    Computer,
}

/// Plays a WAV file as if it were spoken, for automatic tests on machines with no microphone.
fn fake(mut sink: Sink, path: String) -> Result<Mic, String> {
    let x = blitz_core::wav::read(path.as_ref()).map_err(|e| e.to_string())?;
    let (tx, rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let start = std::time::Instant::now();
        for (i, c) in x.chunks(800).chain(std::iter::repeat(&[0.0f32; 800][..])).enumerate() {
            let due = Duration::from_millis(50 * i as u64);
            if let Err(mpsc::RecvTimeoutError::Disconnected) = rx.recv_timeout(due.saturating_sub(start.elapsed())) {
                return;
            }
            sink(c);
        }
    });
    Ok(Mic { _stop: tx, lost: Arc::default() })
}

pub fn open(from: From, sink: Sink) -> Result<Mic, String> {
    // stands in for the microphone only, so that the sound of the computer can be tested for real
    if matches!(from, From::Mic(_)) && let Ok(p) = std::env::var("BLITZFLOW_TEST_WAV") {
        return fake(sink, p);
    }
    // only root or the app itself can put a file here
    #[cfg(target_os = "android")]
    if let Some(p) = Some(crate::os::dirs().0.join("test.wav")).filter(|p| p.exists()) {
        return fake(sink, p.to_string_lossy().into());
    }
    device::open(from, sink)
}
pub use device::list;

#[cfg(not(target_os = "android"))]
mod device {
    use super::*;
    use blitz_core::wav::Resampler;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Error, ErrorKind, FromSample, SampleFormat, SizedSample};

    pub fn list() -> Vec<String> {
        let h = cpal::default_host();
        let mut v: Vec<String> = h.input_devices().into_iter().flatten().filter_map(|d| Some(d.description().ok()?.name().to_string())).collect();
        v.dedup();
        v
    }

    fn say(e: &Error) -> String {
        match e.kind() {
            ErrorKind::PermissionDenied => tr("BlitzFlow is not allowed to use the microphone.", "Máy chưa cho BlitzFlow dùng micro.").into(),
            ErrorKind::DeviceNotAvailable | ErrorKind::HostUnavailable => tr("No microphone was found.", "Không thấy micro nào.").into(),
            ErrorKind::DeviceBusy => tr("Another app is using the microphone.", "App khác đang giữ micro.").into(),
            _ => tr!("Could not open the microphone ({e}).", "Không mở được micro ({e})."),
        }
    }

    fn build<T: SizedSample + Send + 'static>(d: &cpal::Device, c: cpal::StreamConfig, mut sink: Sink, lost: Arc<Mutex<Option<String>>>) -> Result<cpal::Stream, Error>
    where
        f32: FromSample<T>,
    {
        let ch = c.channels.max(1) as usize;
        let (mut r, mut mono, mut out) = (Resampler::new(c.sample_rate), vec![], vec![]);
        d.build_input_stream(
            c,
            move |x: &[T], _: &_| {
                mono.clear();
                mono.extend(x.chunks_exact(ch).map(|f| f.iter().map(|s| <f32 as FromSample<T>>::from_sample_(*s)).sum::<f32>() / ch as f32));
                out.clear();
                r.push(&mono, &mut out);
                sink(&out);
            },
            move |e| {
                if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                    *lost.lock().unwrap() = Some(say(&e));
                }
            },
            None,
        )
    }

    fn start(from: From, sink: Sink, lost: Arc<Mutex<Option<String>>>) -> Result<cpal::Stream, String> {
        let h = cpal::default_host();
        let (d, c) = match &from {
            // an output device opened for input gives what it is playing
            From::Computer => {
                let d = h.default_output_device().ok_or(tr("No speakers were found, so the other side can’t be recorded.", "Không thấy loa để ghi tiếng bên kia."))?;
                let c = d.default_output_config().map_err(|e| say(&e))?;
                (d, c)
            }
            From::Mic(name) => {
                let named = if name.is_empty() { None } else { h.input_devices().ok().and_then(|mut l| l.find(|d| d.description().is_ok_and(|x| x.name() == name))) };
                let d = named.or_else(|| h.default_input_device()).ok_or(tr("No microphone was found.", "Không thấy micro nào."))?;
                let c = d.default_input_config().map_err(|e| say(&e))?;
                (d, c)
            }
        };
        let f = c.sample_format();
        let c: cpal::StreamConfig = c.into();
        let s = match f {
            SampleFormat::F32 => build::<f32>(&d, c, sink, lost),
            SampleFormat::I16 => build::<i16>(&d, c, sink, lost),
            SampleFormat::I32 => build::<i32>(&d, c, sink, lost),
            SampleFormat::U16 => build::<u16>(&d, c, sink, lost),
            SampleFormat::I8 => build::<i8>(&d, c, sink, lost),
            SampleFormat::U8 => build::<u8>(&d, c, sink, lost),
            _ => return Err(tr("This microphone uses an unknown format. Choose another one.", "Micro dùng định dạng lạ, hãy chọn micro khác.").into()),
        }
        .map_err(|e| say(&e))?;
        s.play().map_err(|e| say(&e))?;
        Ok(s)
    }

    pub fn open(from: From, sink: Sink) -> Result<Mic, String> {
        // the stream lives on its own thread, which some systems require
        let (stop, wait) = mpsc::channel::<()>();
        let (up, ready) = mpsc::channel();
        let lost: Arc<Mutex<Option<String>>> = Arc::default();
        let l = lost.clone();
        std::thread::spawn(move || match start(from, sink, l) {
            Ok(_stream) => {
                up.send(Ok(())).ok();
                wait.recv().ok();
            }
            Err(e) => {
                up.send(Err(e)).ok();
            }
        });
        ready.recv_timeout(Duration::from_secs(4)).map_err(|_| tr("The microphone does not respond.", "Micro không phản hồi."))??;
        Ok(Mic { _stop: stop, lost })
    }
}

#[cfg(target_os = "android")]
mod device {
    use super::*;
    pub fn list() -> Vec<String> {
        vec![]
    }
    pub fn open(from: From, sink: Sink) -> Result<Mic, String> {
        if matches!(from, From::Computer) {
            return Err(tr("Android doesn’t let apps record each other.", "Android không cho ghi tiếng của app khác.").into());
        }
        let (stop, wait) = mpsc::channel::<()>();
        crate::os::mic_start(sink)?;
        std::thread::spawn(move || {
            wait.recv().ok();
            crate::os::mic_stop();
        });
        Ok(Mic { _stop: stop, lost: Arc::default() })
    }
}

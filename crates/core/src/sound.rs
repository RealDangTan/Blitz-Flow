//! Sound files from elsewhere: whatever a phone, a recorder or a chat app writes becomes the one format this app reads.
use crate::{tr, wav};
use std::fs::File;
use std::path::Path;
use std::sync::OnceLock;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_AAC};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatReader, TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;

/// What the file dialog offers. Of a video only the sound is read.
pub const KINDS: [&str; 18] = ["mp3", "m4a", "m4b", "aac", "wav", "flac", "ogg", "oga", "opus", "aif", "aiff", "caf", "mka", "webm", "mp4", "m4v", "mov", "mkv"];
/// Lengths in a WAV file are 32-bit numbers, which is 37 hours.
const LONGEST: u64 = 36 * 3600;

fn codecs() -> &'static CodecRegistry {
    static ALL: OnceLock<CodecRegistry> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut r = CodecRegistry::new();
        symphonia::default::register_enabled_codecs(&mut r);
        r.register_audio_decoder::<symphonia_opus::OpusDecoder>();
        r
    })
}

/// HE-AAC is ordinary AAC of the lower half of the sound plus hints for the upper half, which the decoder does not know.
/// Speech recognition stops at 8 kHz, so the lower half is all it needs: this describes the file as just that.
fn plain_aac(p: &AudioCodecParameters) -> Option<AudioCodecParameters> {
    let x = p.extra_data.as_deref().filter(|x| p.codec == CODEC_ID_AAC && x.len() >= 2)?;
    let (kind, rate, sides) = (x[0] >> 3, (x[0] & 7) << 1 | x[1] >> 7, x[1] >> 3 & 15);
    let mut q = p.clone();
    q.extra_data = Some([2 << 3 | rate >> 1, (rate & 1) << 7 | sides << 3].into());
    (matches!(kind, 2 | 5 | 29) && rate < 13).then_some(q)
}

/// The track with the sound, and what turns it into samples.
fn track(f: &dyn FormatReader) -> Result<(u32, Box<dyn AudioDecoder>), String> {
    let t = f.default_track(TrackType::Audio).ok_or(tr("There is no sound in this file.", "File này không có tiếng."))?;
    let p = t.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(strange)?;
    let make = |p: &AudioCodecParameters| codecs().make_audio_decoder(p, &AudioDecoderOptions::default());
    let d = make(p).or_else(|e| plain_aac(p).ok_or(e).and_then(|p| make(&p))).map_err(|_| strange())?;
    Ok((t.id, d))
}

fn strange() -> String {
    tr("BlitzFlow can’t read this file. If it plays elsewhere, convert it to MP3 or WAV and try again.", "BlitzFlow không đọc được file này. Nếu app khác vẫn mở được, đổi nó sang MP3 hay WAV rồi thử lại.").into()
}

/// Writes the sound of `from`, a file called `name`, to `to` as our own WAV and gives back its length in seconds. Holds
/// only a moment of it in memory. `go` is asked now and then; once it says no, this ends with an error nobody needs to see.
pub fn convert(from: File, name: &str, to: &Path, go: impl Fn() -> bool) -> Result<f32, String> {
    let r = write(from, name, to, go);
    if r.is_err() {
        std::fs::remove_file(to).ok();
    }
    r
}

fn write(from: File, name: &str, to: &Path, go: impl Fn() -> bool) -> Result<f32, String> {
    let full = |e: std::io::Error| tr!("Could not write the file ({e}).", "Không ghi được file ({e}).");
    let mut hint = Hint::new();
    if let Some(e) = Path::new(name).extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let mut f = symphonia::default::get_probe().probe(&hint, MediaSourceStream::new(Box::new(from), Default::default()), Default::default(), Default::default()).map_err(|_| strange())?;
    let (mut id, mut dec) = track(&*f)?;
    let mut w = wav::Writer::create(to).map_err(full)?;
    let (mut all, mut mono, mut out, mut down) = (vec![], vec![], vec![], None::<(u32, wav::Resampler)>);
    let (mut n, mut asked) = (0u64, 0u64);
    loop {
        let p = match f.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            // recordings glued together: each one describes itself
            Err(Error::ResetRequired) => {
                (id, dec) = track(&*f)?;
                continue;
            }
            // cut off in the middle, as a recorder with an empty battery leaves it: what is there still counts
            Err(_) => break,
        };
        if p.track_id != id {
            continue;
        }
        let b = match dec.decode(&p) {
            Ok(b) => b,
            Err(Error::DecodeError(_) | Error::IoError(_)) => continue,
            Err(Error::ResetRequired) => {
                dec.reset();
                continue;
            }
            Err(_) => return Err(strange()),
        };
        let (rate, ch) = (b.spec().rate(), b.spec().channels().count().max(1));
        all.resize(b.samples_interleaved(), 0f32);
        b.copy_to_slice_interleaved(&mut all);
        mono.clear();
        mono.extend(all.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32));
        if down.as_ref().is_none_or(|d| d.0 != rate) {
            down = Some((rate, wav::Resampler::new(rate.max(1))));
        }
        out.clear();
        if let Some((_, r)) = &mut down {
            r.push(&mono, &mut out);
        }
        w.push(&out).map_err(full)?;
        n += out.len() as u64;
        if n > LONGEST * wav::RATE as u64 {
            return Err(tr("This file is longer than 36 hours. Cut it into shorter ones.", "File này dài hơn 36 giờ. Cắt ngắn ra rồi thử lại.").into());
        }
        if n - asked > 10 * wav::RATE as u64 {
            asked = n;
            if !go() {
                return Err(String::new());
            }
        }
    }
    w.finish().map_err(full)?;
    if n == 0 { Err(tr("There is no sound in this file.", "File này không có tiếng.").into()) } else { Ok(n as f32 / wav::RATE as f32) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn tests() -> PathBuf {
        std::env::var("BLITZFLOW_SOUNDS").map_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/audio"), Into::into)
    }
    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("blitz-sound-{}-{name}", std::process::id()))
    }
    fn open(from: &Path, to: &Path, go: impl Fn() -> bool) -> Result<f32, String> {
        convert(File::open(from).unwrap(), &from.to_string_lossy(), to, go)
    }
    fn read(from: &Path) -> Result<Vec<f32>, String> {
        let to = temp(&format!("{}.wav", from.file_name().unwrap().to_string_lossy()));
        let secs = open(from, &to, || true)?;
        let x = wav::read(&to).unwrap();
        std::fs::remove_file(to).ok();
        assert!((secs - x.len() as f32 / 16_000.0).abs() < 0.01);
        Ok(x)
    }
    /// How loud it is, every 10 ms.
    fn shape(x: &[f32]) -> Vec<f32> {
        x.windows(800).step_by(160).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect()
    }
    /// 1 when both rise and fall together; encoders may put up to 0.2 s of silence in front.
    fn alike(a: &[f32], b: &[f32]) -> f32 {
        let (a, b) = (shape(a), shape(b));
        (0..20).map(|by| {
            let p: Vec<_> = a.iter().zip(&b[by..]).collect();
            let n = p.len() as f32;
            let (ma, mb) = (p.iter().map(|x| x.0).sum::<f32>() / n, p.iter().map(|x| x.1).sum::<f32>() / n);
            let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
            for (x, y) in p {
                ab += (x - ma) * (y - mb);
                aa += (x - ma) * (x - ma);
                bb += (y - mb) * (y - mb);
            }
            ab / (aa * bb).sqrt()
        }).fold(0.0, f32::max)
    }
    #[test]
    fn every_kind_of_file_sounds_like_the_original() {
        let was = wav::read(&tests().join("vi.wav")).unwrap();
        let mut n = 0;
        for f in std::fs::read_dir(tests()).unwrap().map(|f| f.unwrap().path()).filter(|f| KINDS.iter().any(|k| f.extension().is_some_and(|e| e == *k))) {
            let x = read(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            let (long, a) = (x.len() as f32 / was.len() as f32, alike(&was, &x));
            assert!((0.97..1.05).contains(&long) && a > 0.97, "{}: {long} times as long, {a} alike", f.display());
            n += 1;
        }
        assert!(n >= 5, "{n}");
    }
    #[test]
    fn a_file_cut_short_gives_what_is_there() {
        let (p, b) = (temp("cut.mp3"), std::fs::read(tests().join("vi.mp3")).unwrap());
        std::fs::write(&p, &b[..b.len() / 2]).unwrap();
        let x = read(&p).unwrap();
        let was = wav::read(&tests().join("vi.wav")).unwrap();
        assert!((0.4..0.6).contains(&(x.len() as f32 / was.len() as f32)));
        std::fs::remove_file(p).ok();
    }
    #[test]
    fn what_is_not_sound_is_refused_and_leaves_nothing_behind() {
        let (p, to) = (temp("no.mp3"), temp("no.wav"));
        for b in [&b""[..], b"hello", &[0u8; 9000], b"RIFFxxxxWAVE"] {
            std::fs::write(&p, b).unwrap();
            assert!(open(&p, &to, || true).is_err() && !to.exists());
        }
        std::fs::remove_file(&p).ok();
        // nobody wants it any more
        assert!(open(&tests().join("vi.wav"), &to, || true).is_ok() && to.exists());
        let long = temp("long.wav");
        wav::write(&long, &vec![0.1; 16_000 * 25]).unwrap();
        assert_eq!(open(&long, &to, || false).unwrap_err(), "");
        assert!(!to.exists());
        std::fs::remove_file(long).ok();
    }
}

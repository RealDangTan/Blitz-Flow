//! Sound files from elsewhere: whatever a phone, a recorder or a chat app writes becomes the one format this app reads.
//! And the other way round: a long recording is kept as a small file to be played again.
use crate::{tr, wav};
use opus_pure::{Application, MAX_PACKET_BYTES, OggOpusWriter, OpusEncoder, OpusHead};
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_AAC};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatReader, SeekMode, SeekTo, TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::units::Time;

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

/// A sound file that is being read, all its voices as one.
pub struct Sound {
    f: Box<dyn FormatReader>,
    id: u32,
    dec: Box<dyn AudioDecoder>,
    all: Vec<f32>,
}

impl Sound {
    pub fn open(from: File, name: &str) -> Result<Self, String> {
        let mut hint = Hint::new();
        if let Some(e) = Path::new(name).extension().and_then(|e| e.to_str()) {
            hint.with_extension(e);
        }
        let f = symphonia::default::get_probe().probe(&hint, MediaSourceStream::new(Box::new(from), Default::default()), Default::default(), Default::default()).map_err(|_| strange())?;
        let (id, dec) = track(&*f)?;
        Ok(Self { f, id, dec, all: vec![] })
    }
    /// The next moment of it and how many samples a second has there; nothing at the end.
    pub fn next(&mut self) -> Result<Option<(u32, Vec<f32>)>, String> {
        loop {
            let p = match self.f.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(None),
                // recordings glued together: each one describes itself
                Err(Error::ResetRequired) => {
                    (self.id, self.dec) = track(&*self.f)?;
                    continue;
                }
                // cut off in the middle, as a recorder with an empty battery leaves it: what is there still counts
                Err(_) => return Ok(None),
            };
            if p.track_id != self.id {
                continue;
            }
            let b = match self.dec.decode(&p) {
                Ok(b) => b,
                Err(Error::DecodeError(_) | Error::IoError(_)) => continue,
                Err(Error::ResetRequired) => {
                    self.dec.reset();
                    continue;
                }
                Err(_) => return Err(strange()),
            };
            let (rate, ch) = (b.spec().rate().max(1), b.spec().channels().count().max(1));
            self.all.resize(b.samples_interleaved(), 0f32);
            b.copy_to_slice_interleaved(&mut self.all);
            return Ok(Some((rate, self.all.chunks_exact(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect())));
        }
    }
    /// Goes on `secs` after the start. False when there is nothing any more.
    pub fn seek(&mut self, secs: f64) -> bool {
        let Some(time) = Time::try_from_secs_f64(secs) else { return false };
        self.dec.reset();
        self.f.seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.id) }).is_ok()
    }
}

/// Keeps our own `tracks`, which run side by side, as one small file to play: 11 MB an hour instead of 115 for each.
/// `go` is asked now and then; once it says no, this ends with an error nobody needs to see.
pub fn pack(tracks: &[PathBuf], to: &Path, go: impl Fn() -> bool) -> Result<(), String> {
    let r = shrink(tracks, to, go);
    if r.is_err() {
        std::fs::remove_file(to).ok();
    }
    r
}

fn shrink(tracks: &[PathBuf], to: &Path, go: impl Fn() -> bool) -> Result<(), String> {
    const FRAME: usize = wav::RATE as usize / 50;
    let say = |e: opus_pure::Error| e.to_string();
    let mut mix = wav::Mix::open(tracks).map_err(|e| e.to_string())?;
    let mut enc = OpusEncoder::new(wav::RATE as i32, 1, Application::Voip).map_err(say)?;
    (enc.bitrate_bps, enc.complexity) = (24_000, 5);
    let head = OpusHead::for_encoder(&enc, wav::RATE);
    // the encoder is a few milliseconds behind, and they have to come out as well
    let (mut end, late) = (head.pre_skip as i64, enc.lookahead());
    let mut w = OggOpusWriter::new(BufWriter::new(File::create(to).map_err(|e| e.to_string())?), head).map_err(say)?;
    let (mut x, mut out, mut n, mut over) = ([0f32; FRAME], vec![0; MAX_PACKET_BYTES], 0u32, 0);
    while over < late {
        let got = mix.fill(&mut x).map_err(|e| e.to_string())?;
        end += got as i64 * (48_000 / wav::RATE as i64);
        over += FRAME - got;
        let len = enc.encode(&x, FRAME, &mut out).map_err(say)?;
        let left = (end - w.granule()).clamp(0, 960);
        w.write_packet_with_duration(&out[..len], if over < late { 960 } else { left as u32 }).map_err(say)?;
        n += 1;
        if n % 500 == 0 && !go() {
            return Err(String::new());
        }
    }
    w.finish().map_err(say)?;
    Ok(())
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
    let mut f = Sound::open(from, name)?;
    let mut w = wav::Writer::create(to).map_err(full)?;
    let (mut out, mut down) = (vec![], None::<(u32, wav::Resampler)>);
    let (mut n, mut asked) = (0u64, 0u64);
    while let Some((rate, x)) = f.next()? {
        if down.as_ref().is_none_or(|d| d.0 != rate) {
            down = Some((rate, wav::Resampler::new(rate)));
        }
        out.clear();
        if let Some((_, r)) = &mut down {
            r.push(&x, &mut out);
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
    fn a_meeting_is_kept_small_and_plays_from_anywhere() {
        // one side speaks at once, the other begins as the first ends
        let one = wav::read(&tests().join("vi.wav")).unwrap();
        let [me, them, to] = ["me.wav", "them.wav", "both.opus"].map(temp);
        let later: Vec<f32> = vec![0.0; one.len()].into_iter().chain(one.iter().copied()).collect();
        wav::write(&me, &one).unwrap();
        wav::write(&them, &later).unwrap();
        pack(&[me.clone(), them.clone()], &to, || true).unwrap();
        let (size, both) = (std::fs::metadata(&to).unwrap().len() as f32, [&one[..], &one[..]].concat());
        assert!(size * 9.0 < std::fs::metadata(&them).unwrap().len() as f32, "{size}");
        let x = read(&to).unwrap();
        // our reader does not cut the few milliseconds the encoder is behind
        assert!(x.len().abs_diff(both.len()) < 640, "{} {}", x.len(), both.len());
        assert!(alike(&both, &x) > 0.97, "{}", alike(&both, &x));
        // from the middle on it is the second speaker alone
        let mut f = Sound::open(File::open(&to).unwrap(), "both.opus").unwrap();
        assert!(!f.seek(60.0) && f.seek(one.len() as f64 / 16_000.0));
        let (mut r, mut y) = (wav::Resampler::new(48_000), vec![]);
        while let Some((rate, x)) = f.next().unwrap() {
            assert_eq!(rate, 48_000);
            r.push(&x, &mut y);
        }
        assert!(y.len().abs_diff(one.len()) < 1600 && alike(&one, &y) > 0.97, "{} {}", y.len(), alike(&one, &y));
        // no longer wanted half way: nothing stays
        wav::write(&me, &vec![0.0; 16_000 * 20]).unwrap();
        assert!(pack(&[me.clone()], &to, || false).is_err() && !to.exists());
        pack(&[], &to, || true).unwrap();
        for p in [me, them, to] {
            std::fs::remove_file(p).ok();
        }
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

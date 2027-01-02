//! 16 kHz mono 16-bit WAV, the only format the app writes.
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const RATE: u32 = 16_000;

fn header(bytes: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    h[..4].copy_from_slice(b"RIFF");
    h[4..8].copy_from_slice(&(36u32.saturating_add(bytes)).to_le_bytes());
    h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes());
    h[20..22].copy_from_slice(&1u16.to_le_bytes());
    h[22..24].copy_from_slice(&1u16.to_le_bytes());
    h[24..28].copy_from_slice(&RATE.to_le_bytes());
    h[28..32].copy_from_slice(&(RATE * 2).to_le_bytes());
    h[32..34].copy_from_slice(&2u16.to_le_bytes());
    h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data");
    h[40..44].copy_from_slice(&bytes.to_le_bytes());
    h
}

fn pcm(s: &f32) -> [u8; 2] {
    ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()
}
/// A whole file in memory.
pub fn bytes(x: &[f32]) -> Vec<u8> {
    header(x.len() as u32 * 2).into_iter().chain(x.iter().flat_map(pcm)).collect()
}

/// Writes as audio arrives. The header is refreshed every few seconds, so a crash loses little of a long meeting.
pub struct Writer {
    f: BufWriter<File>,
    bytes: u32,
    since: u32,
}

impl Writer {
    pub fn create(p: &Path) -> io::Result<Self> {
        let mut f = BufWriter::new(File::create(p)?);
        f.write_all(&header(0))?;
        Ok(Self { f, bytes: 0, since: 0 })
    }
    pub fn push(&mut self, x: &[f32]) -> io::Result<()> {
        for s in x {
            self.f.write_all(&pcm(s))?;
        }
        let n = x.len() as u32 * 2;
        self.bytes += n;
        self.since += n;
        if self.since > RATE * 2 * 5 {
            self.since = 0;
            self.sync()?;
        }
        Ok(())
    }
    fn sync(&mut self) -> io::Result<()> {
        self.f.seek(SeekFrom::Start(0))?;
        self.f.write_all(&header(self.bytes))?;
        self.f.seek(SeekFrom::End(0))?;
        self.f.flush()
    }
    pub fn finish(mut self) -> io::Result<()> {
        self.sync()
    }
}

pub fn write(p: &Path, x: &[f32]) -> io::Result<()> {
    let mut w = Writer::create(p)?;
    w.push(x)?;
    w.finish()
}

/// Reads PCM16 WAV at any rate and channel count into 16 kHz mono.
pub fn read(p: &Path) -> io::Result<Vec<f32>> {
    let mut b = Vec::new();
    File::open(p)?.read_to_end(&mut b)?;
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "not a PCM WAV file");
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(bad());
    }
    let (mut i, mut ch, mut rate, mut fmt, mut bits) = (12, 1usize, RATE, 1u16, 16u16);
    while i + 8 <= b.len() {
        let len = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        let body = &b[i + 8..(i + 8).saturating_add(len).min(b.len())];
        if &b[i..i + 4] == b"fmt " && body.len() >= 16 {
            fmt = u16::from_le_bytes([body[0], body[1]]);
            ch = u16::from_le_bytes([body[2], body[3]]).max(1) as usize;
            rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            bits = u16::from_le_bytes([body[14], body[15]]);
        } else if &b[i..i + 4] == b"data" {
            let mono: Vec<f32> = match (fmt, bits) {
                (3, 32) => body.chunks_exact(4 * ch).map(|c| c.chunks_exact(4).map(|s| f32::from_le_bytes(s.try_into().unwrap())).sum::<f32>() / ch as f32).collect(),
                (1 | 0xFFFE, 16) => body.chunks_exact(2 * ch).map(|c| c.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).sum::<f32>() / ch as f32).collect(),
                _ => return Err(bad()),
            };
            return Ok(if rate == RATE { mono } else { tinyasr::lid::resample(&mono, rate, RATE) });
        }
        i = i.saturating_add(8).saturating_add(len + (len & 1));
    }
    Err(bad())
}

/// One of our own recordings, some minutes at a time: hours of sound would not fit in the memory of a phone.
pub struct Parts {
    f: BufReader<File>,
    /// Samples given out, and in the file.
    pub at: u64,
    pub all: u64,
    rest: Vec<f32>,
}

/// Samples in a part. The last one may be a fifth longer, so that no part is too short to tell its language.
const PART: usize = 300 * RATE as usize;

impl Parts {
    /// Goes on after the first `at` samples, which an earlier `Parts` gave out.
    pub fn open(p: &Path, at: u64) -> io::Result<Self> {
        let mut f = File::open(p)?;
        // the header of a recording that ended in a crash says too little
        let all = f.metadata()?.len().saturating_sub(44) / 2;
        let at = at.min(all);
        f.seek(SeekFrom::Start(44 + at * 2))?;
        Ok(Self { f: BufReader::new(f), at, all, rest: vec![] })
    }
}

/// Where to cut `x` so that no word is: in the middle of the quietest 0.4 s of its last minute.
fn pause(x: &[f32]) -> usize {
    const N: usize = 640;
    let from = x.len().saturating_sub(60 * RATE as usize);
    let e: Vec<f32> = x[from..].chunks_exact(N).map(|c| c.iter().map(|v| v * v).sum()).collect();
    let sums = e.windows(10).map(|w| w.iter().sum::<f32>());
    sums.enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).map_or(x.len(), |(i, _)| from + (i + 5) * N)
}

/// Each part with the second it starts at.
impl Iterator for Parts {
    type Item = io::Result<(f32, Vec<f32>)>;
    fn next(&mut self) -> Option<Self::Item> {
        let left = (self.all - self.at) as usize;
        if left == 0 {
            return None;
        }
        let last = left <= PART / 5 * 6;
        let mut b = vec![0; (if last { left } else { PART } - self.rest.len()) * 2];
        if let Err(e) = self.f.read_exact(&mut b) {
            self.at = self.all;
            return Some(Err(e));
        }
        let mut x = std::mem::take(&mut self.rest);
        x.extend(b.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0));
        if !last {
            self.rest = x.split_off(pause(&x));
        }
        let from = self.at as f32 / RATE as f32;
        self.at += x.len() as u64;
        Some(Ok((from, x)))
    }
}

/// Our own recordings on top of each other, a little at a time.
pub struct Mix(Vec<BufReader<File>>);

impl Mix {
    pub fn open(all: &[PathBuf]) -> io::Result<Self> {
        all.iter().map(|p| {
            let mut f = File::open(p)?;
            f.seek(SeekFrom::Start(44))?;
            Ok(BufReader::new(f))
        }).collect::<io::Result<_>>().map(Self)
    }
    /// Fills `out`, with silence after the end, and says how much of it is sound.
    pub fn fill(&mut self, out: &mut [f32]) -> io::Result<usize> {
        let (mut b, mut most) = (vec![], 0);
        out.fill(0.0);
        for f in &mut self.0 {
            b.clear();
            f.take(out.len() as u64 * 2).read_to_end(&mut b)?;
            most = most.max(b.len() / 2);
            out.iter_mut().zip(b.chunks_exact(2)).for_each(|(o, s)| *o += i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0);
        }
        out.iter_mut().for_each(|o| *o = o.clamp(-1.0, 1.0));
        Ok(most)
    }
}

/// 16 kHz sound at the rate a loudspeaker wants.
pub fn at_rate(x: &[f32], rate: u32) -> Vec<f32> {
    const HIGH: u32 = 48_000;
    let y = tinyasr::lid::resample(x, RATE, HIGH);
    if rate == HIGH {
        return y;
    }
    // three samples for every one there was: straight lines between them are good enough
    let n = (y.len() as u64 * rate as u64 / HIGH as u64) as usize;
    (0..n).map(|i| {
        let p = i as f64 * HIGH as f64 / rate as f64;
        let k = (p as usize).min(y.len() - 1);
        y[k] + (y[(k + 1).min(y.len() - 1)] - y[k]) * (p - k as f64) as f32
    }).collect()
}

/// Turns a stream into another rate without clicks at the block edges.
pub struct Resampler {
    step: f64,
    at: f64,
    taps: Vec<f32>,
    hist: Vec<f32>,
}

impl Resampler {
    /// To the rate of the app.
    pub fn new(from: u32) -> Self {
        Self::between(from, RATE)
    }
    pub fn between(from: u32, to: u32) -> Self {
        // windowed-sinc low-pass just under the lower Nyquist rate, then linear interpolation between samples
        let cut = (0.45 * (to as f64 / from as f64).min(1.0)).min(0.45);
        let n = if from <= to { 1 } else { 48 };
        let mut taps: Vec<f32> = (0..n)
            .map(|i| {
                let x = i as f64 - (n - 1) as f64 / 2.0;
                let s = if x == 0.0 { 2.0 * cut } else { (2.0 * std::f64::consts::PI * cut * x).sin() / (std::f64::consts::PI * x) };
                let w = if n == 1 { 1.0 } else { 0.5 - 0.5 * (2.0 * std::f64::consts::PI * (i as f64 + 0.5) / n as f64).cos() };
                (s * w) as f32
            })
            .collect();
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        Self { step: from as f64 / to as f64, at: 0.0, taps, hist: Vec::new() }
    }
    pub fn push(&mut self, x: &[f32], out: &mut Vec<f32>) {
        self.hist.extend_from_slice(x);
        let n = self.taps.len();
        let fir = |h: &[f32], i: usize| h[i..i + n].iter().zip(&self.taps).map(|(a, b)| a * b).sum::<f32>();
        while (self.at as usize) + n < self.hist.len() {
            let i = self.at as usize;
            let f = (self.at - i as f64) as f32;
            let a = fir(&self.hist, i);
            out.push(if f == 0.0 { a } else { a + (fir(&self.hist, i + 1) - a) * f });
            self.at += self.step;
        }
        let done = (self.at as usize).min(self.hist.len());
        self.hist.drain(..done);
        self.at -= done as f64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_bad_input() {
        let p = std::env::temp_dir().join(format!("blitz-wav-{}.wav", std::process::id()));
        let x: Vec<f32> = (0..16000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        write(&p, &x).unwrap();
        let y = read(&p).unwrap();
        assert_eq!(x.len(), y.len());
        assert!(x.iter().zip(&y).all(|(a, b)| (a - b).abs() < 1e-3));
        assert_eq!(std::fs::read(&p).unwrap(), bytes(&x));
        std::fs::write(&p, b"RIFFxxxxWAVEdata\xff\xff\xff\xffab").unwrap();
        assert!(read(&p).unwrap().len() <= 1);
        std::fs::write(&p, b"nope").unwrap();
        assert!(read(&p).is_err());
        std::fs::remove_file(&p).ok();
    }
    #[test]
    fn long_recordings_come_in_parts_cut_at_pauses() {
        let p = std::env::temp_dir().join(format!("blitz-parts-{}.wav", std::process::id()));
        // half a second of quiet every ten seconds
        let x: Vec<f32> = (0..700 * RATE).map(|i| if i % 160_000 < 8_000 { 0.0 } else { 0.25 }).collect();
        write(&p, &x).unwrap();
        let mut n = 0;
        let mut starts = vec![];
        for r in Parts::open(&p, 0).unwrap() {
            let (at, y) = r.unwrap();
            assert!((at - n as f32 / RATE as f32).abs() < 0.001 && y.len() <= PART / 5 * 6);
            assert!(n == 0 || n % 160_000 < 8_000 && x[n] == 0.0, "cut at {at}");
            assert!(y.iter().zip(&x[n..]).all(|(a, b)| (a - b).abs() < 1e-3));
            n += y.len();
            starts.push(at);
        }
        assert_eq!((n, starts.len()), (x.len(), 3));
        // stopped after the first part, the rest comes out just the same
        let mut p1 = Parts::open(&p, 0).unwrap();
        p1.next();
        let again: Vec<f32> = Parts::open(&p, p1.at).unwrap().map(|r| r.unwrap().0).collect();
        assert_eq!(again, starts[1..]);
        assert_eq!(Parts::open(&p, u64::MAX).unwrap().count(), 0);
        write(&p, &x[..350 * RATE as usize]).unwrap();
        assert_eq!(Parts::open(&p, 0).unwrap().count(), 1);
        write(&p, &[]).unwrap();
        assert_eq!(Parts::open(&p, 0).unwrap().count(), 0);
        std::fs::remove_file(p).ok();
    }
    #[test]
    fn plays_at_any_rate() {
        let x: Vec<f32> = (0..RATE).map(|i| (i as f32 / RATE as f32 * 440.0 * std::f32::consts::TAU).sin()).collect();
        for rate in [22_050u32, 44_100, 48_000, 96_000, 192_000] {
            let y = at_rate(&x, rate);
            assert!(y.len().abs_diff(rate as usize) < 4, "{rate}: {}", y.len());
            let crossings = y.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
            assert!((438..=441).contains(&crossings), "{rate}: {crossings}");
        }
        assert!(at_rate(&[], 44_100).is_empty());
    }
    #[test]
    fn resampler_keeps_tone_and_length_in_any_block_size() {
        for from in [8000u32, 16000, 44100, 48000] {
            let x: Vec<f32> = (0..from).map(|i| (i as f32 / from as f32 * 440.0 * std::f32::consts::TAU).sin()).collect();
            let mut r = Resampler::new(from);
            let mut out = vec![];
            for c in x.chunks(337) {
                r.push(c, &mut out);
            }
            assert!((out.len() as i32 - 16000).abs() < 40, "{from}: {}", out.len());
            let crossings = out.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
            assert!((438..=441).contains(&crossings), "{from}: {crossings}");
            let rms = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
            assert!((rms - 0.707).abs() < 0.02, "{from}: {rms}");
        }
    }
}

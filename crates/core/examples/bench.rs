//! bench <models dir> <packs dir> <language or auto:vi,en> <wav>... [-- hot words]: prints lang, seconds taken, seconds of audio, text.
use blitz_core::{asr::*, wav};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cut = a.iter().position(|x| x == "--").unwrap_or(a.len());
    let e = Engine::new(&a[0], &a[1]);
    let (want, langs) = a[2].split_once(':').unwrap_or((&a[2], ""));
    let langs: Vec<String> = langs.split(',').map(String::from).collect();
    for f in &a[3..cut] {
        let x = wav::read(f.as_ref()).unwrap();
        let t = std::time::Instant::now();
        let r = e.transcribe(&x, want, &langs, a.get(cut + 1..).unwrap_or(&[])).unwrap();
        println!("{f}\t{}\t{:.2}\t{:.1}\t{}", r.lang, t.elapsed().as_secs_f32(), x.len() as f32 / 16000.0, r.text());
    }
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        eprintln!("{}", s.lines().filter(|l| l.starts_with("VmHWM") || l.starts_with("VmRSS")).collect::<Vec<_>>().join(" "));
    }
}

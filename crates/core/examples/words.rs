//! words <models> <wav>: every word with its times and loudness, for looking at a mistake.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let x = blitz_core::wav::read(a[1].as_ref()).unwrap();
    let e = blitz_core::asr::Engine::new(&a[0], "packs");
    for w in e.transcribe(&x, "auto", &["vi".into(), "en".into()], &[]).unwrap().words {
        println!("{:6.2} {:6.2} {:.2} {}", w.s, w.e, w.v, w.t);
    }
    for (i, c) in x.chunks(3200).enumerate() {
        print!("{:.1}:{:.3} ", i as f32 * 0.2, (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt());
    }
    println!();
}

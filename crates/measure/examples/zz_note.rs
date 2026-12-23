//! Trial: awkward notes.
use measure::*;
use std::f64::consts::TAU;
fn s(x: f64) -> f64 { (TAU * x).sin() }
fn hz(n: f64) -> f64 { 440.0 * 2f64.powf((n - 69.0) / 12.0) }
fn saw(f: f64, t: f64, cut: f64) -> f64 { (1..=(18_000.0 / f) as usize).map(|n| { let n = n as f64; s(n * f * t) / n / (1.0 + (n * f / cut).powi(4)).sqrt() }).sum::<f64>() * 0.3 }
fn main() {
    let mut seed = 0x2545_f491_u32;
    let mut noise: Vec<f64> = (0..200_000).map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; 2.0 * seed as f64 / u32::MAX as f64 - 1.0 }).collect();
    let mut low = 0.0; let dull: Vec<f64> = noise.iter().map(|n| { low = 0.95 * low + 0.05 * n; low * 4.0 }).collect();
    let n = move |t: f64| noise[(t * 48_000.0) as usize % 200_000]; let _ = &mut low;
    let d = move |t: f64| dull[(t * 48_000.0) as usize % 200_000];
    let drop = |t: f64, f: f64, turns: f64, fast: f64| s(f * t + turns * (1.0 - (-t * fast).exp()));
    let cases: Vec<(&str, f64, Box<dyn Fn(f64) -> f64>)> = vec![
        ("kick 50 Hz, quick drop, short", 0.4, Box::new(move |t| drop(t, 50.0, 3.0, 40.0) * (-t * 20.0).exp())),
        ("kick 50 Hz, quick drop, long (808)", 1.2, Box::new(move |t| drop(t, 50.0, 3.0, 40.0) * (-t * 4.0).exp())),
        ("kick, slow slide", 0.5, Box::new(move |t| drop(t, 45.0, 8.0, 12.0) * (-t * 10.0).exp())),
        ("kick with click", 0.4, Box::new({ let n = n.clone(); move |t| drop(t, 50.0, 3.0, 40.0) * (-t * 15.0).exp() + 0.5 * n(t) * (-t * 400.0).exp() })),
        ("tom 120 Hz, small drop", 0.6, Box::new(move |t| drop(t, 120.0, 1.0, 15.0) * (-t * 8.0).exp())),
        ("snare 190 Hz body + hiss", 0.4, Box::new({ let n = n.clone(); move |t| 0.5 * s(190.0 * t) * (-t * 20.0).exp() + 0.3 * n(t) * (-t * 14.0).exp() })),
        ("snare, body louder", 0.4, Box::new({ let n = n.clone(); move |t| 0.8 * s(190.0 * t) * (-t * 14.0).exp() + 0.12 * n(t) * (-t * 18.0).exp() })),
        ("metal hat, 6 squares", 0.3, Box::new(|t| [205.3, 304.4, 369.6, 522.7, 540.0, 800.0].iter().map(|f| (1..12).step_by(2).map(|k| s(k as f64 * f * 8.0 * t) / k as f64).sum::<f64>()).sum::<f64>() * 0.08 * (-t * 20.0).exp())),
        ("dull rumble", 1.0, Box::new(d)),
        ("cowbell 540+800", 0.4, Box::new(|t| (s(540.0 * t) + s(800.0 * t)) * 0.3 * (-t * 10.0).exp())),
        ("bell, FM 1:3.5", 1.5, Box::new(|t| 0.5 * s(440.0 * t + 0.6 * (-t * 3.0).exp() * s(1540.0 * t)) * (-t * 3.0).exp())),
        ("FM 1:1 bass C2", 0.8, Box::new(|t| 0.5 * s(hz(36.0) * t + 0.5 * s(hz(36.0) * t)) * (-t * 3.0).exp())),
        ("square C3", 0.5, Box::new(|t| (1..60).step_by(2).map(|k| s(k as f64 * hz(48.0) * t) / k as f64).sum::<f64>() * 0.4)),
        ("two saws 14 cents apart C3", 1.0, Box::new(|t| saw(hz(47.93), t, 4000.0) + saw(hz(48.07), t, 4000.0))),
        ("seven saws, 25 cents wide C4", 1.0, Box::new(|t| (0..7).map(|i| saw(hz(60.0 + 0.0417 * (i as f64 - 3.0)), t + i as f64 * 0.137, 6000.0)).sum::<f64>() * 0.3)),
        ("saw C3 with sub sine an octave down", 0.6, Box::new(|t| saw(hz(48.0), t, 3000.0) + 0.3 * s(hz(36.0) * t))),
        ("vibrato 30 cents, 5 Hz, A4", 1.0, Box::new(|t| 0.5 * s(440.0 * t + 440.0 * 0.0175 / (TAU * 5.0) * (1.0 - (TAU * 5.0 * t).cos())))),
        ("vibrato 100 cents, A4", 1.0, Box::new(|t| 0.5 * s(440.0 * t + 440.0 * 0.06 / (TAU * 5.0) * (1.0 - (TAU * 5.0 * t).cos())))),
        ("glide C3 to C4 in 0.15 of 1 s", 1.0, Box::new(|t| { let g = 0.15; let r = 2f64.ln() / g; let f = hz(48.0); saw(1.0, if t < g { f * ((r * t).exp() - 1.0) / r } else { f / r + 2.0 * f * (t - g) }, 1e9) * 0.5 })),
        ("glide all the way", 1.0, Box::new(|t| { let r = 2f64.ln(); s(hz(48.0) * ((r * t).exp() - 1.0) / r) * 0.5 })),
        ("plucked E2 with dark filter", 1.5, Box::new(|t| saw(hz(40.0), t, 300.0 + 3000.0 * (-t * 12.0).exp()) * (-t * 3.0).exp())),
        ("saw A2 with hiss 20 dB down", 0.6, Box::new({ let n = n.clone(); move |t| saw(110.0, t, 5000.0) + 0.035 * n(t) })),
        ("saw A2 with hiss 10 dB down", 0.6, Box::new({ let n = n.clone(); move |t| saw(110.0, t, 5000.0) + 0.11 * n(t) })),
        ("C4 with E4 20 dB down", 0.6, Box::new(|t| 0.5 * s(hz(60.0) * t) + 0.05 * s(hz(64.0) * t))),
        ("octave C3+C4 saws", 0.6, Box::new(|t| saw(hz(48.0), t, 4000.0) + saw(hz(60.0), t, 4000.0))),
        ("C4 sine 20 ms", 0.02, Box::new(|t| 0.5 * s(hz(60.0) * t))),
        ("C4 sine 40 ms", 0.04, Box::new(|t| 0.5 * s(hz(60.0) * t))),
        ("C2 saw 60 ms", 0.06, Box::new(|t| saw(hz(36.0), t, 4000.0))),
        ("C1 saw 90 ms", 0.09, Box::new(|t| saw(hz(24.0), t, 4000.0))),
        ("C1 saw 150 ms", 0.15, Box::new(|t| saw(hz(24.0), t, 4000.0))),
        ("sine 10 kHz", 0.4, Box::new(|t| 0.5 * s(10_000.0 * t))),
        ("sine 15 kHz", 0.4, Box::new(|t| 0.5 * s(15_000.0 * t))),
        ("sine 20 Hz", 0.8, Box::new(|t| 0.5 * s(20.0 * t))),
        ("saw A2 through a band at its 10th", 0.6, Box::new(|t| (1..40).map(|k| { let k = k as f64; s(k * 110.0 * t) * (-((k - 10.0) / 2.0).powi(2)).exp() }).sum::<f64>() * 0.2)),
    ];
    for (name, long, voice) in cases {
        let sound: Vec<[f32; 2]> = (0..(long * 48_000.0) as usize).map(|i| { let t = i as f64 / 48_000.0; let e = (t / 0.002).min((long - t) / 0.01).min(1.0); [(e * voice(t)) as f32; 2] }).collect();
        let mut m = NoteMeter::new(48_000).unwrap(); let from = std::time::Instant::now(); m.add(&sound); let got = m.finish(); let took = from.elapsed();
        let p = got.pitch.map_or("none".into(), |p| format!("{} {:+.1}", p.note, p.cents));
        let b = got.brightness.map_or("none".into(), |b| format!("{:.0} -> {:.0} at {:.2} -> {:.0}", b.start, b.top, b.top_at, b.settled));
        println!("{name:38} {p:10} | {b} | {took:.1?}");
    }
}

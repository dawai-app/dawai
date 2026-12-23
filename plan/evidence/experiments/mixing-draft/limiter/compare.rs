use kit::*; use ebur128::*; extern crate nodes; use std::sync::Arc;
fn tp(x: &[f32]) -> (f64, f64, f64) { let mut e = EbuR128::new(1, 48000, Mode::I | Mode::TRUE_PEAK | Mode::SAMPLE_PEAK).unwrap(); e.add_frames_f32(x).unwrap(); let d = |v: f64| 20.0 * v.log10(); (d(e.sample_peak(0).unwrap()), d(e.true_peak(0).unwrap()), e.loudness_global().unwrap()) }
fn noise(i: usize) -> f32 { let mut x = (i as u32).wrapping_mul(0x9E3779B9); x ^= x >> 16; x = x.wrapping_mul(0x85EBCA6B); x ^= x >> 13; x = x.wrapping_mul(0xC2B2AE35); x ^= x >> 16; x as f32 / u32::MAX as f32 * 2.0 - 1.0 }
#[test] fn compare() {
     let n = 48000 * 8; let beat = 60.0 / 122.0 * 48000.0; let mut lp = 0f32;
    let mus: Vec<f32> = (0..n).map(|i| { let b = i as f32 / beat; let s = b.fract() * beat / 48000.0; let k = (TAU * (50.0 * s + 6.0 * (1.0 - (-s * 30.0).exp()))).sin() * (-s * 7.0).exp() * 0.9; let ph = (i as f64 * 43.65 / 48000.0).fract() as f32; lp += (ph * 2.0 - 1.0 - lp) * 0.06; let h = noise(i) * (-((b * 4.0).fract() / 4.0 * beat / 48000.0) * 60.0).exp() * 0.25; k + lp * 0.7 + h }).collect();
    let hats: Vec<f32> = (0..n).map(|i| { let b = i as f32 / beat; noise(i) * (-((b * 4.0).fract() / 4.0 * beat / 48000.0) * 40.0).exp() * 0.8 }).collect();
    let drops: Vec<f32> = (0..n).map(|i| { let t = i as f64 / 48000.0; ((t * 11000.0 * 6.283185307).sin() * if (t * 7.0).fract() < 0.3 { 0.9 } else { 0.05 }) as f32 }).collect();
    let bass: Vec<f32> = (0..n).map(|i| (i as f64 / 48000.0 * 50.0 * 6.283185307).sin() as f32 * 0.9).collect();
    for (name, s) in [("music", mus), ("hats", hats), ("11 kHz bursts", drops), ("50 Hz", bass)] { let s = Arc::new(s); for id in ["limiter", "limiter2"] { for push in [0.0, 6.0, 12.0] { let q = s.clone(); let t0 = std::time::Instant::now();
        let h = Try::node(id).set("push", push).wave(move |t| q[((t * 48000.0).round() as usize).min(q.len() - 1)]).play(15.9); let el = t0.elapsed(); let (a, b, l) = tp(&h.sound);
        let thd = if name == "50 Hz" { let x = &h.sound[96000..96000 + 48000]; let m = |f: f64| { let (mut c, mut s) = (0f64, 0f64); for (i, v) in x.iter().enumerate() { let p = i as f64 / 48000.0 * f * 6.283185307179586; c += *v as f64 * p.cos(); s += *v as f64 * p.sin(); } (c * c + s * s).sqrt() }; let f = m(50.0); let r: f64 = (2..20).map(|k| m(50.0 * k as f64).powi(2)).sum::<f64>().sqrt(); format!(" harmonics {:.1} dB", 20.0 * (r / f).log10()) } else { String::new() };
        println!("{name:14} {id:9} push {push:4}: sample {a:6.2} true {b:6.2} loud {l:6.2}{thd} ({:.0} ms)", el.as_secs_f64() * 1000.0); } } }
}
#[test] fn click_late() { let click = |t: f64| if (t * 48000.0).round() == 1000.0 { 0.5 } else { 0.0 }; let h = Try::node("limiter2").set("push", 0.0).wave(click).play(0.5).sound; assert_eq!(h.iter().position(|x| *x > 0.1), Some(1144)); }

use rustfft::{FftPlanner, num_complex::Complex}; use std::f64::consts::TAU;
type S = Vec<[f32; 2]>;
const B: [(f64, f64); 6] = [(20., 60.), (60., 250.), (250., 500.), (500., 2000.), (2000., 6000.), (6000., 1e9)];
fn fft(v: &mut [Complex<f64>]) { FftPlanner::new().plan_fft_forward(v.len()).process(v) }
/// Sorts energy into bands. `split`: an item stands for half a step either side of it, shared where an edge cuts it.
fn bands(e: &[f64], apart: f64, split: bool) -> [f64; 6] { let whole: f64 = e.iter().sum(); let mut b = [0.0; 6];
  for (i, &x) in e.iter().enumerate() { let h = i as f64 * apart; for (k, &(lo, hi)) in B.iter().enumerate() { let part = if split { ((h + apart / 2.).min(hi) - (h - apart / 2.).max(lo)).max(0.) / apart } else if h >= lo && h < hi { 1. } else { 0. }; b[k] += x * part; } }
  b.map(|x| 10. * (x / whole).log10()) }
fn windows(s: &S, rate: f64, n: usize, split: bool) -> [f64; 6] { let step = n / 4; let mut e = vec![0.0; n / 2 + 1]; let mut p = vec![[0f32; 2]; n - step]; p.extend(s); p.extend(vec![[0f32; 2]; n]);
  let plan = FftPlanner::new().plan_fft_forward(n); let mut at = 0; while at + n <= p.len() { for c in 0..2 { let mut v: Vec<_> = (0..n).map(|i| Complex::new(p[at + i][c] as f64 * (0.5 - 0.5 * (TAU * i as f64 / n as f64).cos()), 0.)).collect(); plan.process(&mut v); for i in 0..=n / 2 { e[i] += v[i].norm_sqr() * if i == 0 || i == n / 2 { 1. } else { 2. }; } } at += step; } bands(&e, rate / n as f64, split) }
fn truth(s: &S, rate: f64) -> [f64; 6] { let n = (s.len() * 2).next_power_of_two(); let mut e = vec![0.0; n / 2 + 1]; for c in 0..2 { let mut v = vec![Complex::default(); n]; for (a, b) in v.iter_mut().zip(s) { a.re = b[c] as f64; } fft(&mut v); for i in 0..=n / 2 { e[i] += v[i].norm_sqr() * if i == 0 || i == n / 2 { 1. } else { 2. }; } } bands(&e, rate / n as f64, true) }
struct R(u32); impl R { fn f(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as f64 / u32::MAX as f64 * 2. - 1. } }
fn main() { let args: Vec<String> = std::env::args().collect(); let rate: f64 = args[1].parse().unwrap(); let n = (rate * 8.) as usize; let base = (rate as usize / 6).next_power_of_two();
  let t = |i: usize| i as f64 / rate; let beat = |i: usize, every: f64| (t(i) / every).fract() * every;
  let kick = |hz: f64, long: f64| -> S { (0..n).map(|i| { let s = beat(i, 0.5); let x = (TAU * (hz * s + 5. * (1. - (-s * 35.).exp()))).sin() * (-s * long).exp() * 0.8; [x as f32; 2] }).collect() };
  let bass = |hz: f64| -> S { let mut lp = 0.; (0..n).map(|i| { let s = beat(i, 0.25); let saw = (t(i) * hz).fract() * 2. - 1.; lp += (saw - lp) * 0.05 * 48000. / rate; [(lp * (-s * 6.).exp() * (s * 400.).min(1.)) as f32; 2] }).collect() };
  let mut r = R(9); let noise: S = (0..n).map(|_| [(r.f() * 0.3) as f32, (r.f() * 0.3) as f32]).collect(); let mut r = R(5); let hits: S = (0..n).map(|i| { let e = (-beat(i, 0.25) * 30.).exp(); [(r.f() * e) as f32, (r.f() * e) as f32] }).collect();
  let mut r = R(3); let mut lp = [0f64; 2]; let low: S = (0..n).map(|i| { let e = (-beat(i, 0.5) * 12.).exp(); std::array::from_fn(|c| { lp[c] += (r.f() - lp[c]) * 0.01; (lp[c] * e * 6.) as f32 }) }).collect();
  let mut l: Vec<(String, S)> = vec![("noise".into(), noise), ("noise hits".into(), hits), ("low noise hits".into(), low)];
  for h in [45., 50., 55., 60.] { l.push((format!("kick to {h} Hz"), kick(h, 7.))); } l.push(("short kick 50".into(), kick(50., 20.))); for h in [43.65, 55., 58.27, 61.74, 65.41, 82.41] { l.push((format!("bass {h} Hz"), bass(h))); }
  println!("{rate} Hz, window {base}. true 20-60 and 60-250, then error of each in dB"); println!("{:15} {:>13} | {:>13} | {:>13} | {:>13} | {:>13}", "", "true", "now", "edge shared", "2x window", "both");
  for (name, s) in &l { let tr = truth(s, rate); let m: Vec<[f64; 6]> = vec![{ let mut m = measure::Meter::new(rate as u32).unwrap(); m.add(s); m.finish().balance.map(|b| b.unwrap_or(-200.)) }, windows(s, rate, base, true), windows(s, rate, base * 2, false), windows(s, rate, base * 2, true)];
    print!("{name:15} {:6.1} {:6.1}", tr[0], tr[1]); for x in &m { print!(" | {:6.2} {:6.2}", x[0] - tr[0], x[1] - tr[1]); } let o = |x: &[f64; 6]| (2..6).filter(|&k| tr[k] > -40.).map(|k| (x[k] - tr[k]).abs()).fold(0., f64::max); println!("   others: {:.2} {:.2}", o(&m[0]), o(&m[1])); } }

use ebur128::{EbuR128, Mode};
use std::f32::consts::TAU;
const SR: usize = 48000;
type St = Vec<[f32; 2]>;
fn db(x: f32) -> f32 { 20.0 * x.max(1e-12).log10() }
fn amp(d: f32) -> f32 { 10f32.powf(d / 20.0) }
struct Loud { i: f64, s: f64, m: f64, tp: f64, lra: f64 }
fn loud(x: &St) -> Loud {
    let mut e = EbuR128::new(2, SR as u32, Mode::I | Mode::S | Mode::LRA | Mode::TRUE_PEAK).unwrap();
    let (mut s, mut m) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for c in x.chunks(1600) { let f: Vec<f32> = c.iter().flatten().copied().collect(); e.add_frames_f32(&f).unwrap();
        s = s.max(e.loudness_shortterm().unwrap_or(f64::NEG_INFINITY)); m = m.max(e.loudness_momentary().unwrap()); }
    let tp = e.true_peak(0).unwrap().max(e.true_peak(1).unwrap());
    Loud { i: e.loudness_global().unwrap(), s, m, tp: 20.0 * tp.log10(), lra: e.loudness_range().unwrap() }
}
fn sine(f: f32, parts: &[(f32, f32)], right: bool) -> St {
    let mut o = vec![]; let mut n = 0u64;
    for (d, secs) in parts { for _ in 0..(secs * SR as f32) as usize { let v = amp(*d) * ((n as f64 * f as f64 / SR as f64).fract() as f32 * TAU).sin(); n += 1; o.push([v, if right { v } else { 0.0 }]); } } o
}
struct Rng(u32);
impl Rng { fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0 } fn n(&mut self, k: usize) -> usize { ((self.f() * 0.5 + 0.5) * k as f32) as usize % k } }
/// Kick, bass, hats, chord: 32 s at 122 bpm.
fn music() -> Vec<St> {
    let n = 32 * SR; let beat = 60.0 / 122.0 * SR as f32; let mut r = Rng(7);
    let mut t = vec![vec![[0f32; 2]; n]; 4]; let mut lp = 0.0;
    for i in 0..n { let b = i as f32 / beat; let s = (b.fract()) * beat / SR as f32; let bar = (b / 4.0) as usize;
        let k = (TAU * (50.0 * s + 6.0 * (1.0 - (-s * 30.0).exp()))).sin() * (-s * 7.0).exp() * 0.9;
        let s8 = (b * 2.0).fract() / 2.0 * beat / SR as f32; let f = [43.65, 51.9, 38.9, 58.27][bar % 4];
        let ph = i as f64 * f as f64 / SR as f64; let saw = (ph.fract() as f32) * 2.0 - 1.0; lp += (saw - lp) * 0.06; let ba = lp * (-s8 * 3.0).exp() * 0.8;
        let h = r.f() * (-((b * 4.0).fract() / 4.0 * beat / SR as f32) * 60.0).exp() * 0.25;
        let c: f32 = [4.0, 4.76, 6.0].iter().map(|m| ((i as f64 * (f * m) as f64 / SR as f64).fract() as f32 * TAU).sin()).sum::<f32>() * 0.12 * if bar < 4 { 0.3 } else { 1.0 };
        t[0][i] = [k, k]; t[1][i] = [ba, ba]; t[2][i] = [h, h * 0.7]; t[3][i] = [c * 0.8, c]; }
    t
}
fn mix(t: &[St]) -> St { (0..t[0].len()).map(|i| { let mut o = [0.0; 2]; for x in t { o[0] += x[i][0]; o[1] += x[i][1]; } o }).collect() }
/// Look-ahead limiter. `isp`: also looks at 4x interpolated peaks.
fn limit(x: &St, push: f32, ceil: f32, look: usize, rel_ms: f32, isp: bool) -> (St, f32) {
    let (g, c) = (amp(push), amp(ceil)); let n = x.len();
    let taps = 12; let fir: Vec<Vec<f32>> = (1..4).map(|p| { let v: Vec<f32> = (0..taps).map(|k| { let t = k as f32 - (taps / 2 - 1) as f32 - p as f32 / 4.0; let w = 0.5 + 0.5 * (std::f32::consts::PI * t / (taps as f32 / 2.0)).cos(); if t == 0.0 { 1.0 } else { (std::f32::consts::PI * t).sin() / (std::f32::consts::PI * t) * w } }).collect(); let s: f32 = v.iter().sum(); v.iter().map(|x| x / s).collect() }).collect();
    let need: Vec<f32> = (0..n).map(|i| { let mut p = x[i][0].abs().max(x[i][1].abs());
        if isp && i >= 5 && i + 7 < n { for f in &fir { for ch in 0..2 { let v: f32 = f.iter().enumerate().map(|(k, w)| w * x[i + k - 5][ch]).sum(); p = p.max(v.abs()); } } }
        (c / (p * g)).min(1.0) }).collect();
    // hold the minimum over the look-ahead, release, then average: the average can't exceed what each sample needs
    let rel = 1.0 - (-1.0 / (rel_ms * 0.001 * SR as f32)).exp();
    let mut q: std::collections::VecDeque<(usize, f32)> = Default::default(); let mut cur = 1f32; let mut sum = look as f64; let mut hist = vec![1f32; look]; let mut most = 0f32;
    let mut out = vec![[0f32; 2]; n];
    for i in 0..n + look - 1 { let v = if i < n { need[i] } else { 1.0 };
        while q.back().is_some_and(|b| b.1 >= v) { q.pop_back(); } q.push_back((i, v)); while q[0].0 + look <= i { q.pop_front(); }
        let m = q[0].1; cur = if m < cur { m } else { (cur + (1.0 - cur) * rel).min(m) };
        sum += cur as f64 - hist[i % look] as f64; hist[i % look] = cur; let a = (sum / look as f64) as f32;
        if i + 1 >= look { let j = i + 1 - look; most = most.max(-db(a)); out[j] = [x[j][0] * g * a, x[j][1] * g * a]; } }
    (out, most)
}
fn main() {
    println!("== loudness, EBU Tech 3341 sine cases (want within 0.1)");
    for (n, p, w) in [("1", vec![(-23.0, 20.0)], -23.0), ("2", vec![(-33.0, 20.0)], -33.0), ("3", vec![(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)], -23.0), ("4", vec![(-72.0, 10.0), (-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0), (-72.0, 10.0)], -23.0), ("5", vec![(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)], -23.0)] {
        let l = loud(&sine(1000.0, &p, true)); println!("case {n}: want {w:.1} got {:.3} S {:.2} M {:.2}", l.i, l.s, l.m); }
    println!("997 Hz, full scale, left only: want -3.01 got {:.3}", loud(&sine(997.0, &[(0.0, 10.0)], false)).i);
    let l = loud(&sine(12000.0, &[(-6.0, 5.0)], true)); println!("12 kHz -6 dBFS, true peak {:.2}", l.tp);
    let tp = |ph: f32| { let x: St = (0..SR).map(|i| { let v = 0.5 * (TAU * (i as f32 / 4.0) + ph).sin(); [v, v] }).collect(); loud(&x).tp }; println!("fs/4 at 45 deg, -6.02 true: got {:.2}", tp(TAU / 8.0));
    let t = music(); let m = mix(&t); let t0 = std::time::Instant::now(); let a = loud(&m); println!("== music: {:.2} LUFS, true peak {:.2}, LRA {:.1}; 32 s measured in {:?}", a.i, a.tp, a.lra, t0.elapsed());
    println!("== limiter, ceiling -1 dB");
    for look in [32, 64, 96, 240] { for isp in [false, true] { for push in [6.0, 12.0] { let (o, most) = limit(&m, push, -1.0, look, 80.0, isp); let sp = o.iter().flatten().fold(0f32, |a, x| a.max(x.abs())); let l = loud(&o); println!("look {look:3} isp {isp:5} push {push:4}: sample peak {:.3} true peak {:.3} loud {:.2} most taken {:.1}", db(sp), l.tp, l.i, most); } } }
    println!("== aim for a target by secant (push 0..12, look 64)");
    for target in [-14.0, -11.0, -9.0, -7.0] { let f = |p: f32| loud(&limit(&m, p, -1.0, 64, 80.0, true).0).i as f32; let mut n = 1; let (mut p0, mut l0) = (0.0f32, f(0.0)); let mut p = (target - l0).clamp(0.0, 12.0); let mut l = l0;
        if p > 0.0 { loop { l = f(p); n += 1; if (l - target).abs() < 0.1 || n >= 8 { break; } let sl = ((l - l0) / (p - p0)).clamp(0.15, 1.0); let q = (p + (target - l) / sl).clamp(0.0, 12.0); if q == p { break; } p0 = p; l0 = l; p = q; } }
        println!("target {target}: push {p:.2} gives {l:.2} in {n} renders"); }
    println!("== stems add up");
    let mut back = vec![[0f32; 2]; m.len()]; for k in [2, 0, 3, 1] { for i in 0..m.len() { for c in 0..2 { back[i][c] += t[k][i][c]; } } } let e = (0..m.len()).flat_map(|i| [(m[i][0] - back[i][0]).abs(), (m[i][1] - back[i][1]).abs()]).fold(0f32, f32::max); println!("worst difference, summed in another order: {:.0} dB", db(e));
    let lim: Vec<St> = t.iter().map(|x| limit(x, 12.0, -1.0, 64, 80.0, true).0).collect(); let whole = limit(&m, 12.0, -1.0, 64, 80.0, true).0; let ls = mix(&lim); let e = (0..m.len()).map(|i| (whole[i][0] - ls[i][0]).abs()).fold(0f32, f32::max); println!("each stem limited on its own, summed, against the limited mix: worst {:.1} dB", db(e));
    println!("== adding a 64 sample delay to a playing track: energy around the change, worst 5 ms, against the untouched sound");
    for (name, src) in [("375 Hz", sine(375.0, &[(-12.0, 3.0)], true)), ("1 kHz", sine(1000.0, &[(-12.0, 3.0)], true)), ("bass", t[1][..3 * SR].to_vec()), ("chord", t[3][8 * SR..11 * SR].to_vec())] {
        for (kind, len) in [("crossfade", 480usize), ("crossfade", 2400), ("glide", 9600), ("glide", 48000)] { let at = SR; let rd = |p: f32| { let i = p.floor() as usize; let f = p - i as f32; let (a, b, c, d) = (src[i - 1][0], src[i][0], src[i + 1][0], src[i + 2][0]); b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a))) };
            let y: Vec<f32> = (100..src.len() - 10).map(|i| { let k = ((i as f32 - at as f32) / len as f32).clamp(0.0, 1.0); if kind == "glide" { rd(i as f32 - 64.0 * k) } else { src[i][0] * (1.0 - k) + src[i - 64][0] * k } }).collect();
            let mut worst = 0f32; let w = 240; let mut i = at - 100; while i < at - 100 + len { let e: f32 = y[i..i + w].iter().map(|x| x * x).sum::<f32>(); let k = ((i + 100 + w / 2 - at) as f32 / len as f32).clamp(0.0, 1.0); let off = if kind == "glide" { (64.0 * k) as usize } else if k > 0.5 { 64 } else { 0 }; let r: f32 = src[i + 100 - off..i + 100 - off + w].iter().map(|x| x[0] * x[0]).sum::<f32>(); let d = 10.0 * ((e + 1e-9) / (r + 1e-9)).log10(); if d.abs() > worst.abs() { worst = d; } i += w / 2; }
            let cents = if kind == "glide" { 1200.0 * (1.0 - 64.0 / len as f32).log2() } else { 0.0 }; println!("{name:7} {kind:9} {:4} ms: level off by {worst:.2} dB, pitch {cents:.1} cents", len / 48); } }
    println!("== solo rule on 20000 random mixers"); let mut r = Rng(99); let (mut miss, mut own, mut pass, mut tot) = (0, 0, 0, 0);
    for _ in 0..20000 { let n = 3 + r.n(5); let ms = n; let mut e: Vec<(usize, usize)> = vec![]; for u in 0..n { let mut any = false; for v in u + 1..n { if r.n(4) == 0 { e.push((u, v)); any = true; } } if !any || r.n(2) == 0 { e.push((u, ms)); } }
        let mut s = vec![false; n + 1]; for _ in 0..1 + r.n(2) { s[r.n(n)] = true; } let (mut d, mut a) = (s.clone(), s.clone()); for u in 0..=n { for &(x, y) in &e { if x == u && d[x] { d[y] = true; } } } for v in (0..=n).rev() { for &(x, y) in &e { if y == v && a[y] { a[x] = true; } } }
        let open = |x: usize, y: usize| d[x] || a[y]; tot += 1; let (mut mi, mut ow, mut pa) = (false, false, false);
        for src in 0..n { let mut st = vec![(src, s[src], true, 0)]; while let Some((u, thru, op, len)) = st.pop() { if u == ms { if thru && !op { mi = true; } if !thru && op { if len == 1 || d[src] { ow = true } else { pa = true } } continue; } for &(x, y) in &e { if x == u { st.push((y, thru || s[y], op && open(x, y), len + 1)); } } } }
        miss += mi as u32; own += ow as u32; pass += pa as u32; }
    println!("{tot} mixers: soloed sound lost in {miss}; heard besides: a fed track's own notes in {own}, other sound passing through in {pass}");
}

//! One number for each voice, and sound made of them.
use std::array::from_fn;
use std::ops::*;
pub const BLOCK: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wide<const V: usize>(pub [f32; V]);
/// Yes or no for each voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Which<const V: usize>(pub [bool; V]);
impl<const V: usize> Which<V> {
    pub const NONE: Self = Which([false; V]);
    pub fn pick(self, yes: Wide<V>, no: Wide<V>) -> Wide<V> { Wide(from_fn(|v| if self.0[v] { yes.0[v] } else { no.0[v] })) }
    pub fn or(self, b: Self) -> Self { Which(from_fn(|v| self.0[v] || b.0[v])) }
    pub fn and(self, b: Self) -> Self { Which(from_fn(|v| self.0[v] && b.0[v])) }
    pub const ALL: Self = Which([true; V]);
    pub fn any(self) -> bool { self.0.contains(&true) }
}
impl<const V: usize> Wide<V> {
    pub const ZERO: Self = Wide([0.0; V]);
    /// 0 for these voices, and as it was for the rest.
    pub fn clear(&mut self, which: Which<V>) { *self = which.pick(Self::ZERO, *self); }
    pub const ONE: Self = Wide([1.0; V]);
    pub fn all(x: f32) -> Self { Wide([x; V]) }
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self { Wide(self.0.map(f)) }
    pub fn fract(self) -> Self { self.map(|x| x - x.floor()) }
    pub fn sin(self) -> Self { self.map(f32::sin) }
    pub fn abs(self) -> Self { self.map(f32::abs) }
    pub fn max(self, b: f32) -> Self { self.map(|x| x.max(b)) }
    pub fn min(self, b: f32) -> Self { self.map(|x| x.min(b)) }
    pub fn to_db(self) -> Self { self.map(|x| 20.0 * x.max(1e-6).log10()) }
    pub fn from_db(self) -> Self { (self * 0.166_096_4).pow2() }
    /// 2 to this power. Close enough for pitch (within 0.01 cents), and quick for eight voices at once.
    pub fn pow2(self) -> Self {
        self.map(|x| { let x = x.clamp(-120.0, 120.0); let w = x.floor(); let f = (x - w) * std::f32::consts::LN_2;
            let p = 1.0 + f * (1.0 + f * (0.5 + f * (0.166_666_67 + f * (0.041_666_67 + f * (0.008_333_33 + f * 0.001_388_89)))));
            p * f32::from_bits(((w as i32 + 127) as u32) << 23) })
    }
    /// A pitch in semitones (69 is the A at 440 Hz) as a frequency.
    pub fn to_hz(self) -> Self { ((self - 69.0) / 12.0).pow2() * 440.0 }
    pub fn below(self, b: f32) -> Which<V> { Which(self.0.map(|x| x < b)) }
    pub fn under(self, b: Self) -> Which<V> { Which(from_fn(|v| self.0[v] < b.0[v])) }
    pub fn above(self, b: Self) -> Which<V> { Which(from_fn(|v| self.0[v] > b.0[v])) }
}
macro_rules! ops { ($($t:ident $f:ident $o:tt),*) => { $(
    impl<const V: usize> $t for Wide<V> { type Output = Self; fn $f(self, b: Self) -> Self { Wide(from_fn(|v| self.0[v] $o b.0[v])) } }
    impl<const V: usize> $t<f32> for Wide<V> { type Output = Self; fn $f(self, b: f32) -> Self { self.map(|x| x $o b) } }
    impl<const V: usize> $t<Wide<V>> for f32 { type Output = Wide<V>; fn $f(self, b: Wide<V>) -> Wide<V> { b.map(|x| self $o x) } }
)* } }
ops!(Add add +, Sub sub -, Mul mul *, Div div /);
impl<const V: usize> Neg for Wide<V> { type Output = Self; fn neg(self) -> Self { self.map(|x| -x) } }

#[derive(Clone, Copy, Debug)]
pub struct Stereo<const V: usize> { pub left: Wide<V>, pub right: Wide<V> }
pub type Sound<const V: usize> = [Stereo<V>; BLOCK];
impl<const V: usize> Stereo<V> {
    pub const SILENCE: Self = Stereo { left: Wide::ZERO, right: Wide::ZERO };
    pub fn both(x: Wide<V>) -> Self { Stereo { left: x, right: x } }
    pub fn loudest(self) -> Wide<V> { Wide(from_fn(|v| self.left.0[v].abs().max(self.right.0[v].abs()))) }
    pub fn each(self, mut f: impl FnMut(usize, Wide<V>) -> Wide<V>) -> Self { Stereo { left: f(0, self.left), right: f(1, self.right) } }
}
impl<const V: usize> Mul<Wide<V>> for Stereo<V> { type Output = Self; fn mul(self, g: Wide<V>) -> Self { Stereo { left: self.left * g, right: self.right * g } } }
impl<const V: usize> Add for Stereo<V> { type Output = Self; fn add(self, b: Self) -> Self { Stereo { left: self.left + b.left, right: self.right + b.right } } }

#[derive(Clone, Copy, Debug)]
pub struct SampleRate(pub f32);
impl SampleRate {
    /// The share of the way to go each sample to arrive in about this many ms.
    pub fn glide<const V: usize>(self, ms: Wide<V>) -> Wide<V> { ms.map(|m| 1.0 - (-1000.0 / (m * self.0)).exp()) }
    pub fn samples(self, ms: f32) -> usize { (ms * self.0 / 1000.0).round() as usize }
}

/// The last while of a sound. All its memory is reserved when it's made.
pub struct Line<const V: usize> { kept: Box<[Stereo<V>]>, at: usize, /** How much each voice has put in since it was cleared. */ since: [usize; V] }
impl<const V: usize> Line<V> {
    pub fn new(samples: usize) -> Self { Line { kept: vec![Stereo::SILENCE; samples + 4].into(), at: 0, since: [0; V] } }
    pub fn push(&mut self, x: Stereo<V>) { self.at = (self.at + 1) % self.kept.len(); self.kept[self.at] = x; for n in &mut self.since { *n = n.saturating_add(1); } }
    /// What was pushed this many samples ago. 0 is the newest.
    pub fn ago(&self, samples: usize) -> Stereo<V> { let n = self.kept.len(); let x = self.kept[(self.at + n - samples.min(n - 1)) % n]; x * Which(self.since.map(|s| samples < s)).pick(Wide::ONE, Wide::ZERO) }
    /// The same, with its own distance for each voice, and smooth between samples. 1 or more.
    pub fn between(&self, samples: Wide<V>) -> Stereo<V> {
        let mut out = Stereo::SILENCE; let n = self.kept.len();
        for v in 0..V { let w = samples.0[v].floor(); let f = samples.0[v] - w; let w = w as usize;
            let s = |k: usize| { let k = (w + k).saturating_sub(1); if k < self.since[v].min(n) { let x = &self.kept[(self.at + n - k) % n]; [x.left.0[v], x.right.0[v]] } else { [0.0; 2] } };
            let [l, r] = smooth(s(0), s(1), s(2), s(3), f); out.left.0[v] = l; out.right.0[v] = r; }
        out
    }
    /// Takes no time, however long the line is.
    pub fn clear(&mut self, which: Which<V>) { for v in 0..V { if which.0[v] { self.since[v] = 0; } } }
}
fn smooth(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2], f: f32) -> [f32; 2] { from_fn(|e| b[e] + 0.5 * f * (c[e] - a[e] + f * (2.0 * a[e] - 5.0 * b[e] + 4.0 * c[e] - d[e] + f * (3.0 * (b[e] - c[e]) + d[e] - a[e])))) }

/// A recording. Reading between samples is smooth.
#[derive(Debug)]
pub struct Audio { pub rate: f32, pub root: f32, pub sound: Box<[[f32; 2]]> }
impl Audio {
    pub fn read(&self, at: f64) -> [f32; 2] {
        let w = at.floor(); let f = (at - w) as f32; let i = w as isize;
        let s = |k: isize| self.sound.get((i + k) as usize).copied().unwrap_or([0.0; 2]);
        smooth(s(-1), s(0), s(1), s(2), f)
    }
}

#[test]
fn a_line_has_its_own_distance_for_each_voice() {
    let wave = |i: f32| (i * 0.05).sin();
    let mut line = Line::<2>::new(300);
    for i in 0..1000 { line.push(Stereo::both(Wide::all(wave(i as f32)))); }
    let x = line.between(Wide([100.5, 7.25])).left;
    assert!((x.0[0] - wave(999.0 - 100.5)).abs() < 1e-3 && (x.0[1] - wave(999.0 - 7.25)).abs() < 1e-3);
    line.clear(Which([true, false]));
    let x = line.between(Wide([100.5, 7.25])).left;
    assert!(x.0[0] == 0.0 && x.0[1] != 0.0);
}

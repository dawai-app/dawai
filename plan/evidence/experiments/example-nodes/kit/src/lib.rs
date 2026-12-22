//! A small stand-in for the kit: everything a node file may use, and nothing else.
use std::ops::*;
pub use linkme;
pub use std::f32::consts::TAU;
pub const BLOCK: usize = 32;

/// One number for each voice being worked out together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wide<const V: usize>(pub [f32; V]);
#[derive(Clone, Copy, Debug)]
pub struct Which<const V: usize>(pub [bool; V]);
impl<const V: usize> Which<V> { pub fn pick(self, yes: Wide<V>, no: Wide<V>) -> Wide<V> { Wide(std::array::from_fn(|i| if self.0[i] { yes.0[i] } else { no.0[i] })) } }
impl<const V: usize> Wide<V> {
    pub const ZERO: Self = Wide([0.0; V]);
    pub const ONE: Self = Wide([1.0; V]);
    pub fn map(self, f: impl Fn(f32) -> f32) -> Self { Wide(self.0.map(f)) }
    pub fn fract(self) -> Self { self.map(|x| x - x.floor()) }
    pub fn sin(self) -> Self { self.map(f32::sin) }
    pub fn abs(self) -> Self { self.map(f32::abs) }
    pub fn max(self, b: f32) -> Self { self.map(|x| x.max(b)) }
    pub fn to_db(self) -> Self { self.map(|x| 20.0 * x.max(1e-6).log10()) }
    pub fn from_db(self) -> Self { self.map(|x| 10f32.powf(x / 20.0)) }
    pub fn below(self, b: f32) -> Which<V> { Which(self.0.map(|x| x < b)) }
    pub fn above(self, b: Self) -> Which<V> { Which(std::array::from_fn(|i| self.0[i] > b.0[i])) }
}
macro_rules! ops { ($($t:ident $f:ident $o:tt),*) => { $(
    impl<const V: usize> $t for Wide<V> { type Output = Self; fn $f(self, b: Self) -> Self { Wide(std::array::from_fn(|i| self.0[i] $o b.0[i])) } }
    impl<const V: usize> $t<f32> for Wide<V> { type Output = Self; fn $f(self, b: f32) -> Self { self.map(|x| x $o b) } }
    impl<const V: usize> $t<Wide<V>> for f32 { type Output = Wide<V>; fn $f(self, b: Wide<V>) -> Wide<V> { b.map(|x| self $o x) } }
)* } }
ops!(Add add +, Sub sub -, Mul mul *, Div div /);
impl<const V: usize> Neg for Wide<V> { type Output = Self; fn neg(self) -> Self { self.map(|x| -x) } }

#[derive(Clone, Copy)]
pub struct Stereo<const V: usize> { pub left: Wide<V>, pub right: Wide<V> }
impl<const V: usize> Stereo<V> { pub fn loudest(self) -> Wide<V> { Wide(std::array::from_fn(|i| self.left.0[i].abs().max(self.right.0[i].abs()))) } }
impl<const V: usize> Mul<Wide<V>> for Stereo<V> { type Output = Self; fn mul(self, g: Wide<V>) -> Self { Stereo { left: self.left * g, right: self.right * g } } }
pub type Sound<const V: usize> = [Stereo<V>; BLOCK];

#[derive(Clone, Copy)]
pub struct SampleRate(pub f32);
impl SampleRate { /// The share of the way to go each sample to arrive in about this many ms.
    pub fn glide<const V: usize>(self, ms: Wide<V>) -> Wide<V> { ms.map(|m| 1.0 - (-1000.0 / (m * self.0)).exp()) } }

/// A setting during one block. It slides from where it was to where it's going.
#[derive(Clone, Copy)]
pub struct Value<const V: usize> { pub from: Wide<V>, pub to: Wide<V> }
impl<const V: usize> Value<V> {
    pub fn end(&self) -> Wide<V> { self.to }
    pub fn at(&self, i: usize) -> Wide<V> { self.from + (self.to - self.from) * ((i + 1) as f32 / BLOCK as f32) }
}

pub struct Io<'a, const V: usize> {
    pub sound: Sound<V>, pub trigger: Option<&'a Sound<V>>, pub control: Wide<V>,
    pub beats: f32, pub age: Wide<V>, pub started: Which<V>,
}
pub trait FromValues<const V: usize> { fn read(v: &[Value<V>]) -> Self; }
pub trait Node<const V: usize>: Send { type Settings: FromValues<V>; fn new(rate: SampleRate) -> Self where Self: Sized; fn run(&mut self, set: &Self::Settings, io: &mut Io<V>); }
pub trait Runner<const V: usize>: Send { fn go(&mut self, v: &[Value<V>], io: &mut Io<V>); }
impl<const V: usize, N: Node<V>> Runner<V> for N { fn go(&mut self, v: &[Value<V>], io: &mut Io<V>) { let s = N::Settings::read(v); self.run(&s, io) } }

pub trait Pick: Copy { const NAMES: &'static [&'static str]; fn from_index(i: usize) -> Self; fn index(self) -> usize; }
#[macro_export]
macro_rules! choices { ($t:ident: $($n:ident),*) => {
    #[derive(Clone, Copy, Debug, PartialEq)] pub enum $t { $($n),* }
    impl $crate::Pick for $t { const NAMES: &'static [&'static str] = &[$(stringify!($n)),*]; fn from_index(i: usize) -> Self { [$($t::$n),*][i] } fn index(self) -> usize { self as usize } }
} }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives { Sound, Control }
#[derive(Debug)]
pub struct Setting { pub id: &'static str, pub unit: &'static str, pub lo: f32, pub hi: f32, pub default: fn() -> f32, pub choices: &'static [&'static str], pub help: &'static str }
pub struct Def { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub takes: &'static [&'static str], pub gives: Gives, pub settings: &'static [Setting], pub one: fn(SampleRate) -> Box<dyn Runner<1>>, pub eight: fn(SampleRate) -> Box<dyn Runner<8>> }
#[linkme::distributed_slice] pub static NODES: [Def];

#[macro_export]
macro_rules! kind { ($v:ty, Choice($t:ident)) => { $t }; ($v:ty, $u:ident($($r:tt)*)) => { $v } }
#[macro_export]
macro_rules! setting {
    ($id:ident, Choice($t:ident), $d:expr, $h:literal) => { $crate::Setting { id: stringify!($id), unit: "choice", lo: 0.0, hi: (<$t as $crate::Pick>::NAMES.len() - 1) as f32, default: || $crate::Pick::index($d) as f32, choices: <$t as $crate::Pick>::NAMES, help: $h } };
    ($id:ident, $u:ident($r:expr), $d:expr, $h:literal) => { $crate::Setting { id: stringify!($id), unit: stringify!($u), lo: $r.start, hi: $r.end, default: || $d, choices: &[], help: $h } };
}
#[macro_export]
macro_rules! read { ($v:expr, Choice($t:ident)) => { <$t as $crate::Pick>::from_index($v.to.0[0] as usize) }; ($v:expr, $u:ident($($r:tt)*)) => { $v } }
#[macro_export]
macro_rules! node {
    (id: $id:literal, name: $name:literal, about: $about:literal, takes: [$($take:ident),*], gives: $gives:ident, settings: { $($s:ident: $u:ident($($r:tt)*) = $d:expr, $h:literal;)* }) => {
        pub struct Settings<const V: usize> { $(pub $s: $crate::kind!($crate::Value<V>, $u($($r)*))),* }
        impl<const V: usize> $crate::FromValues<V> for Settings<V> { fn read(v: &[$crate::Value<V>]) -> Self { let mut v = v.iter().copied(); Settings { $($s: { let x = v.next().unwrap(); $crate::read!(x, $u($($r)*)) }),* } } }
        #[$crate::linkme::distributed_slice($crate::NODES)] #[linkme(crate = $crate::linkme)]
        static DEF: $crate::Def = $crate::Def { id: $id, name: $name, about: $about, takes: &[$(stringify!($take)),*], gives: $crate::Gives::$gives,
            settings: &[$($crate::setting!($s, $u($($r)*), $d, $h)),*],
            one: |r| Box::new(<State<1> as $crate::Node<1>>::new(r)), eight: |r| Box::new(<State<8> as $crate::Node<8>>::new(r)) };
    };
}

/// Runs one node on its own, for a test.
#[derive(Clone)]
pub struct Try { def: &'static str, set: Vec<f32>, sound: f32, trigger: Option<f32>, from: f64, pulse: bool }
pub fn assert_near(a: f32, b: f32) { assert!((a - b).abs() < 0.01, "{a} is not near {b}") }
impl Try {
    pub fn def(&self) -> &'static Def { NODES.iter().find(|n| n.id == self.def).expect("no such node") }
    pub fn node(id: &'static str) -> Self { let d = NODES.iter().find(|n| n.id == id).expect("no such node"); Try { def: id, set: d.settings.iter().map(|s| (s.default)()).collect(), sound: 0.0, trigger: None, from: 0.0, pulse: false } }
    pub fn set(&self, id: &str, v: f32) -> Self { let mut t = self.clone(); let i = self.def().settings.iter().position(|s| s.id == id).expect("no such setting"); t.set[i] = v; t }
    pub fn sound(&self, v: f32) -> Self { Try { sound: v, ..self.clone() } }
    pub fn trigger(&self, v: f32) -> Self { Try { trigger: Some(v), ..self.clone() } }
    /// Sound that keeps getting loud and quiet, as music does.
    pub fn pulsing(&self) -> Self { Try { pulse: true, ..self.clone() } }
    pub fn jump_to(&self, beat: f64) -> Self { Try { from: beat, ..self.clone() } }
    /// Runs at 120 bpm and returns (beat at the end of the block, control, level) for each block.
    pub fn go(&self, blocks: usize) -> Vec<(f64, f32, f32)> {
        let step = BLOCK as f64 / 48000.0 * 2.0; let mut n = (self.def().eight)(SampleRate(48000.0)); let w = |v: f32| Wide([v; 8]); let st = |v: f32| [Stereo { left: w(v), right: w(v) }; BLOCK];
        let vals: Vec<_> = self.set.iter().map(|v| Value { from: w(*v), to: w(*v) }).collect(); let trig = self.trigger.map(st);
        (0..blocks).map(|b| { let beat = self.from + step * (b + 1) as f64;
            let mut io = Io { sound: st(if self.pulse && b / 40 % 2 == 1 { self.sound * 0.05 } else { self.sound }), trigger: trig.as_ref(), control: w(0.0), beats: step as f32, age: w(beat as f32), started: Which([b == 0; 8]) };
            n.go(&vals, &mut io); (beat, io.control.0[0], io.sound[BLOCK - 1].left.0[0]) }).collect()
    }
    pub fn control_at_beat(&self, beat: f64) -> f32 { let step = BLOCK as f64 / 48000.0 * 2.0; let n = (((beat - self.from) / step).round() as usize).max(1); self.go(n).last().unwrap().1 }
    pub fn level(&self) -> f32 { self.go(3000).last().unwrap().2 }
}

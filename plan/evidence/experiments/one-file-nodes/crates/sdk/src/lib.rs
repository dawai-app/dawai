//! Everything a node file may use. Nodes see nothing else.
pub const B: usize = 32;
pub use linkme;
#[derive(Clone, Copy, Debug)]
pub enum Unit { Hz, Ratio, Beats, Signed }
#[derive(Clone, Copy, Debug)]
pub struct ParamDef { pub id: &'static str, pub unit: Unit, pub lo: f32, pub hi: f32, pub default: f32, pub help: &'static str }
impl ParamDef {
    fn log(&self) -> bool { matches!(self.unit, Unit::Hz | Unit::Beats) }
    pub fn to_real(&self, n: f32) -> f32 { let n = n.clamp(0.0, 1.0); if self.log() { self.lo * (self.hi / self.lo).powf(n) } else { self.lo + (self.hi - self.lo) * n } }
    pub fn to_norm(&self, x: f32) -> f32 { let x = x.clamp(self.lo, self.hi); if self.log() { (x / self.lo).ln() / (self.hi / self.lo).ln() } else { (x - self.lo) / (self.hi - self.lo) } }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Audio, Signal }
pub struct Cx { pub sr: f32, pub bpm: f32, pub beat: f64 }
pub type Buf<const L: usize> = [[f32; L]; B];
/// `p` holds each parameter's start value and per-sample step, already in real units.
pub struct Io<'a, const L: usize> { pub cx: &'a Cx, pub audio: &'a mut Buf<L>, pub p: &'a [([f32; L], [f32; L])], pub signal: &'a mut [f32; L] }
pub trait Dsp<const L: usize>: Send { fn run(&mut self, io: Io<L>); }
pub struct NodeDef { pub id: &'static str, pub name: &'static str, pub help: &'static str, pub kind: Kind, pub params: &'static [ParamDef], pub make2: fn(f32) -> Box<dyn Dsp<2>>, pub make8: fn(f32) -> Box<dyn Dsp<8>> }
#[linkme::distributed_slice]
pub static NODES: [NodeDef];
pub fn node(id: &str) -> Option<&'static NodeDef> { NODES.iter().find(|n| n.id == id) }
#[macro_export]
macro_rules! node {
    ($ty:ident, $id:literal, $name:literal, $kind:ident, $help:literal, { $($p:ident : $unit:ident ($lo:literal .. $hi:literal) = $d:literal, $h:literal;)* }) => {
        #[allow(non_camel_case_types, dead_code)] enum P { $($p),* }
        #[$crate::linkme::distributed_slice($crate::NODES)] #[linkme(crate = $crate::linkme)]
        static DEF: $crate::NodeDef = $crate::NodeDef { id: $id, name: $name, help: $help, kind: $crate::Kind::$kind,
            params: &[$($crate::ParamDef { id: stringify!($p), unit: $crate::Unit::$unit, lo: $lo, hi: $hi, default: $d, help: $h }),*],
            make2: |sr| Box::new($ty::<2>::new(sr)), make8: |sr| Box::new($ty::<8>::new(sr)) };
    };
}

//! How a node is described. Panels, help, automation, saving and most tests are made from this.
use crate::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit { Hz, Semitones, Db, Level, Percent, Ms, Beats, Ratio, Count, Pitch, Choice, Switch, Sample }
use Unit::*;
/// How a value is moved. The app's scales, automation's straight lines and what a cable adds all follow this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Moved { /** An octave is as far low down as high up. */ BySemitones, /** Twice as long is as far as half as long. */ ByTimes, Evenly, /** Only set, never added to. */ Never }
impl Unit {
    pub fn moved(self) -> Moved { match self { Hz => Moved::BySemitones, Ms | Beats | Ratio => Moved::ByTimes, Semitones | Db | Level | Percent | Count => Moved::Evenly, Pitch | Choice | Switch | Sample => Moved::Never } }
    /// Where a value sits on the scale it's moved along, and back.
    pub fn to_scale(self, x: f32) -> f32 { match self.moved() { Moved::BySemitones => 12.0 * x.log2(), Moved::ByTimes => x.log2(), _ => x } }
    pub fn from_scale(self, s: f32) -> f32 { match self.moved() { Moved::BySemitones => (s / 12.0).exp2(), Moved::ByTimes => s.exp2(), _ => s } }
    /// An amount as written: 7 for "+7 semitones", 2 for "x2".
    pub fn amount(self, a: f32) -> f32 { if self.moved() == Moved::ByTimes { a.log2() } else { a } }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gives { Sound, Control }
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Runs { /** For each voice inside a Notes box, once outside. */ Either, /** Never inside a Notes box. */ Once }
#[derive(Debug)]
pub struct Setting { pub id: &'static str, pub unit: Unit, pub lo: f32, pub hi: f32, pub default: fn() -> f32, pub choices: &'static [&'static str], pub fast: bool, pub help: &'static str }
/// Stops the build if a range can't work.
pub const fn range(unit: Unit, lo: f32, hi: f32) -> f32 {
    assert!(lo < hi, "A range goes from its lowest to its highest.");
    assert!(lo > 0.0 || !matches!(unit, Hz | Ms | Beats | Ratio), "Hz, Ms, Beats and Ratio are moved by doubling, so a range can't start at 0. Start it at something too small to notice, such as 0.1 ms.");
    lo
}
#[derive(Debug)]
pub struct List { pub id: &'static str, pub help: &'static str, pub each: &'static [Setting] }
#[derive(Debug)]
pub struct Show { pub id: &'static str, pub unit: Unit, pub help: &'static str }
pub struct Def {
    pub id: &'static str, pub name: &'static str, pub about: &'static str, pub takes: &'static [&'static str], pub gives: Gives, pub fast: bool, pub runs: Runs,
    /// How late its sound comes out, in ms. Everything else is kept in time with it.
    pub delays: f32,
    pub settings: &'static [Setting], pub lists: &'static [List], pub shows: &'static [Show], pub test_with: &'static [(&'static str, fn() -> f32)],
    pub one: fn(SampleRate) -> Box<dyn Runner<1>>, pub eight: fn(SampleRate) -> Box<dyn Runner<8>>,
}
#[linkme::distributed_slice] pub static NODES: [Def];

pub trait Pick: Copy { const NAMES: &'static [&'static str]; fn from_index(i: usize) -> Self; fn index(self) -> usize; }
#[macro_export]
macro_rules! choices { ($t:ident: $($n:ident),* $(,)?) => {
    #[derive(Clone, Copy, Debug, PartialEq)] pub enum $t { $($n),* }
    impl $crate::Pick for $t { const NAMES: &'static [&'static str] = &[$(stringify!($n)),*]; fn from_index(i: usize) -> Self { [$($t::$n),*][i] } fn index(self) -> usize { self as usize } }
} }

/// The type a node file sees for each setting.
#[macro_export]
macro_rules! seen { ($a:lifetime, $v:ident, Choice($t:ident)) => { $crate::Steps<$t> }; ($a:lifetime, $v:ident, Switch) => { $crate::Steps<bool> }; ($a:lifetime, $v:ident, Sample) => { Option<&$a $crate::Audio> };
    ($a:lifetime, $v:ident, Count($r:expr) fast) => { compile_error!("A Count is whole and steps between blocks, so it can't be fast.") }; ($a:lifetime, $v:ident, $u:ident($r:expr) fast) => { $crate::Fast<$v> }; ($a:lifetime, $v:ident, $u:ident($r:expr)) => { $crate::Value<$v> } }
#[macro_export]
macro_rules! got { ($x:expr, Choice($t:ident)) => { $x.steps(|x| <$t as $crate::Pick>::from_index(x as usize)) }; ($x:expr, Switch) => { $x.steps(|x| x > 0.5) }; ($x:expr, Sample) => { $x.sample }; ($x:expr, Count($r:expr)) => { $x.whole() };
    ($x:expr, $u:ident($r:expr) fast) => { $x.fast() }; ($x:expr, $u:ident($r:expr)) => { $x.value() } }
#[macro_export]
macro_rules! seen_each { ($a:lifetime, Sample) => { Option<&$a $crate::Audio> }; ($a:lifetime, Switch) => { bool }; ($a:lifetime, $u:ident($r:expr)) => { f32 } }
#[macro_export]
macro_rules! got_each { ($x:expr, Sample) => { $x.sample }; ($x:expr, Switch) => { $x.to.0[0] > 0.5 }; ($x:expr, $u:ident($r:expr)) => { $x.to.0[0] } }
#[macro_export]
macro_rules! setting {
    ($id:ident, Choice($t:ident), $d:expr, $h:literal) => { $crate::Setting { id: stringify!($id), unit: $crate::Unit::Choice, lo: 0.0, hi: (<$t as $crate::Pick>::NAMES.len() - 1) as f32, default: || $crate::Pick::index($d) as f32, choices: <$t as $crate::Pick>::NAMES, fast: false, help: $h } };
    ($id:ident, Switch, $d:expr, $h:literal) => { $crate::Setting { id: stringify!($id), unit: $crate::Unit::Switch, lo: 0.0, hi: 1.0, default: || $d as u8 as f32, choices: &["off", "on"], fast: false, help: $h } };
    ($id:ident, Sample, $d:expr, $h:literal) => { $crate::Setting { id: stringify!($id), unit: $crate::Unit::Sample, lo: 0.0, hi: 0.0, default: || 0.0, choices: &[], fast: false, help: $h } };
    ($id:ident, $u:ident($r:expr) fast, $d:expr, $h:literal) => { $crate::Setting { id: stringify!($id), unit: $crate::Unit::$u, lo: $crate::range($crate::Unit::$u, $r.start, $r.end), hi: $r.end, default: || $d, choices: &[], fast: true, help: $h } };
    ($id:ident, $u:ident($r:expr), $d:expr, $h:literal) => { $crate::Setting { id: stringify!($id), unit: $crate::Unit::$u, lo: $crate::range($crate::Unit::$u, $r.start, $r.end), hi: $r.end, default: || $d, choices: &[], fast: false, help: $h } };
}
#[macro_export]
macro_rules! or { ($d:expr;) => { $d }; ($d:expr; $x:expr) => { $x } }

#[macro_export]
macro_rules! node {
    (id: $id:literal, name: $name:literal, about: $about:literal, takes: [$($take:ident),*], gives: $gives:ident $(($gfast:ident))?,
     $(runs: $runs:ident,)? $(delays: $late:literal ms,)?
     settings: { $($s:ident: $u:ident $(($($r:tt)*))? $($fast:ident)? = $d:expr, $h:literal;)* } $(,)?
     $(list $list:ident: $lh:literal { $($e:ident: $eu:ident $(($er:expr))? = $ed:expr, $eh:literal;)* } $(,)?)?
     $(shows: { $($w:ident: $wu:ident, $wh:literal;)* } $(,)?)?
     $(test_with: { $($tk:ident: $tv:expr),* } $(,)?)?) => {
        pub struct Settings<'a, const V: usize> { $(pub $s: $crate::seen!('a, V, $u $(($($r)*))? $($fast)?),)* $(pub $list: &'a [Entry<'a>],)? #[doc(hidden)] pub _a: std::marker::PhantomData<&'a ()> }
        $(#[derive(Clone, Copy)] pub struct Entry<'a> { /** Stays the same while other entries come and go. */ pub id: u32, $(pub $e: $crate::seen_each!('a, $eu $(($er))?),)* }
          impl<'a> Entry<'a> { pub fn read(id: u32, g: &[$crate::Given<'a, 1>]) -> Self { let mut g = g.iter(); Entry { id, $($e: { let x = g.next().unwrap(); $crate::got_each!(x, $eu $(($er))?) }),* } } })?
        $(#[allow(non_camel_case_types)] #[derive(Clone, Copy)] pub enum Shows { $($w),* } impl $crate::Shown for Shows { fn at(self) -> usize { self as usize } })?
        #[allow(unused_mut, unused_variables)]
        impl<'a, const V: usize> $crate::Runner<V> for State<V> {
            fn go(&mut self, g: &[$crate::Given<V>], entries: &[(u32, Vec<$crate::Given<1>>)], io: &mut $crate::Io<V>) {
                let mut g = g.iter();
                $(let $list: Vec<Entry> = entries.iter().map(|(id, g)| Entry::read(*id, g)).collect();)?
                let set = Settings { $($s: { let x = g.next().unwrap(); $crate::got!(x, $u $(($($r)*))? $($fast)?) },)* $($list: &$list,)? _a: std::marker::PhantomData };
                $crate::Node::run(self, &set, io)
            }
            fn wipe(&mut self, which: $crate::Which<V>) { $crate::Node::clear(self, which) }
        }
        #[$crate::linkme::distributed_slice($crate::NODES)] #[linkme(crate = $crate::linkme)]
        static DEF: $crate::Def = $crate::Def { id: $id, name: $name, about: $about, takes: &[$(stringify!($take)),*], gives: $crate::Gives::$gives, fast: $crate::or!(false; $(stringify!($gfast).len() == 4)?),
            runs: $crate::or!($crate::Runs::Either; $($crate::Runs::$runs)?), delays: $crate::or!(0.0; $($late)?),
            settings: &[$($crate::setting!($s, $u $(($($r)*))? $($fast)?, $d, $h)),*],
            lists: &[$($crate::List { id: stringify!($list), help: $lh, each: &[$($crate::setting!($e, $eu $(($er))?, $ed, $eh)),*] })?],
            shows: &[$($($crate::Show { id: stringify!($w), unit: $crate::Unit::$wu, help: $wh }),*)?],
            test_with: &[$($((stringify!($tk), || $crate::AsNumber::number($tv))),*)?],
            one: |r| Box::new(<State<1> as $crate::Node<1>>::new(r)), eight: |r| Box::new(<State<8> as $crate::Node<8>>::new(r)) };
    };
}
pub trait AsNumber { fn number(self) -> f32; }
impl AsNumber for f32 { fn number(self) -> f32 { self } }
impl AsNumber for bool { fn number(self) -> f32 { self as u8 as f32 } }

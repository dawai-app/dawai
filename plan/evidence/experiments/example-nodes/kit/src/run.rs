//! What a node is given while it runs.
use crate::*;

/// One setting during one block, with everything that moves it already in.
#[derive(Clone, Copy)]
pub struct Given<'a, const V: usize> { pub from: Wide<V>, pub to: Wide<V>, /** A step lands on this sample. */ pub step: usize, /** Only for a fast setting that something fast moves. */ pub each: Option<&'a [Wide<V>; BLOCK]>, pub sample: Option<&'a Audio> }
impl<'a, const V: usize> Given<'a, V> {
    /// For a `Count`: whole, and it steps instead of sliding.
    pub fn whole(&self) -> Value<V> { let x = self.to.map(f32::round); Value { from: x, by: Wide::ZERO, to: x } }
    pub fn still(x: f32) -> Self { Given { from: Wide::all(x), to: Wide::all(x), step: 0, each: None, sample: None } }
    pub fn value(&self) -> Value<V> { Value { from: self.from, by: (self.to - self.from) * (1.0 / BLOCK as f32), to: self.to } }
    pub fn fast(&self) -> Fast<V> { let v = self.value(); Fast(match self.each { Some(e) => *e, None => std::array::from_fn(|i| v.at(i)) }) }
    pub fn steps<T: Copy>(&self, f: impl Fn(f32) -> T) -> Steps<T> { Steps { was: f(self.from.0[0]), now: f(self.to.0[0]), step: self.step } }
}
/// Slides smoothly from where it was to where it's going.
#[derive(Clone, Copy)]
pub struct Value<const V: usize> { from: Wide<V>, by: Wide<V>, to: Wide<V> }
impl<const V: usize> Value<V> { pub fn end(&self) -> Wide<V> { self.to } pub fn at(&self, i: usize) -> Wide<V> { self.from + self.by * (i + 1) as f32 } }
/// Right for every sample, even when a sound moves it.
pub struct Fast<const V: usize>([Wide<V>; BLOCK]);
impl<const V: usize> Fast<V> { pub fn end(&self) -> Wide<V> { self.0[BLOCK - 1] } pub fn at(&self, i: usize) -> Wide<V> { self.0[i] } }
/// A switch or a choice. It changes on the exact sample.
#[derive(Clone, Copy)]
pub struct Steps<T: Copy> { was: T, now: T, step: usize }
impl<T: Copy> Steps<T> { pub fn end(&self) -> T { self.now } pub fn at(&self, i: usize) -> T { if i < self.step { self.was } else { self.now } } }

/// A place in the music, exact however late it is.
#[derive(Clone, Copy)]
pub struct Clock<const V: usize> { /** Beats at the start of the block. */ pub beat: [f64; V], pub each: f64 }
impl<const V: usize> Clock<V> {
    /// How far through a cycle of this many beats it is, from 0 to 1, at one sample.
    pub fn turn_at(&self, i: usize, cycle: Wide<V>) -> Wide<V> { Wide(std::array::from_fn(|v| ((self.beat[v] + self.each * (i + 1) as f64) / cycle.0[v] as f64).rem_euclid(1.0) as f32)) }
    pub fn turn(&self, cycle: Wide<V>) -> Wide<V> { self.turn_at(BLOCK - 1, cycle) }
}
/// How far through a cycle something is. It's worked out from the beat every time, so it's as exact after hours as at the start,
/// and it carries on smoothly when the length of the cycle changes.
pub struct Turning<const V: usize> { shift: [f64; V], cycle: [f64; V] }
impl<const V: usize> Turning<V> {
    pub fn new() -> Self { Turning { shift: [0.0; V], cycle: [0.0; V] } }
    pub fn clear(&mut self, which: Which<V>) { for v in 0..V { if which.0[v] { self.shift[v] = 0.0; self.cycle[v] = 0.0; } } }
    /// From 0 to 1, at the end of the block. After a jump it lines up with the beat again.
    pub fn turn(&mut self, io: &Io<V>, cycle: Wide<V>) -> Wide<V> {
        Wide(std::array::from_fn(|v| { let (start, now, was) = (io.age.beat[v], cycle.0[v] as f64, self.cycle[v]);
            if io.jumped || was == 0.0 { self.shift[v] = 0.0; } else if now != was { self.shift[v] = (self.shift[v] + (start / was).fract() - (start / now).fract()).rem_euclid(1.0); }
            self.cycle[v] = now;
            ((start + io.age.each * BLOCK as f64) / now + self.shift[v]).rem_euclid(1.0) as f32 }))
    }
}
/// The note each voice is playing. Outside a Notes box, the newest one.
#[derive(Clone, Copy)]
pub struct Note<const V: usize> {
    /** The key that was played, whatever glides do. For choosing a recording. */ pub number: Wide<V>,
    /** In semitones, 69 is the A at 440 Hz. Glides are already in it. */ pub pitch: Value<V>,
    /** 0 to 1. */ pub velocity: Wide<V>,
    /** The key is down. It changes between blocks. */ pub held: Which<V>,
    /** A random number from 0 to 1 that stays the same for the whole note. */ pub luck: Wide<V>,
}
pub trait Shown { fn at(self) -> usize; }

pub struct Io<'a, const V: usize> {
    /** What came in, and what goes out. */ pub sound: Sound<V>,
    pub trigger: Option<&'a Sound<V>>,
    /** What a control gives, from -1 to 1, at the end of the block. */ pub control: Wide<V>,
    /** The same for a fast control: one for every sample. */ pub controls: [Wide<V>; BLOCK],
    pub note: Note<V>,
    /** Voices whose note begins in this block. Inside a Notes box they've just been cleared. */ pub started: Which<V>,
    /** The song's place jumped just before this block: it started, someone moved it, or a loop went round. */ pub jumped: bool,
    /** Beats in this block. */ pub beats: f32,
    /** Since the note began. Outside a Notes box, the same as `song`. */ pub age: Clock<V>,
    /** Where the song is. */ pub song: Clock<V>,
    /** Set by a node that has nothing more to play, such as a sampler at the end of its sample. */ pub finished: Which<V>,
    /** Made by the engine for each block, from the node, the note and the place. */ pub seed: [u32; V], pub drawn: [u32; V], pub shown: [f32; 8],
}
impl<const V: usize> Io<'_, V> {
    /// From -1 to 1, one for each voice. The same node, note and place always give the same numbers.
    pub fn random(&mut self) -> Wide<V> { Wide(std::array::from_fn(|v| self.random_for(v))) }
    /// The same for one voice. It never changes what the others get.
    pub fn random_for(&mut self, v: usize) -> f32 { self.drawn[v] += 1; mix(self.seed[v], self.drawn[v]) as f32 / u32::MAX as f32 * 2.0 - 1.0 }
    /// A number for the panel. It may be dropped, and never goes in the song.
    pub fn show(&mut self, what: impl Shown, x: Wide<V>) { self.shown[what.at()] = x.0[0]; }
}
pub fn mix(a: u32, b: u32) -> u32 { let mut x = a ^ b.wrapping_mul(0x9E37_79B9); x = (x ^ (x >> 16)).wrapping_mul(0x85EB_CA6B); x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35); x ^ (x >> 16) }
pub trait Node<const V: usize>: Send {
    type Settings<'a>;
    /// The only place memory may be reserved.
    fn new(rate: SampleRate) -> Self where Self: Sized;
    fn run(&mut self, set: &Self::Settings<'_>, io: &mut Io<V>);
    /// Forget what these voices were playing. The engine asks for it before every new note inside a Notes box.
    fn clear(&mut self, _which: Which<V>) {}
}
/// Made by `node!`. Lets the engine run any node without knowing its settings.
pub trait Runner<const V: usize>: Send { fn go(&mut self, g: &[Given<V>], entries: &[(u32, Vec<Given<1>>)], io: &mut Io<V>); fn wipe(&mut self, which: Which<V>); }

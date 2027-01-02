//! For whoever runs nodes: the engine, and [`Try`](crate::Try) in tests. A node file needs none of this.
//!
//! Make a node with `one` or `eight` from its [`Def`](crate::describe::Def), then call [`Runner::play`] for every
//! block, with one [`Given`] for each setting, in the description's order:
//!
//! ```
//! # use kit::*; use kit::engine::Given;
//! # node! { id: "half", name: "Half", about: "Halves the sound.", takes: [sound], gives: Sound,
//! #     settings: { level: Percent(0.0..100.0) = 50.0, "How much is left."; } }
//! # pub struct State<const V: usize>;
//! # impl<const V: usize> Node<V> for State<V> {
//! #     type Settings<'a> = Settings<'a, V>;
//! #     fn new(_: SampleRate) -> Self { State }
//! #     fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
//! #         for i in 0..BLOCK { io.sound[i] = io.sound[i] * (set.level.at(i) / 100.0); }
//! #     }
//! # }
//! let def = kit::describe::find("half").unwrap();
//! let mut runner = (def.one)(SampleRate(48_000.0));
//! let given: Vec<Given<1>> = def.settings.iter().map(|s| Given::still(s.gets(Wide::all(s.start)))).collect();
//! let mut io = Io::quiet();
//! io.sound = [Stereo::both(Wide::ONE); BLOCK];
//! runner.play(&given, &[], &mut io);
//! assert_eq!(io.sound[0].left, Wide([0.5]));
//! ```
use crate::run::{Entries, Fast, Steps, Switch, Value};
pub use crate::slide::Slide;
#[cfg(debug_assertions)]
pub use crate::sound::Left;
pub use crate::sound::smooth;
use crate::{Audio, BLOCK, Io, Which, Wide};
use std::marker::PhantomData;

/// The most numbers one node can send to its panel.
pub const SHOWS: usize = 8;

/// One setting for one block, with everything that moves it already in. It's the number the node gets, which is in the
/// setting's own unit, but for a `Level` what to multiply by. A [`Slide`] works that out, and stops steps from clicking.
/// For one that never moves, use [`Setting::gets`](crate::describe::Setting::gets).
#[derive(Clone, Copy, Debug)]
pub struct Given<'a, const V: usize> {
    /// Where it was at the end of the last block. In a voice's first block, its value at that note's own start: never
    /// the last block's, or a new note would slide in from what the voice before it had.
    pub from: Wide<V>,
    /// Where it is at the end of this one.
    pub to: Wide<V>,
    /// For a switch or a choice: the sample it changes on. Always 0 inside a Notes box, so it changes there at the
    /// start of the block the step falls in, for every voice. That's up to 0.7 ms early or late for a note already
    /// sounding, but it never depends on which other notes share the eight, and a note that starts right on the step has the new
    /// value from its first sample.
    pub step: usize,
    /// For a switch: its fade from 0 to 1, at the end of the last block and of this one. A [`Slide`] works that out too.
    /// In a voice's first block it's still, at that note's own start. Without it, it goes from `from` to `to`, which is
    /// right for a switch that stands still.
    pub fade: Option<(Wide<V>, Wide<V>)>,
    /// Only for a `fast` setting that something fast is moving: its value at every sample.
    pub every: Option<&'a [Wide<V>; BLOCK]>,
    /// For a `Sample`: the recording, once it's loaded.
    pub sample: Option<&'a Audio>,
}

impl<'a, const V: usize> Given<'a, V> {
    pub fn still(x: Wide<V>) -> Self {
        Self::moving(x, x)
    }

    pub fn moving(from: Wide<V>, to: Wide<V>) -> Self {
        Given {
            from,
            to,
            step: 0,
            fade: None,
            every: None,
            sample: None,
        }
    }

    pub fn sample(sample: Option<&'a Audio>) -> Self {
        Given {
            sample,
            ..Self::still(Wide::ZERO)
        }
    }
}

/// How `node!` reads what it's given, by unit.
#[doc(hidden)]
impl<const V: usize> Given<'_, V> {
    pub fn number(&self) -> Value<V> {
        Value::sliding(self.from, self.to)
    }

    /// For what is only ever whole: it steps, and never slides through what's between.
    pub fn whole(&self) -> Value<V> {
        let x = self.to.map(f32::round);
        Value::sliding(x, x)
    }

    pub fn fast(&self) -> Fast<V> {
        let value = self.number();
        Fast(
            self.every
                .copied()
                .unwrap_or_else(|| std::array::from_fn(|i| value.at(i))),
        )
    }

    pub fn switch(&self) -> Switch<V> {
        let (from, to) = self.fade.unwrap_or((self.from, self.to));
        Switch {
            on: self.steps(|x| x > 0.5),
            fade: Value::sliding(from, to),
        }
    }

    pub fn steps<T: Copy>(&self, read: impl Fn(f32) -> T) -> Steps<T> {
        Steps {
            from: read(self.from.0[0]),
            to: read(self.to.0[0]),
            step: self.step,
        }
    }
}

/// dB as what to multiply by. The setting's lowest is off, which is real silence.
#[doc(hidden)]
pub fn multiplier<const V: usize>(db: Wide<V>, off: f32) -> Wide<V> {
    db.above(off).pick(db.from_db(), 0.0)
}

/// One entry of a node's list.
#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    /// Stays the same while other entries come and go.
    pub id: u32,
    /// In the order of the list's description.
    pub values: &'a [Cell<'a>],
}

/// One value in a list.
#[derive(Clone, Copy, Debug)]
pub enum Cell<'a> {
    /// A number in its own unit, a switch as 0 or 1, or which choice.
    Number(f32),
    /// The recording, once it's loaded.
    Sample(Option<&'a Audio>),
    Text(&'a str),
}

/// How `node!` reads a list's values.
#[doc(hidden)]
impl<'a> Cell<'a> {
    pub fn number(&self) -> f32 {
        if let Cell::Number(x) = self { *x } else { 0.0 }
    }

    pub fn sample(&self) -> Option<&'a Audio> {
        if let Cell::Sample(sample) = self {
            *sample
        } else {
            None
        }
    }

    pub fn text(&self) -> &'a str {
        if let Cell::Text(text) = self {
            text
        } else {
            ""
        }
    }
}

#[doc(hidden)]
pub fn entries<'a, E>(rows: &'a [Row<'a>]) -> Entries<'a, E> {
    Entries {
        rows,
        entry: PhantomData,
    }
}

/// A node of any kind, ready to run. `node!` makes this.
pub trait Runner<const V: usize>: Send {
    /// Runs one block. `given` has one for each setting, and `list` the entries of its list, if it has one. It never
    /// reserves memory. It panics if there are fewer settings or values than the description has.
    fn play<'a>(&mut self, given: &'a [Given<'a, V>], list: &'a [Row<'a>], io: &mut Io<V>);

    /// Makes these voices forget what they played. Call it before every new note inside a Notes box, and at no other
    /// time.
    fn clear_voices(&mut self, which: Which<V>);
}

/// Made by `node!` from what a node shows.
pub trait Shown {
    fn index(self) -> usize;
}

/// Stirs two numbers into one that looks random, the same every time.
pub fn mix(a: u32, b: u32) -> u32 {
    let mut x = a ^ b.wrapping_mul(0x9E37_79B9);
    x = (x ^ (x >> 16)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    x ^ (x >> 16)
}

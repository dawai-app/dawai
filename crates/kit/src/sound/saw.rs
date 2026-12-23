//! A saw at any pitch, without the harsh tones that a plain one makes high up.
use crate::{SampleRate, ToWide, Which, Wide};

/// A tone that rises evenly from -1 to 1 and falls straight back, for each voice.
///
/// A plain one would hold pitches too high for the sample rate, and those fold back as wrong notes. So the fall is
/// spread over four samples, along a smooth curve (a cubic B-spline). That dulls the top a little, which `next` makes
/// up for by looking one sample to either side. So it's one sample late.
#[derive(Clone, Debug)]
pub struct Saw<const V: usize> {
    /// One sample's length in seconds.
    each: f32,
    /// How far through its cycle it is, from 0 up to 1.
    turn: Wide<V>,
    bright: Bright<V>,
}

impl<const V: usize> Saw<V> {
    pub fn new(rate: SampleRate) -> Self {
        Saw {
            each: 1.0 / rate.0,
            turn: Wide::ZERO,
            bright: Bright::new(),
        }
    }

    /// These voices begin here in their cycle, from 0 up to 1, after silence.
    pub fn begin(&mut self, which: Which<V>, turn: impl ToWide<V>) {
        self.turn = which.pick(turn.wide().fract(), self.turn);
        self.bright.clear(which);
    }

    /// The next sample, at this pitch. What's too high for the sample rate is silent.
    pub fn next(&mut self, hz: Wide<V>) -> Wide<V> {
        let step = (hz * self.each).max(1e-7).min(0.5);
        self.turn = (self.turn + step).fract();
        let fits = ((0.5 - step) * 32.0).min(1.0);
        self.bright.next(smooth(self.turn, step) * fits)
    }
}

/// How high a saw is here in its cycle, with its fall spread over the samples around it. `step` is how much of a cycle one
/// sample is, up to a half.
pub(super) fn smooth<const V: usize>(turn: Wide<V>, step: Wide<V>) -> Wide<V> {
    let samples = 1.0 / step;
    let since = fall(turn * samples);
    let until = fall((1.0 - turn) * samples);
    turn * 2.0 - 1.0 + (since - until) * 2.0
}

/// How much of the fall is still to come, this many samples after its middle: a half, down to nothing after two.
fn fall<const V: usize>(samples: Wide<V>) -> Wide<V> {
    let power = |x: Wide<V>| {
        let x = x.max(0.0);
        x * x * (x * x)
    };
    (power(2.0 - samples) - power(1.0 - samples) * 4.0) * (1.0 / 24.0)
}

/// How much of its neighbours to take away from a sample. It cancels what the curve dulls, up to about 10,000 Hz.
const BRIGHTEN: f32 = 1.0 / 6.0;

/// Makes up for what the curve dulls. What comes out is one sample late.
#[derive(Clone, Debug)]
pub(super) struct Bright<const V: usize> {
    /// The last two samples, before the top was made up for.
    last: [Wide<V>; 2],
}

impl<const V: usize> Bright<V> {
    pub fn new() -> Self {
        Bright {
            last: [Wide::ZERO; 2],
        }
    }

    pub fn clear(&mut self, which: Which<V>) {
        for last in &mut self.last {
            last.clear(which);
        }
    }

    pub fn next(&mut self, new: Wide<V>) -> Wide<V> {
        let [before, middle] = self.last;
        self.last = [middle, new];
        middle * (1.0 + 2.0 * BRIGHTEN) - (before + new) * BRIGHTEN
    }
}

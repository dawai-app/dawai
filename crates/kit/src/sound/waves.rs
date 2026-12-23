//! A sine, a triangle and a square at any pitch. Each can be pushed ahead in its cycle at every sample, which is how one of
//! them shapes another and stays in tune.
use super::saw::{Bright, smooth};
use crate::{SampleRate, ToWide, Which, Wide};

/// The smallest and the largest part of a cycle that one sample can be, for spreading a jump or a corner over the samples
/// around it.
fn one_sample<const V: usize>(went: Wide<V>) -> Wide<V> {
    went.abs().max(1e-7).min(0.5)
}

/// How far through its cycle each voice is.
#[derive(Clone, Debug)]
struct Cycle<const V: usize> {
    /// One sample's length in seconds.
    each: f32,
    turn: Wide<V>,
    /// How far it was pushed ahead at the last sample.
    ahead: Wide<V>,
    /// 0 for a voice that has only just begun, which has no last sample. 1 for the rest.
    goes_on: Wide<V>,
}

/// One sample of a cycle.
struct Place<const V: usize> {
    /// Where it is, from 0 up to 1.
    turn: Wide<V>,
    /// How far it went since the last sample, in turns, with what it was pushed. Below 0 it went back.
    went: Wide<V>,
    /// 1, down to 0 for a pitch that's too high for the sample rate.
    fits: Wide<V>,
    /// 0 for a voice that has only just begun, 1 for the rest.
    goes_on: Wide<V>,
}

impl<const V: usize> Cycle<V> {
    fn new(rate: SampleRate) -> Self {
        Cycle {
            each: 1.0 / rate.0,
            turn: Wide::ZERO,
            ahead: Wide::ZERO,
            goes_on: Wide::ZERO,
        }
    }

    fn begin(&mut self, which: Which<V>, turn: impl ToWide<V>) {
        self.turn = which.pick(turn.wide().fract(), self.turn);
        self.goes_on.clear(which);
    }

    /// What it's pushed is never added to the turn it keeps, so its pitch stays the same on average.
    fn next(&mut self, hz: Wide<V>, ahead: Wide<V>) -> Place<V> {
        let step = (hz * self.each).max(1e-7).min(0.5);
        self.turn = (self.turn + step).fract();
        let goes_on = self.goes_on;
        let went = step + (ahead - self.ahead) * goes_on;
        self.ahead = ahead;
        self.goes_on = Wide::ONE;
        Place {
            turn: (self.turn + ahead).fract(),
            went,
            fits: ((0.5 - step) * 32.0).min(1.0),
            goes_on,
        }
    }
}

/// A sine for each voice, from -1 to 1. It starts at 0 and rises.
#[derive(Clone, Debug)]
pub struct Sine<const V: usize> {
    cycle: Cycle<V>,
}

impl<const V: usize> Sine<V> {
    pub fn new(rate: SampleRate) -> Self {
        Sine {
            cycle: Cycle::new(rate),
        }
    }

    /// These voices begin here in their cycle, from 0 up to 1.
    pub fn begin(&mut self, which: Which<V>, turn: impl ToWide<V>) {
        self.cycle.begin(which, turn);
    }

    /// The next sample, at this pitch, pushed this many turns ahead, or back when it's below 0. A pitch that's too high for
    /// the sample rate is silent. Unlike the other waves it isn't late.
    pub fn next(&mut self, hz: Wide<V>, ahead: impl ToWide<V>) -> Wide<V> {
        let place = self.cycle.next(hz, ahead.wide());
        place.turn.sin_turn() * place.fits
    }
}

/// A triangle for each voice, from -1 to 1. It starts at 0 and rises, as a sine does.
///
/// Its corners are smoothed the way the [`Saw`](crate::Saw)'s fall is, so it's one sample late too.
#[derive(Clone, Debug)]
pub struct Triangle<const V: usize> {
    cycle: Cycle<V>,
    bright: Bright<V>,
}

impl<const V: usize> Triangle<V> {
    pub fn new(rate: SampleRate) -> Self {
        Triangle {
            cycle: Cycle::new(rate),
            bright: Bright::new(),
        }
    }

    /// These voices begin here in their cycle, from 0 up to 1, after silence.
    pub fn begin(&mut self, which: Which<V>, turn: impl ToWide<V>) {
        self.cycle.begin(which, turn);
        self.bright.clear(which);
    }

    /// The next sample, at this pitch, pushed this many turns ahead, or back when it's below 0. What's too high for the
    /// sample rate is silent.
    pub fn next(&mut self, hz: Wide<V>, ahead: impl ToWide<V>) -> Wide<V> {
        let place = self.cycle.next(hz, ahead.wide());
        let step = one_sample(place.went);
        let samples = 1.0 / step;
        // How far it is from its top, up to half a turn. From there it's the rest of that half to its lowest.
        let from_top = ((place.turn + 0.25).fract() - 0.5).abs();
        let round = bend(from_top * samples) - bend((0.5 - from_top) * samples);
        let new = 1.0 - from_top * 4.0 - round * step * 8.0;
        self.bright.next(new * place.fits)
    }
}

/// How far a corner is rounded off, this many samples away from it: nothing after two. It's for a line that starts to rise by
/// one more each sample. This is what the saw's `fall` adds up to.
fn bend<const V: usize>(samples: Wide<V>) -> Wide<V> {
    let power = |x: Wide<V>| {
        let x = x.max(0.0);
        x * x * (x * x) * x
    };
    (power(2.0 - samples) - power(1.0 - samples) * 4.0) * (1.0 / 120.0)
}

/// A square for each voice, with a width that can move at every sample.
///
/// It's high for `width` of its cycle and low for the rest, always 2 apart. It's 0 on average at any width, so nothing thumps
/// when one starts. So a narrow one reaches further one way: it's `2 - 2 * width` when it's high and `-2 * width` when it's
/// low. At a half that's 1 and -1, and at 0.05 it's 1.9 and -0.1. Its corners go up to 0.08 past that,
/// and up to 0.16 where it's high or low for under four samples.
///
/// It's one saw taken from another, `width` further on, so it has no harsh wrong notes, and it's one sample late.
///
/// Some wrong notes are left when the width moves faster than the tone itself. At 261 Hz, with a width that goes up and down
/// 1,044 times a second, they're 34.9 dB under the sound, where a plain square's are 13.9 dB under it.
#[derive(Clone, Debug)]
pub struct Square<const V: usize> {
    cycle: Cycle<V>,
    /// At the last sample.
    width: Wide<V>,
    bright: Bright<V>,
}

impl<const V: usize> Square<V> {
    pub fn new(rate: SampleRate) -> Self {
        Square {
            cycle: Cycle::new(rate),
            width: Wide::ZERO,
            bright: Bright::new(),
        }
    }

    /// These voices begin here in their cycle, from 0 up to 1, after silence.
    pub fn begin(&mut self, which: Which<V>, turn: impl ToWide<V>) {
        self.cycle.begin(which, turn);
        self.bright.clear(which);
    }

    /// The next sample, at this pitch, high for this part of its cycle (0 to 1), and pushed this many turns ahead, or back
    /// when it's below 0. What's too high for the sample rate is silent, and so is a width of 0 or 1.
    pub fn next(&mut self, hz: Wide<V>, width: impl ToWide<V>, ahead: impl ToWide<V>) -> Wide<V> {
        let width = width.wide().max(0.0).min(1.0);
        let place = self.cycle.next(hz, ahead.wide());
        let wider = (width - self.width) * place.goes_on;
        self.width = width;
        // It rises where the one falls, and falls where the other does. That one moves with the width.
        let up = smooth(place.turn, one_sample(place.went));
        let down = smooth((place.turn - width).fract(), one_sample(place.went - wider));
        self.bright.next((down - up) * place.fits)
    }
}

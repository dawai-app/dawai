//! One filter for everything that needs one. It gives the lows, the band and the highs together.
use crate::{SampleRate, Stereo, Which, Wide};
use std::array::from_fn;
use std::f32::consts::PI;

/// A filter with less than this in both its memories has nothing left: -360 dB. A low one that rings takes seconds to get
/// from here to 1e-20, and is already slow on the way.
const GONE: f32 = 1e-18;

/// Splits a sound at a pitch, 12 dB an octave to either side.
///
/// The pitch may be anywhere else at every sample. Whatever it does, what the filter remembers never grows by itself:
/// each step can only take away from it. (Its two memories, squared and added up, change by -4 * k * band² * g, and
/// neither `k` nor `g` is ever below 0.) So no sweep can make it run away.
///
/// ```
/// # use kit::*;
/// # let (rate, mut io) = (SampleRate(48_000.0), Io::<1>::quiet());
/// let mut filter = Filter::new();
/// let edge = Edge::new(rate, Wide::all(800.0), Wide::all(0.7));
/// for i in 0..BLOCK {
///     io.sound[i] = filter.next(io.sound[i], &edge).low;
/// }
/// filter.settle();
/// ```
#[derive(Clone, Debug)]
pub struct Filter<const V: usize> {
    /// What it remembers of the band and of the lows, for left and right.
    band: [Wide<V>; 2],
    low: [Wide<V>; 2],
}

/// Where a filter splits, worked out once for as many samples and filters as share it.
#[derive(Clone, Copy, Debug)]
pub struct Edge<const V: usize> {
    /// How much of what's remembered stays, of what's new goes to the band, and to the lows.
    stays: Wide<V>,
    to_band: Wide<V>,
    to_low: Wide<V>,
    /// One over how high it peaks.
    k: Wide<V>,
}

/// What a filter gives for one sample. `low + band / peak + high` is the sound that came in.
#[derive(Clone, Copy, Debug)]
pub struct Bands<const V: usize> {
    pub low: Stereo<V>,
    /// As loud as `peak` right at the edge. Divide it by `peak` to have it as it came.
    pub band: Stereo<V>,
    pub high: Stereo<V>,
}

impl<const V: usize> Edge<V> {
    /// At this pitch, where the lows and the highs are `peak` times as loud as they came. At 0.707 there's no peak: it's
    /// as flat as can be, and 3 dB down right there. It must be above 0. The pitch stays a little below half the sample
    /// rate.
    pub fn new(rate: SampleRate, hz: Wide<V>, peak: Wide<V>) -> Self {
        let x = (hz * (PI / rate.0)).max(0.0).min(0.49 * PI);
        // The tangent of x is sin / cos. Kept apart, they need only one division between them.
        let (sin, cos) = (x.sin_quarter(), (PI / 2.0 - x).sin_quarter());
        let k = 1.0 / peak;
        let all = 1.0 / (cos * cos + sin * sin + k * sin * cos);
        Edge {
            stays: cos * cos * all,
            to_band: sin * cos * all,
            to_low: sin * sin * all,
            k,
        }
    }
}

impl<const V: usize> Default for Filter<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const V: usize> Filter<V> {
    pub fn new() -> Self {
        Filter {
            band: [Wide::ZERO; 2],
            low: [Wide::ZERO; 2],
        }
    }

    /// These voices forget what they heard.
    pub fn clear(&mut self, which: Which<V>) {
        for memory in self.band.iter_mut().chain(&mut self.low) {
            memory.clear(which);
        }
    }

    /// Puts away what's left of a sound that has died away, as [`Wide::unless_tiny`] does. Call it once, at the end of every
    /// block. Looking at every sample made some nodes take nearly twice as long.
    ///
    /// What rings goes back and forth between the two memories, so one of them is often near 0. Only when both are is the
    /// sound gone. Putting one away by itself would stop the ringing halfway, and the other would stay for seconds.
    pub fn settle(&mut self) {
        for (band, low) in self.band.iter_mut().zip(&mut self.low) {
            let gone = band.abs().max(low.abs()).below(GONE);
            band.clear(gone);
            low.clear(gone);
        }
    }

    /// The next sample.
    pub fn next(&mut self, x: Stereo<V>, edge: &Edge<V>) -> Bands<V> {
        let x = [x.left, x.right];
        let each: [_; 2] = from_fn(|side| {
            let new = x[side] - self.low[side];
            let band = edge.stays * self.band[side] + edge.to_band * new;
            let low = self.low[side] + edge.to_band * self.band[side] + edge.to_low * new;
            self.band[side] = band * 2.0 - self.band[side];
            self.low[side] = low * 2.0 - self.low[side];
            [low, band, x[side] - edge.k * band - low]
        });
        let [low, band, high] = from_fn(|part| Stereo {
            left: each[0][part],
            right: each[1][part],
        });
        Bands { low, band, high }
    }
}

#[cfg(debug_assertions)]
impl<const V: usize> Drop for Filter<V> {
    fn drop(&mut self) {
        let held = |band: f32, low: f32| {
            let most = band.abs().max(low.abs());
            most > 0.0 && most < GONE
        };
        let mut sides = self.band.iter().zip(&self.low);
        super::Left::done(sides.any(|(band, low)| (0..V).any(|v| held(band.0[v], low.0[v]))));
    }
}

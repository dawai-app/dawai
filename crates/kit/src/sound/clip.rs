//! Pushing a sound too hard, in three ways, with fewer wrong notes than a plain curve gives.
use super::saw::Bright;
use crate::{Stereo, Which, Wide};
use std::f32::consts::TAU;
use std::mem::replace;

/// Holds a sound within -1 and 1, whatever comes in. A quiet sound goes through as it came.
///
/// Bending each sample by itself makes overtones too high for the sample rate, and those fold back as wrong notes. So each
/// sample that comes out is the average of the curve all the way from one sample to the next. An average can't go past the
/// top of its curve. It dulls the highs a little, so they're made that much brighter before. (Afterwards it could go past the
/// top.) What comes out is one and a half samples late.
///
/// ```
/// # use kit::*;
/// # let mut io = Io::<1>::quiet();
/// let mut clip = Clip::new();
/// for i in 0..BLOCK {
///     io.sound[i] = clip.soft(io.sound[i] * 4.0); // pushed by 12 dB
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Clip<const V: usize> {
    /// For left and right.
    bright: [Bright<V>; 2],
    last: [Wide<V>; 2],
}

impl<const V: usize> Default for Clip<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const V: usize> Clip<V> {
    pub fn new() -> Self {
        Clip {
            bright: [Bright::new(), Bright::new()],
            last: [Wide::ZERO; 2],
        }
    }

    /// These voices forget what they heard.
    pub fn clear(&mut self, which: Which<V>) {
        self.bright.iter_mut().for_each(|side| side.clear(which));
        self.last.iter_mut().for_each(|side| side.clear(which));
    }

    /// Rounds the tops off: more and more the louder it gets, and flat from 1.875 on.
    pub fn soft(&mut self, x: Stereo<V>) -> Stereo<V> {
        self.average(x, soft)
    }

    /// Cuts the tops off at 1 and -1, and leaves everything below as it is.
    pub fn hard(&mut self, x: Stereo<V>) -> Stereo<V> {
        self.average(x, hard)
    }

    /// What goes over the top comes back down, and further on up again: the sine of the sound. The first top is at 1.57.
    pub fn fold(&mut self, x: Stereo<V>) -> Stereo<V> {
        self.average(x, fold)
    }

    /// Switching between the three makes no difference to what's remembered.
    fn average(
        &mut self,
        x: Stereo<V>,
        curve: impl Fn(Wide<V>, Wide<V>) -> Wide<V>,
    ) -> Stereo<V> {
        x.each(|side, x| {
            let new = self.bright[side].next(x);
            let old = replace(&mut self.last[side], new);
            // Rounding could take it a hair past the top.
            curve(old, new).max(-1.0).min(1.0)
        })
    }
}

/// Two samples closer than this count as the same: the average between them is the curve right there.
const SAME: f32 = 1e-9;

/// `sum` is what the curve adds up to from `a` to `b`. When they're the same it's nothing by nothing, so it takes `there`.
fn share<const V: usize>(
    sum: Wide<V>,
    a: Wide<V>,
    b: Wide<V>,
    there: Wide<V>,
) -> Wide<V> {
    let far = b - a;
    let same = far.abs().below(SAME);
    same.pick(there, sum / same.pick(1.0, far))
}

/// The average of the hard curve from `a` to `b`.
///
/// Up to the top it adds up to half of x * x, and past it to one more for each 1. They're worked out apart, and each from the
/// difference of `a` and `b`, so that the answer is right even when those are nearly the same.
fn hard<const V: usize>(a: Wide<V>, b: Wide<V>) -> Wide<V> {
    let [in_a, in_b] = [a, b].map(|x| x.max(-1.0).min(1.0));
    let within = (in_b - in_a) * (in_b + in_a) * 0.5;
    let past = (b - in_b) * in_b - (a - in_a) * in_a;
    share(within + past, a, b, in_b)
}

/// Where the soft curve gets flat.
const FLAT: f32 = 15.0 / 8.0;

/// The average of the soft curve from `a` to `b`.
///
/// With u from -1 to 1 for x from -1.875 to 1.875 it's (15 u - 10 u³ + 3 u⁵) / 8. It's as steep as the sound itself at 0, and
/// at the top it gets flat so gently that it has few high overtones. What it adds up to is
/// (7.5 u² - 2.5 u⁴ + 0.5 u⁶) / 8, written here as a difference, as in `hard`.
fn soft<const V: usize>(a: Wide<V>, b: Wide<V>) -> Wide<V> {
    let [a, b] = [a, b].map(|x| x * (1.0 / FLAT));
    let [in_a, in_b] = [a, b].map(|u| u.max(-1.0).min(1.0));
    let (aa, bb) = (in_a * in_a, in_b * in_b);
    let steep = 7.5 - (aa + bb) * 2.5 + (aa * aa + aa * bb + bb * bb) * 0.5;
    let within = (in_b - in_a) * (in_b + in_a) * steep * 0.125;
    let past = (b - in_b) * in_b - (a - in_a) * in_a;
    let there = in_b * (15.0 - bb * (10.0 - bb * 3.0)) * 0.125;
    share(within + past, a, b, there)
}

/// The average of the sine from `a` to `b`: the sine halfway, times sin(h) / h for half of what's between them.
fn fold<const V: usize>(a: Wide<V>, b: Wide<V>) -> Wide<V> {
    let half = (b - a) * 0.5;
    let near = half.abs().below(0.1);
    // Close to 0 the start of its series is nearer than a division.
    let part = near.pick(
        1.0 - half * half * (1.0 / 6.0),
        (half * (1.0 / TAU)).sin_turn() / near.pick(1.0, half),
    );
    ((a + half) * (1.0 / TAU)).sin_turn() * part
}

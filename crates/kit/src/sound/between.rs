//! What a sound is between its samples.
use crate::{BLOCK, Sound, Stereo, Wide};
use std::f32::consts::PI;

/// Between `b` and `c`, `part` of the way from 0 up to 1, as a smooth curve that also looks at their neighbours. At 0
/// it's exactly `b`.
pub(crate) fn smooth([a, b, c, d]: [f32; 4], part: f32) -> f32 {
    let bend = 2.0 * a - 5.0 * b + 4.0 * c - d + part * (3.0 * (b - c) + d - a);
    b + 0.5 * part * (c - a + part * bend)
}

/// How many samples to either side a peak between two of them is worked out from.
const SIDE: usize = 6;
/// How many samples from before a block it takes.
const BEFORE: usize = 2 * SIDE - 1;

/// Finds how loud a sound gets, its peaks between samples too. A speaker plays those, so a sound whose samples are all
/// below full level can still go over it.
///
/// It looks at each sample and at three places before the next one, as meters do.
#[derive(Clone, Debug)]
pub struct Peaks<const V: usize> {
    before: [Stereo<V>; BEFORE],
    /// How much of each sample there is at each of the three places.
    parts: [[f32; 2 * SIDE]; 3],
}

impl<const V: usize> Default for Peaks<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const V: usize> Peaks<V> {
    /// How many samples late its answers are.
    pub const LATE: usize = SIDE;

    pub fn new() -> Self {
        let parts = std::array::from_fn(|place| {
            // The curve that goes through every sample and holds nothing too high for them, faded out after six.
            let each: [f32; 2 * SIDE] = std::array::from_fn(|k| {
                let x = PI * (k as f32 - (SIDE - 1) as f32 - (place + 1) as f32 / 4.0);
                x.sin() / x * (0.5 + 0.5 * (x / SIDE as f32).cos())
            });
            let all: f32 = each.iter().sum();
            each.map(|part| part / all)
        });
        Peaks {
            before: [Stereo::SILENCE; BEFORE],
            parts,
        }
    }

    /// Takes the next block. Each answer is how loud the louder side gets from the sample `LATE` before that one until
    /// the sample after it.
    pub fn next(&mut self, sound: &Sound<V>) -> [Wide<V>; BLOCK] {
        let mut all = [Stereo::SILENCE; BEFORE + BLOCK];
        all[..BEFORE].copy_from_slice(&self.before);
        all[BEFORE..].copy_from_slice(sound);
        self.before.copy_from_slice(&all[BLOCK..]);
        let mut loudest: [_; BLOCK] = std::array::from_fn(|i| all[i + SIDE - 1].loudest());
        for parts in &self.parts {
            // One share at a time for the whole block, which is what a processor is quickest at.
            let mut between = [Stereo::SILENCE; BLOCK];
            for (k, part) in parts.iter().enumerate() {
                for (sum, x) in between.iter_mut().zip(&all[k..]) {
                    *sum = *sum + *x * *part;
                }
            }
            for (most, x) in loudest.iter_mut().zip(&between) {
                *most = most.max(x.loudest());
            }
        }
        loudest
    }
}

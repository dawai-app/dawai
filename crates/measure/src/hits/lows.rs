//! The lows of a sound, to see whether it repeats from one wave to the next.

use super::{mean, value};
use std::{f64::consts::TAU, ops::Range};

/// Up to here, in Hz.
const LOWS_HZ: f64 = 400.0;

/// Against the loudest value: −80 dB.
const SILENT: f64 = 1e-4;

pub(super) struct Lows {
    /// Both sides, one value for every `step` frames.
    pub(super) values: Vec<[f64; 2]>,
    /// The energy of all before each.
    energy: Vec<f64>,
    pub(super) step: usize,
    pub(super) rate: f64,
    /// A part with less energy than this for each value is as good as silent.
    silent: f64,
}

impl Lows {
    /// At about `around` samples a second. `loudest` is the highest value in the whole sound, which this can be a part of.
    pub(super) fn new(rate: u32, around: f64, sound: &[[f32; 2]], loudest: f32) -> Lows {
        let step = ((rate as f64 / around).round() as usize).max(1);
        let follow = 1.0 - (-TAU * LOWS_HZ * step as f64 / rate as f64).exp();
        let (mut slow, mut slower) = ([0.0; 2], [0.0; 2]);
        let values = sound.chunks_exact(step).map(|frames| {
            for side in 0..2 {
                let now = mean(frames.iter().map(|frame| value(frame[side])));
                slow[side] += follow * (now - slow[side]);
                slower[side] += follow * (slow[side] - slower[side]);
            }
            slower
        });
        let values: Vec<[f64; 2]> = values.collect();
        let mut sum = 0.0;
        let energy = values.iter().map(|value| {
            sum += value[0] * value[0] + value[1] * value[1];
            sum
        });
        Lows {
            energy: std::iter::once(0.0).chain(energy).collect(),
            values,
            step,
            rate: rate as f64 / step as f64,
            silent: (loudest as f64 * SILENT).powi(2),
        }
    }

    pub(super) fn ms(&self, ms: f64) -> usize {
        (ms * self.rate / 1_000.0).round() as usize
    }

    /// The energy of a part. Never less than 0, which rounding could give.
    pub(super) fn of(&self, part: Range<usize>) -> f64 {
        (self.energy[part.end] - self.energy[part.start]).max(0.0)
    }

    /// How well a part matches the one so many samples earlier, from −1 to 1. Each side with itself, so sides that are
    /// opposite don't cancel. 0 if one of them isn't there.
    pub(super) fn alike(&self, part: Range<usize>, earlier: usize) -> f64 {
        if part.start < earlier || part.end > self.values.len() {
            return 0.0;
        }
        let before = part.start - earlier..part.end - earlier;
        let sizes = self.of(part.clone()) * self.of(before.clone());
        if sizes <= (self.silent * part.len() as f64).powi(2) {
            return 0.0;
        }
        let pairs = self.values[part].iter().zip(&self.values[before]);
        let both: f64 = pairs.map(|(a, b)| a[0] * b[0] + a[1] * b[1]).sum();
        both / sizes.sqrt()
    }
}

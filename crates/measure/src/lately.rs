//! How loud a sound that goes on has been lately, for whoever watches it while it plays.

use crate::{SILENT, UnusableRate, usable};
use ebur128::{EbuR128, Mode};
use std::collections::VecDeque;

/// So many parts are 3 seconds, and the number is another with each: five times a second.
const PARTS: usize = 15;
const PART: u32 = 200; // ms

/// Anything quieter doesn't count, in LUFS. The standard says so of each 0.4 s, and [`Meter`](crate::Meter) goes by that.
const FAINT: f64 = -70.0;

/// Measures the loudness of the last 3 seconds of a stereo sound, handed over in pieces. Their lengths never change the
/// answer. It's in LUFS, through the same filter as [`Numbers::loudness`](crate::Numbers::loudness), but every moment counts
/// the same, quiet ones too: the standard calls it short-term loudness.
///
/// ```
/// use measure::LatelyMeter;
///
/// let tone: Vec<[f32; 2]> = (0..48_000)
///     .map(|i| [0.5 * (i as f32 * 0.13).sin(); 2])
///     .collect();
/// let mut meter = LatelyMeter::new(48_000)?;
/// meter.add(&tone);
/// assert_eq!(meter.loudness(), None, "that's only a second");
/// meter.add(&tone);
/// meter.add(&tone);
/// assert_eq!(meter.loudness().unwrap().round(), -6.0);
/// # Ok::<(), measure::UnusableRate>(())
/// ```
pub struct LatelyMeter {
    standard: EbuR128,
    /// How many samples a part has, and how many the one that's being filled has so far.
    part: usize,
    filled: usize,
    /// Something in that one can be heard.
    heard: bool,
    /// The last whole ones: the energy of each through the filter, and whether something can be heard in it.
    parts: VecDeque<(f64, bool)>,
}

impl LatelyMeter {
    /// `rate` is samples a second, from 8,000 to 384,000.
    pub fn new(rate: u32) -> Result<LatelyMeter, UnusableRate> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(UnusableRate(rate));
        }
        let standard = EbuR128::new(2, rate, Mode::M);
        Ok(LatelyMeter {
            standard: standard.expect("it takes two sides at any rate allowed above"),
            part: (rate * PART / 1_000) as usize,
            filled: 0,
            heard: false,
            parts: VecDeque::with_capacity(PARTS),
        })
    }

    /// The next piece of the sound. Each item is one sample of the left and one of the right. A value that's infinite or not a
    /// number counts as 0.
    pub fn add(&mut self, mut sound: &[[f32; 2]]) {
        let mut clean = [[0.0; 2]; 512];
        while !sound.is_empty() {
            let much = sound.len().min(clean.len()).min(self.part - self.filled);
            let (now, later) = sound.split_at(much);
            sound = later;
            let clean = &mut clean[..much];
            for (clean, sample) in clean.iter_mut().zip(now) {
                *clean = sample.map(usable);
                self.heard |= clean.iter().any(|v| v.abs() > SILENT);
            }
            let added = self.standard.add_frames_f32(clean.as_flattened());
            added.expect("every sample has two sides");
            self.filled += much;
            if self.filled == self.part {
                self.ends_part();
            }
        }
    }

    fn ends_part(&mut self) {
        let loudness = self.standard.loudness_window(PART);
        let loudness = loudness.expect("the meter keeps the last 0.4 s");
        if self.parts.len() == PARTS {
            self.parts.pop_front();
        }
        // With the standard's own offset still in it, which is the same for all.
        let energy = 10_f64.powf(loudness / 10.0);
        self.parts.push_back((energy, self.heard));
        (self.filled, self.heard) = (0, false);
    }

    /// What comes next doesn't follow on from what came before, so it all begins anew.
    pub fn clear(&mut self) {
        if self.filled > 0 || !self.parts.is_empty() {
            self.standard.reset();
            self.parts.clear();
            (self.filled, self.heard) = (0, false);
        }
    }

    /// The loudness of the last 3 seconds, in LUFS, to the last whole fifth of a second. None until there are 3 whole seconds, and
    /// when they were silent or too quiet for the standard to count.
    pub fn loudness(&self) -> Option<f64> {
        if self.parts.len() < PARTS || !self.parts.iter().any(|(_, heard)| *heard) {
            return None;
        }
        let energy = self.parts.iter().map(|(energy, _)| energy).sum::<f64>();
        let loudness = 10.0 * (energy / PARTS as f64).log10();
        (loudness > FAINT).then_some(loudness)
    }
}

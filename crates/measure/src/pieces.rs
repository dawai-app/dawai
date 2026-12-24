//! Into how many separate pieces a sound falls, such as the calls of a bird, or one long one if a reverb fills the gaps.

use crate::{SILENT, UnusableRate, usable};

/// How finely it's looked at, a second.
const PARTS: u64 = 100;

/// So many parts in a row that aren't heard are a gap: 50 ms. With fewer, a very low note would fall apart between its
/// waves, and a crackle into hundreds of pieces.
const GAP: usize = 5;

/// Less than this part of the energy at the loudest isn't heard beside it: −20 dB.
const FAINT: f64 = 0.01;

/// Measures into which pieces a stereo sound falls, handed over a bit at a time. How long those are never changes the answer.
///
/// ```
/// use measure::PieceMeter;
///
/// // A tone of a fifth of a second, twice, with as much silence between them.
/// let sound: Vec<[f32; 2]> = (0..28_800)
///     .map(|i| [if i / 9_600 == 1 { 0.0 } else { (i as f32 * 0.13).sin() }; 2])
///     .collect();
/// let mut meter = PieceMeter::new(48_000)?;
/// meter.add(&sound);
/// assert_eq!(meter.finish(), [(0.0, 0.2), (0.4, 0.6)]);
/// # Ok::<(), measure::UnusableRate>(())
/// ```
pub struct PieceMeter {
    rate: u64,
    added: u64,
    /// The energy of each whole part, both sides together.
    parts: Vec<f64>,
    /// Of the one that's being filled: its energy, and how many samples it has.
    energy: f64,
    samples: u32,
}

impl PieceMeter {
    /// `rate` is samples a second, from 8,000 to 384,000.
    pub fn new(rate: u32) -> Result<PieceMeter, UnusableRate> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(UnusableRate(rate));
        }
        Ok(PieceMeter {
            rate: rate.into(),
            added: 0,
            parts: Vec::new(),
            energy: 0.0,
            samples: 0,
        })
    }

    /// The next bit of the sound. Each item is one sample of the left and one of the right. A value that's infinite or not a
    /// number counts as 0.
    pub fn add(&mut self, sound: &[[f32; 2]]) {
        for sample in sound {
            self.energy += sample
                .map(|v| f64::from(usable(v)).powi(2))
                .iter()
                .sum::<f64>();
            self.samples += 1;
            self.added += 1;
            if self.added * PARTS >= (self.parts.len() as u64 + 1) * self.rate {
                self.ends_part();
            }
        }
    }

    fn ends_part(&mut self) {
        self.parts.push(self.energy / f64::from(2 * self.samples));
        (self.energy, self.samples) = (0.0, 0);
    }

    /// Where each piece begins and ends, in seconds from the first sample, to 10 ms. None if it's silent.
    pub fn finish(mut self) -> Vec<(f64, f64)> {
        if self.samples > 0 {
            self.ends_part();
        }
        let loudest = self.parts.iter().copied().fold(0.0, f64::max);
        let least = (loudest * FAINT).max(f64::from(SILENT).powi(2));
        let mut pieces: Vec<(usize, usize)> = Vec::new();
        for (at, _) in self
            .parts
            .iter()
            .enumerate()
            .filter(|(_, part)| **part > least)
        {
            match pieces.last_mut() {
                Some((_, end)) if at - *end < GAP => *end = at + 1,
                _ => pieces.push((at, at + 1)),
            }
        }
        // The last part can be a short one.
        let all = self.added as f64 / self.rate as f64;
        let seconds = |at: usize| (at as f64 / PARTS as f64).min(all);
        let pieces = pieces.into_iter();
        pieces
            .map(|(from, to)| (seconds(from), seconds(to)))
            .collect()
    }
}

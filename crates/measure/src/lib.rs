//! Numbers about sound: loudness, balance, clashes.
//! Takes plain audio and plain notes, and knows nothing of the song.
//!
//! ```
//! use measure::Meter;
//!
//! // A second of a tone at half of full scale, the same on both sides, handed over in pieces.
//! let tone: Vec<[f32; 2]> = (0..48_000)
//!     .map(|i| [0.5 * (i as f32 * 0.13).sin(); 2])
//!     .collect();
//! let mut meter = Meter::new(48_000)?;
//! for piece in tone.chunks(512) {
//!     meter.add(piece);
//! }
//! let numbers = meter.finish();
//! assert_eq!(numbers.peak.unwrap().round(), -6.0);
//! assert_eq!(numbers.over, 0);
//! assert!(!numbers.silent);
//! # Ok::<(), measure::UnusableRate>(())
//! ```

use ebur128::{EbuR128, Mode};
use std::fmt;

/// A sound that never gets above this is silent: −60 dB.
const SILENT: f32 = 0.001;

/// What was measured about one stereo sound. 0 dB is full scale, the loudest a sound file can hold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    /// How loud it is to the ear over its whole length, in LUFS: the standard, ITU-R BS.1770.
    /// Quiet stretches are left out, as the standard says. The two sides add up, so a tone on both
    /// is 3 dB louder than on one. None when it's silent, shorter than 0.4 s, or too quiet all
    /// through for the standard to count, such as one faint click in a long silence.
    pub loudness: Option<f64>,
    /// The highest it gets on either side, in dB. It includes the tops between samples, which are
    /// there once it's played, so it can be above 0. A sound that starts or stops dead overshoots
    /// a little there, and that counts too. None when every sample is 0.
    pub peak: Option<f64>,
    /// How many samples went over 0 dB. A moment when both sides did counts once.
    pub over: u64,
    /// It never gets above −60 dB, by the same peak as above.
    pub silent: bool,
    /// Some value was infinite or not a number. Each was measured as 0, so the rest still counts.
    pub not_a_number: bool,
}

/// Measures one stereo sound, handed over in pieces. Their lengths never change the answer.
pub struct Meter {
    standard: EbuR128,
    over: u64,
    not_a_number: bool,
}

impl Meter {
    /// `rate` is samples a second, from 8,000 to 384,000.
    pub fn new(rate: u32) -> Result<Meter, UnusableRate> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(UnusableRate(rate));
        }
        // Without its histogram, which is quicker for hours of sound but up to 0.06 out.
        let standard = EbuR128::new(2, rate, Mode::I | Mode::TRUE_PEAK)
            .expect("it takes two sides at any rate allowed above");
        Ok(Meter {
            standard,
            over: 0,
            not_a_number: false,
        })
    }

    /// The next piece of the sound. Each item is one sample of the left and one of the right.
    pub fn add(&mut self, piece: &[[f32; 2]]) {
        let mut clean = [[0.0; 2]; 512];
        for piece in piece.chunks(clean.len()) {
            let clean = &mut clean[..piece.len()];
            for (clean, sample) in clean.iter_mut().zip(piece) {
                self.not_a_number |= sample.iter().any(|v| !v.is_finite());
                *clean = sample.map(usable);
                self.over += clean.iter().any(|v| v.abs() > 1.0) as u64;
            }
            self.measure(clean);
        }
    }

    /// The numbers, once the whole sound has been added.
    pub fn finish(mut self) -> Numbers {
        let loudness = self.standard.loudness_global();
        let loudness = loudness.expect("the meter was made to measure loudness");
        // The peak between samples is worked out from the samples around it, so the last few need
        // some silence after them. The loudness is read first: this mustn't make the sound longer.
        self.measure(&[[0.0; 2]; 24]);
        let side = |i| self.standard.true_peak(i);
        let peak = side(0).and_then(|left| Ok(left.max(side(1)?)));
        let peak = peak.expect("the meter was made to measure the peak of two sides");
        let silent = peak as f32 <= SILENT;
        Numbers {
            loudness: (!silent && loudness.is_finite()).then_some(loudness),
            peak: (peak > 0.0).then(|| 20.0 * peak.log10()),
            over: self.over,
            silent,
            not_a_number: self.not_a_number,
        }
    }

    fn measure(&mut self, clean: &[[f32; 2]]) {
        let added = self.standard.add_frames_f32(clean.as_flattened());
        added.expect("every sample has two sides");
    }
}

/// A value that's safe to measure. Beyond ±1e30, which is 600 dB, the sums could overflow.
fn usable(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1e30, 1e30)
    } else {
        0.0
    }
}

/// A sample rate no sound can be measured at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnusableRate(pub u32);

impl fmt::Display for UnusableRate {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "Can't measure sound with {} samples a second. It takes 8,000 to 384,000.",
            self.0
        )
    }
}

impl std::error::Error for UnusableRate {}

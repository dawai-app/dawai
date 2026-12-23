//! How much of a stretch of sound is at each frequency.

use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::{f64::consts::TAU, sync::Arc};

/// Looks at one window of stereo sound at a time.
pub(crate) struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    fade: Vec<f32>,
    values: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    energy: Vec<f64>,
}

impl Spectrum {
    pub(crate) fn new(window: usize, length: usize) -> Spectrum {
        assert!(window <= length);
        let fft = FftPlanner::new().plan_fft_forward(length);
        let fade = (0..window)
            .map(|i| (0.5 - 0.5 * (TAU * i as f64 / window as f64).cos()) as f32)
            .collect();
        Spectrum {
            values: vec![Complex::default(); length],
            scratch: vec![Complex::default(); fft.get_inplace_scratch_len()],
            energy: vec![0.0; length / 2 + 1],
            fft,
            fade,
        }
    }

    pub(crate) fn of(&mut self, window: &[[f32; 2]]) -> &[f64] {
        assert_eq!(window.len(), self.fade.len());
        // What the sides share and how they differ, as the two halves of one number. The sign of the
        // difference is settled by its first value that isn't 0, so swapping the sides changes nothing.
        let first = window.iter().map(|[l, r]| l - r).find(|d| *d != 0.0);
        let sign = if first.is_some_and(|d| d < 0.0) { -1.0 } else { 1.0 };
        for ((value, [l, r]), fade) in self.values.iter_mut().zip(window).zip(&self.fade) {
            *value = Complex::new((l + r) * fade, (l - r) * sign * fade);
        }
        self.values[window.len()..].fill(Complex::default());
        self.fft.process_with_scratch(&mut self.values, &mut self.scratch);
        let n = self.values.len();
        let power = |v: Complex<f32>| (v.re as f64).powi(2) + (v.im as f64).powi(2);
        for (i, energy) in self.energy.iter_mut().enumerate() {
            let (up, down) = (power(self.values[i]), power(self.values[(n - i) % n]));
            // Both halves of the mirror image are in here already, except at the two ends.
            let ends = if i == 0 || i == n / 2 { 0.5 } else { 1.0 };
            *energy = (up + down) * 0.5 * ends;
        }
        &self.energy
    }
}

/// Below this, in Hz, nothing is heard as a sound.
pub(crate) const LOWEST: f64 = 20.0;

/// The middle of the energy, in Hz: the average frequency, each counted by its energy, from
/// [`LOWEST`] up. `energy` is what [`Spectrum::of`] gave, for one window or several added up, and
/// `apart` is the Hz from each item to the next. None when there's nothing from there up.
pub(crate) fn brightness(energy: &[f64], apart: f64) -> Option<f64> {
    let (mut heard, mut middle) = (0.0, 0.0);
    for (i, &energy) in energy.iter().enumerate() {
        let hz = i as f64 * apart;
        if hz >= LOWEST {
            heard += energy;
            middle += energy * hz;
        }
    }
    (heard > 0.0).then(|| middle / heard)
}

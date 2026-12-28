//! How loud a sound gets, for whoever must never be startled by it.

use crate::{SILENT, UnusableRate, usable};
use ebur128::{EbuR128, Mode};

/// How often it's looked at, in a second.
const LOOKS: usize = 20;

/// The loudest 0.4 seconds of a whole stereo sound, in LUFS, through the same filter as
/// [`Numbers::loudness`](crate::Numbers::loudness). That one is of all of it, so a short burst in it can be much louder. One
/// that's over sooner is measured with silence round it. None when it's silent.
///
/// ```
/// use measure::loudest_moment;
///
/// // Three seconds of a quiet tone with half a loud one in the middle.
/// let tone = |i: usize| if i / 24_000 == 3 { 0.5 } else { 0.05 };
/// let sound: Vec<[f32; 2]> = (0..144_000)
///     .map(|i| [tone(i) * (i as f32 * 0.13).sin(); 2])
///     .collect();
/// assert_eq!(loudest_moment(48_000, &sound)?.unwrap().round(), -6.0);
/// assert_eq!(loudest_moment(48_000, &[[0.0; 2]; 9])?, None);
/// # Ok::<(), measure::UnusableRate>(())
/// ```
pub fn loudest_moment(rate: u32, sound: &[[f32; 2]]) -> Result<Option<f64>, UnusableRate> {
    if !(8_000..=384_000).contains(&rate) {
        return Err(UnusableRate(rate));
    }
    let mut all = sound.as_flattened().iter();
    if !all.any(|x| usable(*x).abs() > SILENT) {
        return Ok(None);
    }
    let standard = EbuR128::new(2, rate, Mode::M);
    let mut standard = standard.expect("it takes two sides at any rate allowed above");
    let mut most = f64::NEG_INFINITY;
    for piece in sound.chunks(rate as usize / LOOKS) {
        let clean: Vec<[f32; 2]> = piece.iter().map(|both| both.map(usable)).collect();
        let added = standard.add_frames_f32(clean.as_flattened());
        added.expect("every sample has two sides");
        let now = standard.loudness_momentary();
        most = most.max(now.expect("the meter keeps the last 0.4 s"));
    }
    Ok(most.is_finite().then_some(most))
}

//! How loud a source begins, by its `level` in dB. Agents and the window both read it here.

pub const SAW: f64 = -14.5;
pub const TONE: f64 = -16.0;
pub const FM: f64 = -17.0;
pub const PLUCK: f64 = -3.5;
pub const KICK: f64 = -6.0;
pub const METAL_NOISE: f64 = -1.6;
pub const NOISE: f64 = -10.3;
/// Of whatever plays a recording, and of a source that nobody has tuned yet.
pub const RECORDING: f64 = -9.0;

/// So much lower than on a new track, in place of another sound. Nobody has measured the old one, the song may be playing, and
/// the track can have chords or a level turned up for something quiet.
pub const LOWER_INSTEAD: f64 = 6.0;

/// Where the source `is` begins in place of another sound.
pub fn instead(is: &str) -> f64 {
    let on_a_new_track = match is {
        "saw" => SAW,
        "tone" => TONE,
        "fm" => FM,
        "pluck" => PLUCK,
        "kick" => KICK,
        "metal_noise" => METAL_NOISE,
        "noise" => NOISE,
        _ => RECORDING,
    };
    on_a_new_track - LOWER_INSTEAD
}

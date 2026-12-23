//! The limiter's peaks between samples, as the standard meter finds them. It's by itself here because a node file may
//! use nothing but the kit.
use ebur128::{EbuR128, Mode};
use kit::Try;
use nodes as _;
use std::f64::consts::TAU;

/// The same noise every time, from -1 to 1.
fn noise(t: f64) -> f64 {
    let i = (t * 48_000.0).round() as u32;
    kit::engine::mix(3, i) as f64 / u32::MAX as f64 * 2.0 - 1.0
}

/// Noise that starts eight times a second and dies away.
fn noise_bursts(t: f64) -> f32 {
    (noise(t) * (-(t % 0.125) * 40.0).exp() * 0.9) as f32
}

/// A tone near the top, whose peaks mostly fall between samples, switched on and off.
fn high_bursts(t: f64) -> f32 {
    ((t * 11_000.0 * TAU).sin() * if t * 7.0 % 1.0 < 0.3 { 0.9 } else { 0.05 }) as f32
}

/// A kick on every beat, a low note under it, and hats.
fn drum_loop(t: f64) -> f32 {
    let beat = t % 0.5;
    let kick =
        (TAU * (50.0 * beat + 6.0 * (1.0 - (-beat * 30.0).exp()))).sin() * (-beat * 7.0).exp();
    let low = (t * 43.65 * TAU).sin() * 0.4;
    let hat = noise(t) * (-(t % 0.125) * 60.0).exp() * 0.25;
    (kick * 0.9 + low + hat) as f32
}

/// The highest it gets, in dB, between its samples too.
fn peak(sound: &[f32]) -> f64 {
    let mut meter = EbuR128::new(1, 48_000, Mode::TRUE_PEAK).unwrap();
    meter.add_frames_f32(sound).unwrap();
    20.0 * meter.true_peak(0).unwrap().log10()
}

#[test]
fn never_more_than_a_tenth_of_a_db_over_between_samples_either() {
    let sounds: [(&str, fn(f64) -> f32); 3] = [
        ("noise bursts", noise_bursts),
        ("11 kHz bursts", high_bursts),
        ("a drum loop", drum_loop),
    ];
    for (name, sound) in sounds {
        for push in [0.0, 6.0, 12.0] {
            let heard = Try::node("limiter").set("push", push).wave(sound).play(8.0);
            let peak = peak(&heard.sound);
            println!("{name}, pushed {push} dB: {peak:.2} dB");
            assert!(
                peak <= -0.9,
                "{name} pushed by {push} dB gets to {peak:.2} dB, and the ceiling is -1"
            );
            assert!(
                push < 12.0 || peak > -1.5,
                "{name} only gets to {peak:.2} dB: it's turned down too far"
            );
        }
    }
}

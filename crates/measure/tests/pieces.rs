//! Sounds made here, so that the pieces they fall into are known.
use measure::*;
use std::f64::consts::TAU;

const RATE: u32 = 48_000;

fn sound(rate: u32, seconds: f64, voice: impl Fn(f64) -> f64) -> Vec<[f32; 2]> {
    let samples = 0..(seconds * f64::from(rate)).round() as usize;
    samples
        .map(|i| [voice(i as f64 / f64::from(rate)) as f32; 2])
        .collect()
}

fn pieces(rate: u32, sound: &[[f32; 2]], long: usize) -> Vec<(f64, f64)> {
    let mut meter = PieceMeter::new(rate).unwrap();
    sound.chunks(long).for_each(|some| meter.add(some));
    meter.finish()
}

/// Three tones of 0.2 s with 0.2 s between them, where it's this loud.
fn three(t: f64, between: f64) -> f64 {
    let is_tone = ((t / 0.2) as usize).is_multiple_of(2);
    0.5 * (TAU * 440.0 * t).sin() * if is_tone { 1.0 } else { between }
}

#[test]
fn three_tones_with_gaps_are_three_pieces() {
    for rate in [44_100, RATE, 96_000] {
        let all = sound(rate, 1.0, |t| three(t, 0.0));
        for long in [37, 512, 100_000] {
            let found = pieces(rate, &all, long);
            assert_eq!(
                found,
                [(0.0, 0.2), (0.4, 0.6), (0.8, 1.0)],
                "{rate}, {long}"
            );
        }
    }
}

/// A gap is 20 dB below the loudest: 0.1 of its level.
#[test]
fn a_tail_that_stays_within_20_db_joins_them() {
    let with = |between| pieces(RATE, &sound(RATE, 1.0, |t| three(t, between)), 512).len();
    assert_eq!((with(0.12), with(0.08)), (1, 3));
}

#[test]
fn only_50_ms_or_more_is_a_gap() {
    let with = |gap: f64| {
        let tone = |t: f64| 0.5 * (TAU * 440.0 * t).sin();
        let all = sound(RATE, 0.5, |t| {
            if (0.2..0.2 + gap).contains(&t) {
                0.0
            } else {
                tone(t)
            }
        });
        pieces(RATE, &all, 512).len()
    };
    assert_eq!((with(0.04), with(0.05)), (1, 2));
}

#[test]
fn a_steady_very_low_tone_is_one_piece() {
    let low = sound(RATE, 1.0, |t| 0.5 * (TAU * 25.0 * t).sin());
    assert_eq!(pieces(RATE, &low, 512), [(0.0, 1.0)]);
}

#[test]
fn it_can_be_on_one_side_and_the_silence_around_it_is_no_piece() {
    let mut all = vec![[0.0; 2]; 48_000];
    for (i, sample) in all.iter_mut().enumerate().skip(9_600).take(9_600) {
        *sample = [0.0, (i as f32 * 0.05).sin()];
    }
    assert_eq!(pieces(RATE, &all, 512), [(0.2, 0.4)]);
}

#[test]
fn silence_has_none_and_neither_has_what_is_no_number() {
    assert_eq!(pieces(RATE, &[], 512), []);
    for value in [0.0, 0.000_5, f32::NAN, f32::INFINITY] {
        assert_eq!(pieces(RATE, &[[value; 2]; 9_600], 512), [], "{value}");
    }
    assert!(PieceMeter::new(7_999).is_err());
}

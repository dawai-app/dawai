//! Sounds whose right answers are known. To see the reference tones, wanted against measured:
//! `cargo test -p measure -- --nocapture`
use measure::*;
use std::f64::consts::TAU;

type Sound = Vec<[f32; 2]>;

fn times(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// The same tone on both sides, unbroken, through steps of (dB, seconds).
fn tone(rate: u32, hz: f64, steps: &[(f64, f64)]) -> Sound {
    let levels = steps.iter().flat_map(|&(db, seconds)| {
        std::iter::repeat_n(times(db), (seconds * rate as f64).round() as usize)
    });
    levels
        .enumerate()
        .map(|(i, level)| [(level * (TAU * hz * i as f64 / rate as f64).sin()) as f32; 2])
        .collect()
}

/// Half a second at a part of the sample rate, starting `degrees` in, with 10 ms fades.
fn high_tone(rate: u32, part: f64, height: f64, degrees: f64) -> Sound {
    let (length, fade) = (rate / 2, rate as f64 / 100.0);
    (0..length)
        .map(|i| {
            let edge = (i.min(length - 1 - i) as f64 / fade).min(1.0);
            [(edge * height * (TAU * (i as f64 / part + degrees / 360.0)).sin()) as f32; 2]
        })
        .collect()
}

/// A drifting mix of tones, different on each side, going over 0 dB now and then.
fn busy(rate: u32, seconds: f64) -> Sound {
    (0..(rate as f64 * seconds) as usize)
        .map(|i| {
            let t = i as f64 / rate as f64;
            let swell = 0.6 + 0.5 * (TAU * 0.7 * t).sin();
            let left = swell * ((TAU * 97.0 * t).sin() + 0.3 * (TAU * 5_133.0 * t).sin());
            [
                left as f32,
                (0.7 * left + 0.2 * (TAU * 1_301.0 * t).cos()) as f32,
            ]
        })
        .collect()
}

fn measured_in(rate: u32, sound: &[[f32; 2]], piece: usize) -> Numbers {
    let mut meter = Meter::new(rate).unwrap();
    sound.chunks(piece).for_each(|piece| meter.add(piece));
    meter.finish()
}

fn measured(rate: u32, sound: &[[f32; 2]]) -> Numbers {
    measured_in(rate, sound, sound.len().max(1))
}

/// Cases 1 to 5 of table 1 in EBU Tech 3341 (November 2023), each allowed to be 0.1 out.
/// Each is what's played, as (dB, seconds), and the loudness it should have.
const REFERENCE_TONES: [(&[(f64, f64)], f64); 5] = [
    (&[(-23.0, 20.0)], -23.0),
    (&[(-33.0, 20.0)], -33.0),
    (&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)], -23.0),
    (
        &[
            (-72.0, 10.0),
            (-36.0, 10.0),
            (-23.0, 60.0),
            (-36.0, 10.0),
            (-72.0, 10.0),
        ],
        -23.0,
    ),
    (&[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)], -23.0),
];

fn reference_tones(rate: u32) {
    for (case, (steps, wanted)) in (1..).zip(REFERENCE_TONES) {
        let got = measured(rate, &tone(rate, 1000.0, steps)).loudness.unwrap();
        println!("EBU case {case} at {rate} Hz: should be {wanted:.1} LUFS, got {got:.3}");
        assert!((got - wanted).abs() <= 0.1);
    }
}

#[test]
fn the_ebus_reference_tones_at_48_khz() {
    reference_tones(48_000);
}

#[test]
fn the_ebus_reference_tones_at_44_1_khz() {
    reference_tones(44_100);
}

#[test]
fn a_tone_on_one_side_is_3_db_quieter_than_on_both() {
    for rate in [44_100, 48_000] {
        let both = tone(rate, 997.0, &[(0.0, 5.0)]);
        let left: Sound = both.iter().map(|s| [s[0], 0.0]).collect();
        let right: Sound = both.iter().map(|s| [0.0, s[1]]).collect();
        let [both, left, right] = [both, left, right].map(|s| measured(rate, &s));
        println!(
            "997 Hz, left only: should be -3.01 LUFS, got {:?}",
            left.loudness
        );
        assert!((left.loudness.unwrap() + 3.01).abs() < 0.02);
        assert!((both.loudness.unwrap()).abs() < 0.02);
        assert_eq!(left, right);
        assert_eq!(left.peak, both.peak);
    }
}

/// Cases 15 to 19 of the same table: how high the tone really is, and where its samples miss it.
#[test]
fn a_peak_between_samples_is_found() {
    let cases = [
        (4.0, 0.5, 0.0, -6.0),
        (4.0, 0.5, 45.0, -6.0),
        (6.0, 0.5, 60.0, -6.0),
        (8.0, 0.5, 67.5, -6.0),
        (4.0, 1.41, 45.0, 3.0),
    ];
    for rate in [44_100, 48_000] {
        for (part, height, degrees, wanted) in cases {
            let got = measured(rate, &high_tone(rate, part, height, degrees));
            let peak = got.peak.unwrap();
            println!("rate/{part} from {degrees}°: peak should be {wanted} dB, got {peak:.3}");
            assert!((wanted - 0.4..=wanted + 0.2).contains(&peak));
        }
    }
}

#[test]
fn a_peak_in_the_last_samples_is_found() {
    // Two equal samples have a top between them. It's as high at the end as in the middle.
    let mut sound = vec![[0.0; 2]; 1000];
    sound[500..502].fill([0.5; 2]);
    let middle = measured(48_000, &sound);
    let end = measured(48_000, &sound[..502]);
    assert!(middle.peak.unwrap() > -5.0);
    assert_eq!(end.peak, middle.peak);
}

#[test]
fn the_size_of_the_pieces_changes_nothing() {
    for rate in [44_100, 48_000] {
        let mut sound = busy(rate, 2.3);
        sound[30_000][1] = f32::NAN;
        let whole = measured(rate, &sound);
        assert!(whole.over > 0 && whole.loudness.is_some() && whole.not_a_number);
        for piece in [1, 32, 5_000] {
            assert_eq!(measured_in(rate, &sound, piece), whole);
        }
    }
}

#[test]
fn swapping_left_and_right_changes_nothing() {
    let sound = busy(48_000, 1.0);
    let swapped: Sound = sound.iter().map(|s| [s[1], s[0]]).collect();
    assert_eq!(measured(48_000, &swapped), measured(48_000, &sound));
}

#[test]
fn samples_over_0_db_are_counted() {
    let mut sound = vec![[0.0; 2]; 1000];
    sound[100] = [1.0, -1.0]; // At 0 dB, not over it.
    sound[200] = [1.01, 0.0];
    sound[300] = [0.0, -1.01];
    sound[400] = [2.0, -2.0]; // Both at once is one.
    assert_eq!(measured(48_000, &sound).over, 3);
}

#[test]
fn silence_has_no_loudness_and_no_peak() {
    let nothing = Numbers {
        loudness: None,
        peak: None,
        over: 0,
        silent: true,
        not_a_number: false,
    };
    assert_eq!(measured(48_000, &vec![[0.0; 2]; 96_000]), nothing);
    assert_eq!(measured(48_000, &[]), nothing);
}

#[test]
fn silent_means_never_above_minus_60_db() {
    let under = measured(48_000, &tone(48_000, 997.0, &[(-61.0, 2.0)]));
    assert!(under.silent);
    assert_eq!(under.loudness, None);
    assert!((under.peak.unwrap() + 61.0).abs() < 0.1);

    let over = measured(48_000, &tone(48_000, 997.0, &[(-59.0, 2.0)]));
    assert!(!over.silent);
    assert!((over.loudness.unwrap() + 59.0).abs() < 0.1);
}

#[test]
fn loudness_needs_0_4_seconds() {
    for rate in [44_100, 48_000] {
        let sound = tone(rate, 997.0, &[(-20.0, 0.4)]);
        let short = measured(rate, &sound[..rate as usize * 3 / 10]);
        assert_eq!(short.loudness, None);
        assert!(!short.silent);
        assert!((short.peak.unwrap() + 20.0).abs() < 0.2);

        assert_eq!(measured(rate, &sound[..sound.len() - 1]).loudness, None);
        assert!((measured(rate, &sound).loudness.unwrap() + 20.0).abs() < 0.1);
    }
}

#[test]
fn a_value_that_isnt_a_number_is_told_and_measured_as_0() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let mut sound = busy(48_000, 1.0);
        sound[20_000][0] = 0.0;
        let without = measured(48_000, &sound);
        sound[20_000][0] = bad;
        let with = measured(48_000, &sound);
        assert!(!without.not_a_number);
        assert_eq!(
            with,
            Numbers {
                not_a_number: true,
                ..without
            }
        );
    }
    let all_bad = measured(48_000, &vec![[f32::NAN; 2]; 48_000]);
    assert!(all_bad.silent && all_bad.not_a_number);
}

#[test]
fn huge_and_tiny_values_still_give_numbers() {
    for value in [f32::MAX, f32::from_bits(1)] {
        let sound: Sound = (0..48_000)
            .map(|i| [if i % 50 < 25 { value } else { -value }; 2])
            .collect();
        let got = measured(48_000, &sound);
        assert!(!got.not_a_number);
        assert!(got.peak.is_none_or(f64::is_finite));
        assert_eq!(got.loudness.is_some(), value == f32::MAX);
    }
}

#[test]
fn a_rate_it_cant_measure_is_refused() {
    for rate in [0, 7_999, 384_001] {
        assert_eq!(Meter::new(rate).err(), Some(UnusableRate(rate)));
    }
    for rate in [8_000, 96_000, 192_000, 384_000] {
        let got = measured(rate, &tone(rate, 997.0, &[(-20.0, 1.0)]));
        assert!(
            (got.loudness.unwrap() + 20.0).abs() < 0.2,
            "{rate}: {got:?}"
        );
        assert!((got.peak.unwrap() + 20.0).abs() < 0.2, "{rate}: {got:?}");
    }
}

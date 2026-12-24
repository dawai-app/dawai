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
#[ignore = "checks/full/tests-in-full runs it"]
fn the_ebus_reference_tones_at_44_1_khz_in_full() {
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
        balance: [None; 6],
        brightness: None,
        width: None,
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

/// Tones added together, each as (Hz, dB), the same on both sides.
fn tones(rate: u32, seconds: f64, parts: &[(f64, f64)]) -> Sound {
    let mut sound = vec![[0.0; 2]; (seconds * rate as f64) as usize];
    for &(hz, db) in parts {
        for (sum, sample) in sound.iter_mut().zip(tone(rate, hz, &[(db, seconds)])) {
            *sum = [sum[0] + sample[0], sum[1] + sample[1]];
        }
    }
    sound
}

/// Hiss with about the same energy at every frequency, different on each side.
fn noise(rate: u32, seconds: f64) -> Sound {
    let mut state = 0x2545_f491_u32;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state as f64 / u32::MAX as f64 - 0.5) as f32
    };
    (0..(seconds * rate as f64) as usize)
        .map(|_| [next(), next()])
        .collect()
}

const MIDDLE_OF_EACH_BAND: [f64; 6] = [40.0, 120.0, 350.0, 1_000.0, 3_500.0, 10_000.0];

/// How much of the whole the bands add up to: 1 is all of it.
fn share_in_the_bands(numbers: &Numbers) -> f64 {
    numbers
        .balance
        .iter()
        .flatten()
        .map(|db| 10f64.powf(db / 10.0))
        .sum()
}

#[test]
fn a_tone_in_the_middle_of_a_band_is_all_in_it() {
    for rate in [44_100, 48_000, 96_000] {
        for (band, hz) in MIDDLE_OF_EACH_BAND.into_iter().enumerate() {
            let got = measured(rate, &tones(rate, 2.0, &[(hz, -12.0)]));
            for (i, db) in got.balance.into_iter().enumerate() {
                let db = db.unwrap();
                assert!(
                    if i == band { db > -0.05 } else { db < -25.0 },
                    "{hz} Hz at {rate}, band {i}: {db}"
                );
            }
        }
    }
}

/// The edges as agents are told them, and not read from [`BANDS`]: moving one must fail here.
#[test]
fn a_tone_just_beside_an_edge_is_on_its_own_side_of_it() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        for (below, edge) in [60.0, 250.0, 500.0, 2_000.0, 6_000.0]
            .into_iter()
            .enumerate()
        {
            // The windows blur a tone by about 12 Hz.
            for (hz, band) in [(edge - 15.0, below), (edge + 15.0, below + 1)] {
                let got = measured(rate, &tones(rate, 2.0, &[(hz, -12.0)]));
                let db = got.balance[band].unwrap();
                assert!(db > -0.1, "{hz} Hz at {rate}, band {band}: {db}");
            }
        }
    }
}

#[test]
fn a_tone_counts_from_20_hz_up() {
    for rate in [44_100, 48_000, 96_000, 192_000] {
        // Beside an equally loud tone: 10 Hz is left out, and 28 Hz is half of the sound.
        for (hz, share) in [(10.0, 0.5), (28.0, 1.0)] {
            let got = measured(rate, &tones(rate, 3.0, &[(hz, -12.0), (1_000.0, -12.0)]));
            let bands = share_in_the_bands(&got);
            assert!((bands - share).abs() < 0.03, "{hz} Hz at {rate}: {bands}");
        }
    }
}

#[test]
fn a_hit_counts_the_same_wherever_it_falls() {
    // Two equal hits of 20 ms, one low and one high. The second moves through more than a window.
    let balance = |at: usize| {
        let mut sound = vec![[0.0; 2]; 40_000];
        for (from, hz) in [(4_000, 1_000.0), (at, 4_000.0)] {
            for (i, sample) in sound[from..from + 960].iter_mut().enumerate() {
                let t = i as f64 / 48_000.0;
                let fade = (TAU * t / 0.04).sin();
                *sample = [(0.5 * fade * (TAU * hz * t).sin()) as f32; 2];
            }
        }
        measured(48_000, &sound).balance
    };
    for at in (20_000..30_000).step_by(700) {
        let got = balance(at);
        for band in [3, 4] {
            let db = got[band].unwrap();
            assert!((db + 3.01).abs() < 0.1, "at {at}, band {band}: {db}");
        }
    }
}

#[test]
fn two_equal_tones_are_half_each() {
    let got = measured(
        48_000,
        &tones(48_000, 3.0, &[(120.0, -12.0), (3_500.0, -12.0)]),
    );
    for band in [1, 4] {
        assert!((got.balance[band].unwrap() + 3.01).abs() < 0.05, "{got:?}");
    }
    assert!((got.brightness.unwrap() - 1_810.0).abs() < 5.0, "{got:?}");
}

#[test]
fn every_part_of_a_sound_counts_the_same() {
    // One tone and then another: the first and last moments must count like the rest.
    for seconds in [0.5, 3.0] {
        let mut sound = tones(48_000, seconds, &[(120.0, -12.0)]);
        sound.extend(tones(48_000, seconds, &[(3_500.0, -12.0)]));
        let got = measured(48_000, &sound);
        for band in [1, 4] {
            assert!((got.balance[band].unwrap() + 3.01).abs() < 0.1, "{got:?}");
        }
    }
    // The same click has the same balance wherever it is.
    let click = |at: usize| {
        let mut sound = vec![[0.0; 2]; 20_000];
        sound[at] = [0.5; 2];
        measured(48_000, &sound)
    };
    let middle = click(10_000);
    for at in [0, 1, 2_047, 2_048, 19_999] {
        let got = click(at);
        for (got, wanted) in got.balance.into_iter().zip(middle.balance) {
            assert!((got.unwrap() - wanted.unwrap()).abs() < 1e-6, "{at}");
        }
    }
}

#[test]
fn the_brightness_of_one_tone_is_that_tone() {
    for rate in [44_100, 48_000] {
        for hz in MIDDLE_OF_EACH_BAND {
            let got = measured(rate, &tones(rate, 2.0, &[(hz, -12.0)]));
            let brightness = got.brightness.unwrap();
            assert!((brightness / hz - 1.0).abs() < 0.01, "{hz}: {brightness}");
        }
    }
}

#[test]
fn the_bands_add_up_to_all_but_whats_below_20_hz() {
    let got = measured(48_000, &noise(48_000, 2.0));
    assert!((share_in_the_bands(&got) - 1.0).abs() < 0.002, "{got:?}");
    // An equally loud rumble at 8 Hz holds half the energy, and no band has it.
    let got = measured(
        48_000,
        &tones(48_000, 3.0, &[(8.0, -12.0), (1_000.0, -12.0)]),
    );
    assert!((share_in_the_bands(&got) - 0.5).abs() < 0.01, "{got:?}");
    assert!((got.brightness.unwrap() - 1_000.0).abs() < 5.0, "{got:?}");
}

#[test]
fn turning_a_sound_up_changes_no_balance_brightness_or_width() {
    let sound = busy(48_000, 1.5);
    let louder: Sound = sound
        .iter()
        .map(|s| s.map(|v| v * times(12.0) as f32))
        .collect();
    let [quiet, loud] = [sound, louder].map(|s| measured(48_000, &s));
    for (quiet, loud) in quiet.balance.into_iter().zip(loud.balance) {
        assert!((quiet.unwrap() - loud.unwrap()).abs() < 0.001);
    }
    assert!((quiet.brightness.unwrap() - loud.brightness.unwrap()).abs() < 0.01);
    assert!((quiet.width.unwrap() - loud.width.unwrap()).abs() < 0.001);
}

#[test]
fn width_is_the_share_that_differs_between_the_sides() {
    let both = tone(48_000, 997.0, &[(-6.0, 1.0)]);
    let width = |side: fn([f32; 2]) -> [f32; 2]| {
        let sound: Sound = both.iter().map(|&s| side(s)).collect();
        measured(48_000, &sound).width.unwrap()
    };
    assert_eq!(width(|s| s), 0.0);
    assert!((width(|s| [s[0], 0.0]) - 50.0).abs() < 1e-9);
    assert!((width(|s| [0.0, s[1]]) - 50.0).abs() < 1e-9);
    assert!((width(|s| [s[0], -s[1]]) - 100.0).abs() < 1e-9);
    // Two sides with nothing to do with each other.
    let apart = measured(48_000, &noise(48_000, 2.0)).width.unwrap();
    assert!((apart - 50.0).abs() < 1.0, "{apart}");
}

#[test]
fn a_sound_shorter_than_a_window_is_measured() {
    // 20 ms, where a window is 170 ms.
    let got = measured(48_000, &tones(48_000, 0.02, &[(1_000.0, -12.0)]));
    assert!(got.balance[3].unwrap() > -0.1, "{got:?}");
    assert!((got.brightness.unwrap() - 1_000.0).abs() < 30.0, "{got:?}");
    assert_eq!(got.width, Some(0.0));
    // One sample is still a sound.
    let got = measured(48_000, &[[0.5, 0.0]]);
    assert!(got.brightness.is_some() && (got.width.unwrap() - 50.0).abs() < 1e-9);
}

#[test]
fn a_band_above_half_the_sample_rate_has_nothing() {
    let got = measured(8_000, &noise(8_000, 1.0));
    assert_eq!(got.balance[5], None);
    assert!(got.balance[4].is_some());
}

#[test]
fn a_very_quiet_band_beside_a_loud_one_is_still_right() {
    let mut sound = tones(48_000, 3.0, &[(120.0, -12.0)]);
    let quiet = tones(48_000, 3.0, &[(3_500.0, -92.0)]);
    let (length, fade) = (sound.len(), 12_000);
    for (i, (side, quiet)) in sound.iter_mut().zip(quiet).enumerate() {
        side[1] += quiet[1];
        // A sudden start or end would be louder than the quiet tone.
        let edge = (i.min(length - 1 - i) as f64 / fade as f64).min(1.0);
        let gain = (0.5 - 0.5 * (TAU / 2.0 * edge).cos()) as f32;
        side.iter_mut().for_each(|v| *v *= gain);
    }
    let got = measured(48_000, &sound);
    // 80 dB below, and 3 more for being on one side.
    assert!((got.balance[4].unwrap() + 83.01).abs() < 0.01, "{got:?}");
}

/// The table in the pull request: `cargo test -p measure what_four_sounds -- --nocapture`
#[test]
fn what_four_sounds_give() {
    let low = tones(48_000, 4.0, &[(55.0, -12.0)]);
    let high = tones(48_000, 4.0, &[(8_000.0, -12.0)]);
    let hiss = noise(48_000, 4.0);
    let both = tones(48_000, 4.0, &[(55.0, -12.0), (8_000.0, -12.0)]);
    println!("sound | 20–60 | 60–250 | 250–500 | 500–2k | 2k–6k | 6k+ | brightness | width");
    for (name, sound) in [
        ("55 Hz tone", low),
        ("8 kHz tone", high),
        ("noise", hiss),
        ("both tones", both),
    ] {
        let got = measured(48_000, &sound);
        let bands = got
            .balance
            .map(|db| format!("{:.1}", db.unwrap()))
            .join(" | ");
        let (brightness, width) = (got.brightness.unwrap(), got.width.unwrap());
        println!("{name} | {bands} | {brightness:.0} Hz | {width:.1} %");
    }
}

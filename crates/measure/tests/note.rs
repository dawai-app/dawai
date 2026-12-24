//! Single notes whose pitch and brightness are known.
use measure::*;
use std::f64::consts::TAU;

type Sound = Vec<[f32; 2]>;

/// A sound from what it is at each moment, in seconds, with 5 ms in and 20 ms out.
fn sound(rate: u32, seconds: f64, voice: impl Fn(f64) -> f64) -> Sound {
    (0..(seconds * rate as f64) as usize)
        .map(|i| {
            let t = i as f64 / rate as f64;
            let edge = (t / 0.005).min((seconds - t) / 0.02).min(1.0);
            [(edge * voice(t)) as f32; 2]
        })
        .collect()
}

fn sine(turns: f64) -> f64 {
    (TAU * turns).sin()
}

/// A saw up to 0.45 of the sample rate, or up to 400 harmonics. `level` turns each harmonic up or
/// down.
fn saw(rate: u32, hz: f64, level: impl Fn(f64) -> f64) -> impl Fn(f64) -> f64 {
    let harmonics = ((0.45 * rate as f64 / hz) as usize).min(400);
    let levels: Vec<f64> = (1..=harmonics)
        .map(|n| level(n as f64) / n as f64)
        .collect();
    move |t| {
        let each = levels.iter().zip(1..);
        0.3 * each
            .map(|(level, n)| level * sine(n as f64 * hz * t))
            .sum::<f64>()
    }
}

/// Hiss, as strong at every frequency.
fn hiss() -> impl FnMut() -> f64 {
    let mut state = 0x2545_f491_u32;
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        2.0 * state as f64 / u32::MAX as f64 - 1.0
    }
}

fn measured(rate: u32, sound: &[[f32; 2]]) -> Note {
    let mut meter = NoteMeter::new(rate).unwrap();
    meter.add(sound);
    meter.finish()
}

fn hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

/// How many cents what was measured is from a pitch in semitones.
fn off(got: &Note, wanted: f64) -> f64 {
    let pitch = got.pitch.unwrap_or_else(|| panic!("no pitch at {wanted}"));
    100.0 * (pitch.note as f64 - wanted) + pitch.cents
}

#[test]
fn sines_and_saws_from_c1_to_c7_are_within_5_cents() {
    let mut worst = 0f64;
    // Not only whole notes, so that what's between them is measured too.
    for (rate, step) in [(44_100, 5), (48_000, 3), (96_000, 12)] {
        for i in (0..=72).step_by(step) {
            let wanted = 24.0 + i as f64 + 0.07 * (i % 5) as f64;
            let plain = sound(rate, 0.3, |t| 0.5 * sine(hz(wanted) * t));
            let rich = sound(rate, 0.3, saw(rate, hz(wanted), |_| 1.0));
            for sound in [plain, rich] {
                let off = off(&measured(rate, &sound), wanted);
                assert!(off.abs() < 5.0, "{wanted} at {rate} Hz: {off:.2} cents off");
                worst = worst.max(off.abs());
            }
        }
    }
    println!("The furthest off is {worst:.2} cents");
}

#[test]
fn a_pitch_is_the_nearest_note_and_the_cents_from_it() {
    for (wanted, note, cents) in [(69.0, 69, 0.0), (60.4, 60, 40.0), (60.6, 61, -40.0)] {
        let got = measured(48_000, &sound(48_000, 0.5, |t| 0.5 * sine(hz(wanted) * t)));
        let pitch = got.pitch.unwrap();
        assert_eq!(pitch.note, note);
        assert!((pitch.cents - cents).abs() < 1.0, "{pitch:?}");
    }
}

#[test]
fn a_quiet_lowest_harmonic_doesnt_hide_the_pitch() {
    // 40 dB down, and then not there at all.
    for lowest in [0.01, 0.0] {
        for note in [28.0, 40.0, 52.0, 64.0] {
            let voice = saw(48_000, hz(note), |n| if n == 1.0 { lowest } else { 1.0 });
            let got = measured(48_000, &sound(48_000, 0.4, voice));
            assert!(off(&got, note).abs() < 5.0, "{note}: {got:?}");
        }
    }
}

#[test]
fn a_high_plain_tone_with_vibrato_has_its_pitch() {
    for note in [81.0, 96.0, 103.0] {
        for semitones in [0.1, 0.25] {
            // How many waves the vibrato, 11 times a second, is ahead at its most.
            let ahead = hz(note) * (2f64.powf(semitones / 12.0) - 1.0) / (TAU * 11.0);
            let voice = |t: f64| 0.5 * sine(hz(note) * t + ahead * sine(11.0 * t));
            let off = off(&measured(48_000, &sound(48_000, 0.5, voice)), note);
            assert!(
                off.abs() < 5.0,
                "{note} with {semitones}: {off:.2} cents off"
            );
        }
    }
}

#[test]
fn a_drum_or_noise_has_no_pitch() {
    let mut next = hiss();
    let noise: Sound = (0..24_000)
        .map(|_| [0; 2].map(|_| 0.3 * next() as f32))
        .collect();
    assert_eq!(measured(48_000, &noise).pitch, None);

    let mut next = hiss();
    let mut last = 0.0;
    let hat: Sound = (0..12_000)
        .map(|i| {
            let now = next() * (-(i as f64) / 2_000.0).exp();
            let high = 0.3 * (now - last);
            last = now;
            [high as f32; 2]
        })
        .collect();
    assert_eq!(measured(48_000, &hat).pitch, None);

    // A kick that slides down all the way.
    let kick = |t: f64| 0.8 * sine(50.0 * t + 8.0 * (1.0 - (-t * 12.0).exp())) * (-t * 12.0).exp();
    assert_eq!(measured(48_000, &sound(48_000, 0.4, kick)).pitch, None);
}

#[test]
fn several_notes_at_once_have_no_pitch() {
    // A second, both thirds, a fourth, a fifth, a sixth, and two chords.
    let chords: [&[f64]; 8] = [
        &[0.0, 2.0],
        &[0.0, 3.0],
        &[0.0, 4.0],
        &[0.0, 5.0],
        &[0.0, 7.0],
        &[0.0, 9.0],
        &[0.0, 4.0, 7.0],
        &[0.0, 3.0, 7.0, 10.0],
    ];
    for root in [36.0, 48.0, 60.0, 72.0] {
        for chord in chords {
            let notes = || chord.iter().map(|above| hz(root + above));
            let plain = |t: f64| notes().map(|hz| 0.2 * sine(hz * t)).sum::<f64>();
            let voices: Vec<_> = notes().map(|hz| saw(48_000, hz, |_| 0.5)).collect();
            let rich = |t: f64| voices.iter().map(|voice| voice(t)).sum::<f64>();
            for (name, sound) in [
                ("sines", sound(48_000, 0.3, plain)),
                ("saws", sound(48_000, 0.3, rich)),
            ] {
                // Tones 8 Hz apart: one that swells and fades, to the ear too.
                if (name, root, chord.len(), chord[1]) == ("sines", 36.0, 2, 2.0) {
                    continue;
                }
                let got = measured(48_000, &sound).pitch;
                assert_eq!(got, None, "{name} on {root} and {chord:?}");
            }
        }
    }
    // Two plain tones high up and close together, which are nearest to one with a vibrato.
    for root in [84.0, 96.0] {
        for above in [0.5, 1.0] {
            let two = |t: f64| 0.3 * (sine(hz(root) * t) + sine(hz(root + above) * t));
            let got = measured(48_000, &sound(48_000, 0.3, two)).pitch;
            assert_eq!(got, None, "sines on {root}, {above} apart");
        }
    }
}

#[test]
fn a_note_that_ends_early_still_has_its_pitch() {
    // 60 ms of a note, and then nothing until the second is over.
    let mut short = sound(48_000, 0.06, saw(48_000, hz(57.0), |_| 1.0));
    let alone = measured(48_000, &short);
    assert!(off(&alone, 57.0).abs() < 5.0);
    short.resize(48_000, [0.0; 2]);
    assert_eq!(measured(48_000, &short), alone);
}

#[test]
fn a_sound_too_short_to_tell_has_no_pitch() {
    let click = sound(48_000, 0.004, |t| 0.5 * sine(100.0 * t));
    let got = measured(48_000, &click);
    assert_eq!(got.pitch, None);
    assert!(got.brightness.is_some());
}

#[test]
fn a_filter_opening_and_closing_shows_as_brightness_rising_and_falling() {
    // It opens until 0.4 s, closes again until 1 s, and stays there.
    let cutoff = |t: f64| {
        let open = if t < 0.4 {
            t / 0.4
        } else {
            (1.0 - (t - 0.4) / 0.6).max(0.0)
        };
        300.0 * 16f64.powf(open)
    };
    let voice = |t: f64| {
        let harmonic = |n: f64| sine(n * 110.0 * t) / n / (1.0 + (n * 110.0 / cutoff(t)).powi(4));
        0.3 * (1..100).map(|n| harmonic(n as f64)).sum::<f64>()
    };
    let got = measured(48_000, &sound(48_000, 2.0, voice));
    let moves = got.brightness.unwrap();
    println!("{moves:?}");
    assert!((moves.top_at - 0.4).abs() < 0.03, "{moves:?}");
    assert!(moves.top > 1.5 * moves.start, "{moves:?}");
    assert!(moves.top > 1.5 * moves.settled, "{moves:?}");
    // It settles where a filter that never moved would be.
    let still = |t: f64| {
        let harmonic = |n: f64| sine(n * 110.0 * t) / n / (1.0 + (n * 110.0 / 300.0).powi(4));
        0.3 * (1..100).map(|n| harmonic(n as f64)).sum::<f64>()
    };
    let still = measured(48_000, &sound(48_000, 1.0, still))
        .brightness
        .unwrap();
    assert!(
        (moves.settled / still.settled - 1.0).abs() < 0.01,
        "{moves:?} {still:?}"
    );
    assert!(off(&got, 45.0).abs() < 5.0);
}

#[test]
fn a_plain_tone_is_as_bright_as_its_pitch_from_start_to_end() {
    for rate in [44_100, 48_000, 96_000] {
        // It stops dead, which mustn't count as brightness.
        let tone = |hz: f64| -> Sound {
            (0..rate / 2)
                .map(|i| [(0.5 * sine(hz * i as f64 / rate as f64)) as f32; 2])
                .collect()
        };
        for hz in [220.0, 1_000.0, 5_000.0] {
            let moves = measured(rate, &tone(hz)).brightness.unwrap();
            for got in [moves.start, moves.top, moves.settled] {
                assert!((got / hz - 1.0).abs() < 0.01, "{hz} at {rate}: {moves:?}");
            }
        }
    }
}

#[test]
fn the_time_of_the_top_counts_from_the_first_sample() {
    // 0.25 s of silence, a low tone for 0.3 s, a high one for 0.1 s, and the low one again.
    let voice = |t: f64| {
        0.4 * sine(
            if (0.3..0.4).contains(&t) {
                2_000.0
            } else {
                500.0
            } * t,
        )
    };
    let mut late = vec![[0.0; 2]; 12_000];
    late.extend(sound(48_000, 0.8, voice));
    let moves = measured(48_000, &late).brightness.unwrap();
    assert!((0.55..0.65).contains(&moves.top_at), "{moves:?}");
    assert!((moves.start - 500.0).abs() < 10.0 && (moves.settled - 500.0).abs() < 10.0);
}

#[test]
fn a_filter_that_stays_open_is_at_its_top_once_its_open() {
    // A tone stands in for it: up from 500 Hz to 2,000 Hz in 0.5 s. Then it wavers by 1 %, and is highest near the end.
    let mut phase = 0.0;
    let rising: Vec<[f32; 2]> = (0..96_000)
        .map(|i| {
            let t = i as f64 / 48_000.0;
            let hz = match t < 0.5 {
                true => 500.0 + 3_000.0 * t,
                false => 2_000.0 + 10.0 * (t - 0.5) + 5.0 * sine(3.0 * t),
            };
            phase += hz / 48_000.0;
            [(0.4 * sine(phase)) as f32; 2]
        })
        .collect();
    let moves = measured(48_000, &rising).brightness.unwrap();
    assert!((moves.top_at - 0.5).abs() < 0.04, "{moves:?}");
    assert!((moves.top - 2_018.0).abs() < 15.0, "{moves:?}");
}

#[test]
fn a_quiet_tail_doesnt_count_as_the_brightest() {
    // A low note, then hiss 60 dB under it.
    let mut next = hiss();
    let mut sound = sound(48_000, 0.5, |t| 0.8 * sine(110.0 * t));
    sound.extend((0..24_000).map(|_| [(0.002 * next()) as f32; 2]));
    let moves = measured(48_000, &sound).brightness.unwrap();
    assert!(moves.top < 200.0 && moves.settled < 200.0, "{moves:?}");
}

#[test]
fn silence_has_neither() {
    assert_eq!(measured(48_000, &[]), Note::default());
    assert_eq!(measured(48_000, &vec![[0.0; 2]; 48_000]), Note::default());
    // Never above −60 dB is silent, as it is for `Meter`.
    let faint = sound(48_000, 0.5, |t| 0.0009 * sine(440.0 * t));
    assert_eq!(measured(48_000, &faint), Note::default());
}

#[test]
fn the_size_of_the_pieces_changes_nothing() {
    let mut note = vec![[0.0; 2]; 777];
    note.extend(sound(44_100, 0.4, saw(44_100, 146.8, |_| 1.0)));
    note[9_000][0] = f32::NAN;
    let whole = measured(44_100, &note);
    assert!(whole.pitch.is_some() && whole.not_a_number);
    for size in [1, 37, 5_000] {
        let mut meter = NoteMeter::new(44_100).unwrap();
        note.chunks(size).for_each(|piece| meter.add(piece));
        assert_eq!(meter.finish(), whole);
    }
}

#[test]
fn neither_side_nor_level_changes_the_pitch() {
    let both = sound(48_000, 0.4, saw(48_000, hz(50.0), |_| 1.0));
    let turned = |left: f32, right: f32| -> Sound {
        both.iter().map(|s| [s[0] * left, s[1] * right]).collect()
    };
    // One side only, left and right opposite, very quiet, and far over full scale.
    for (left, right) in [
        (1.0, 0.0),
        (0.0, 1.0),
        (1.0, -1.0),
        (0.01, 0.01),
        (1e4, 1e4),
    ] {
        let got = measured(48_000, &turned(left, right));
        assert!(off(&got, 50.0).abs() < 5.0, "{left} and {right}: {got:?}");
    }
}

#[test]
fn a_value_that_isnt_a_number_is_told_and_measured_as_0() {
    let mut note = sound(48_000, 0.3, |t| 0.5 * sine(440.0 * t));
    note[5_000][1] = 0.0;
    let without = measured(48_000, &note);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        note[5_000][1] = bad;
        let with = measured(48_000, &note);
        assert_eq!(
            with,
            Note {
                not_a_number: true,
                ..without
            }
        );
    }
    let all_bad = measured(48_000, &vec![[f32::NAN; 2]; 9_000]);
    assert_eq!(
        all_bad,
        Note {
            not_a_number: true,
            ..Note::default()
        }
    );
    let huge: Sound = note
        .iter()
        .map(|s| s.map(|v| v.signum() * f32::MAX))
        .collect();
    let got = measured(48_000, &huge);
    assert!(got.brightness.unwrap().top.is_finite());
}

#[test]
fn a_rate_it_cant_measure_is_refused() {
    for rate in [0, 7_999, 384_001] {
        assert_eq!(NoteMeter::new(rate).err(), Some(UnusableRate(rate)));
    }
    for rate in [8_000, 384_000] {
        let got = measured(rate, &sound(rate, 0.3, |t| 0.5 * sine(440.0 * t)));
        assert!(off(&got, 69.0).abs() < 5.0, "{rate}: {got:?}");
    }
}

/// A second of a dull tone that's held, and then a brighter one that rings for as long.
#[test]
fn it_settles_while_its_held_and_not_as_it_fades() {
    let voice = |t: f64| {
        let hz = if t < 1.0 { 500.0 } else { 2_000.0 };
        0.5 * (-(t - 1.0).max(0.0) * 3.0).exp() * sine(hz * t)
    };
    let sound = sound(48_000, 2.0, voice);
    let settled = |held: Option<u64>| {
        let mut meter = NoteMeter::new(48_000).unwrap();
        if let Some(held) = held {
            meter = meter.held(held);
        }
        meter.add(&sound);
        meter.finish().brightness.unwrap().settled
    };
    assert!((settled(Some(48_000)) - 500.0).abs() < 10.0);
    // As before, if nobody says when it ends, or it's too short to tell.
    for held in [None, Some(2_000), Some(0)] {
        assert!((settled(held) - 2_000.0).abs() < 40.0, "{held:?}");
    }
}

/// From its loudest at 10 ms down to 12 dB below that, as an envelope falls.
#[test]
fn how_far_it_falls_and_when_its_halfway() {
    let falls = |decay: f64, level: &dyn Fn(f64) -> f64| {
        let voice = |t: f64| {
            let db = -12.0 * (1.0 - (-(t - 0.01).max(0.0) / decay).exp());
            0.5 * level(t) * 10f64.powf(db / 20.0) * sine(500.0 * t)
        };
        let mut meter = NoteMeter::new(48_000).unwrap().held(48_000);
        meter.add(&sound(48_000, 1.5, voice));
        meter.finish().falls
    };
    let quick = falls(0.05, &|_| 1.0).unwrap();
    let slow = falls(0.15, &|_| 1.0).unwrap();
    // The loudest 43 ms have their middle at about 21 ms, and by then it's already below its loudest moment.
    for (one, decay) in [(quick, 0.05f64), (slow, 0.15)] {
        let by = 12.0 * (-(0.0215 - 0.01) / decay).exp();
        assert!((one.by - by).abs() < 0.5, "{one:?}, and not {by}");
    }
    // Halfway in dB is after 0.69 of the decay.
    assert!((0.02..0.08).contains(&quick.halfway), "{quick:?}");
    assert!((0.09..0.16).contains(&slow.halfway), "{slow:?}");

    let steady = falls(1e9, &|_| 1.0).unwrap();
    assert!(steady.by.abs() < 0.2, "{steady:?}");
    // It's still getting louder when it's let go.
    assert_eq!(falls(1e9, &|t| t.min(1.0)), None);
}

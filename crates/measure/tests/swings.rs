//! Sounds whose movement is known.
use measure::*;
use std::f64::consts::TAU;

const RATE: u32 = 48_000;

type Sound = Vec<[f32; 2]>;

fn sound(seconds: f64, voice: impl Fn(f64) -> f64) -> Sound {
    (0..(seconds * f64::from(RATE)) as usize)
        .map(|i| [voice(i as f64 / f64::from(RATE)) as f32; 2])
        .collect()
}

fn hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

fn sine(turns: f64) -> f64 {
    (TAU * turns).sin()
}

/// A saw at one moment, with each harmonic turned up or down by its frequency.
fn saw(hz: f64, t: f64, level: impl Fn(f64) -> f64) -> f64 {
    // Each harmonic's sine comes from the two before it, which is far quicker than working out hundreds of them.
    let (now, turn) = (TAU * (hz * t).fract()).sin_cos();
    let (mut before, mut sine) = (0.0, now);
    let mut all = 0.0;
    for n in 1..=(18_000.0 / hz) as usize {
        let n = n as f64;
        all += level(n * hz) * sine / n;
        (before, sine) = (sine, 2.0 * turn * sine - before);
    }
    0.3 * all
}

/// `notes` in seconds, each with its pitch.
fn all_of(sound: &[[f32; 2]], notes: &[(f64, f64)]) -> Swings {
    let notes = notes.iter();
    let notes = notes.map(|(at, pitch)| ((at * f64::from(RATE)) as u64, *pitch));
    let notes: Vec<(u64, f64)> = notes.collect();
    let mut meter = SwingMeter::new(RATE, &notes).unwrap();
    meter.add(sound);
    meter.finish()
}

fn measured(sound: &[[f32; 2]], notes: &[f64]) -> Option<Swing> {
    let notes: Vec<(f64, f64)> = notes.iter().map(|&at| (at, 60.0)).collect();
    all_of(sound, &notes).moves
}

fn moves(sound: &[[f32; 2]], notes: &[f64]) -> Swing {
    let swing = measured(sound, notes).expect("a note is held long enough");
    println!("{swing:.1?}");
    swing
}

/// Within 1 dB, and None where nothing is given.
#[track_caller]
fn assert_moves(swing: &Swing, wanted: [Option<f64>; 6]) {
    let near = |(got, wanted): (&Option<f64>, &Option<f64>)| match (got, wanted) {
        (Some(got), Some(wanted)) => (got - wanted).abs() <= 1.0,
        (got, wanted) => got == wanted,
    };
    assert!(
        swing.by.iter().zip(&wanted).all(near),
        "{:.1?}, not {wanted:?}",
        swing.by
    );
}

/// Within a tenth, and even.
#[track_caller]
fn assert_every(swing: &Swing, wanted: f64) {
    let often = swing.often.expect("it comes round");
    assert!((often.every / wanted - 1.0).abs() <= 0.1, "{often:?}");
    assert!(often.even, "{often:?}");
}

const NOT: Option<f64> = None;

#[test]
fn one_saw_doesnt_move() {
    for note in [24.0, 29.0, 38.0] {
        let swing = moves(&sound(4.0, |t| saw(hz(note), t, |_| 1.0)), &[0.0]);
        for by in swing.by.into_iter().flatten() {
            assert!(by <= 0.25, "{note}: {swing:?}");
        }
        assert_eq!(swing.often, None);
    }
}

#[test]
fn two_saws_beat_against_each_other() {
    let two = |t| [-0.16, 0.16].map(|off| saw(hz(29.0 + off), t, |_| 1.0));
    let swing = moves(&sound(4.0, |t| two(t).iter().sum()), &[0.0]);
    let wanted = [19.0, 5.8, 6.2, 2.1, 0.7].map(Some);
    let [a, b, c, d, e] = wanted;
    assert_moves(&swing, [a, b, c, d, e, NOT]);
    assert_every(&swing, 1.2);
}

/// A filter that an LFO moves by an octave, once in 4 s: each harmonic above it is 24 dB an octave down.
#[test]
fn a_filter_that_opens_and_closes_moves_the_higher_ranges() {
    let filter = |t: f64| 400.0 * 2f64.powf(0.5 * sine(t / 4.0));
    let voice = |t: f64| saw(110.0, t, |hz| 1.0 / (1.0 + (hz / filter(t)).powi(4)));
    let swing = moves(&sound(8.0, voice), &[0.0]);
    let by = swing.by;
    assert!(by[1].unwrap() < 1.0 && by[3].unwrap() > 10.0, "{by:?}");
    assert_every(&swing, 4.0);
}

/// 0.04 st apart. What dies away in all isn't counted, only the beating.
#[test]
fn a_bells_beating_shows_though_it_dies_away() {
    let voice = |t: f64| {
        let two = sine(hz(73.98) * t) + sine(hz(74.02) * t);
        let others = 0.35 * (sine(hz(81.0) * t) + sine(hz(86.0) * t));
        0.2 * (two + others) * (-t / 2.0).exp()
    };
    let swing = moves(&sound(4.0, voice), &[0.0]);
    let beats = 1.0 / (hz(74.02) - hz(73.98));
    assert_moves(&swing, [NOT, NOT, NOT, swing.by[3], NOT, NOT]);
    assert!(swing.by[3].unwrap() > 8.0);
    assert_every(&swing, beats);
}

#[test]
fn a_sound_that_dies_away_or_swells_doesnt_move() {
    let swells = |t: f64| (t / 1.5).min(1.0) * (-(t - 1.5).max(0.0)).exp();
    for loud in [&|t: f64| (-t).exp(), &swells as &dyn Fn(f64) -> f64] {
        let voice = |t: f64| loud(t) * saw(hz(45.0), t, |_| 1.0);
        let swing = moves(&sound(5.0, voice), &[0.0]);
        for by in swing.by.into_iter().flatten() {
            assert!(by <= 0.3, "{swing:?}");
        }
    }
}

/// Each is steady by itself, and only the next one is louder in a range.
#[test]
fn a_tune_of_steady_notes_doesnt_move() {
    let voice = |t: f64| saw(hz([36.0, 48.0, 41.0][(t / 2.0) as usize]), t, |_| 1.0);
    let swing = moves(&sound(6.0, voice), &[0.0, 2.0, 4.0]);
    for by in swing.by.into_iter().flatten() {
        assert!(by <= 0.3, "{swing:?}");
    }
}

#[test]
fn short_notes_say_nothing() {
    let sound = sound(4.0, |t| 0.3 * sine(220.0 * t));
    let every = |apart: f64| (0..).map(move |i| f64::from(i) * apart);
    let notes = |apart| -> Vec<f64> { every(apart).take_while(|&at| at < 4.0).collect() };
    assert_eq!(measured(&sound, &notes(0.5)), None);
    assert_eq!(measured(&sound, &[]), None);
    // The last one is only as long as the sound goes on.
    assert_eq!(measured(&sound, &[3.0]), None);
    // Two at the same moment are one, and one long note among short ones is enough.
    assert!(measured(&sound, &[0.0, 0.0]).is_some());
    assert!(measured(&sound, &[0.0, 0.5, 1.0]).is_some());
}

#[test]
fn silence_and_what_isnt_a_number_move_nowhere() {
    for value in [0.0, f32::NAN] {
        let swing = moves(&vec![[value; 2]; 96_000], &[0.0]);
        assert_eq!((swing.by, swing.often), ([None; 6], None));
    }
}

#[test]
fn the_size_of_the_pieces_changes_nothing() {
    let sound = sound(3.0, |t| (0.75 + 0.25 * sine(5.0 * t)) * sine(330.0 * t));
    let whole = moves(&sound, &[0.0]);
    assert!((whole.by[2].unwrap() - 5.5).abs() < 0.5, "{whole:?}");
    assert_every(&whole, 0.2);
    for size in [32, 5_000] {
        let mut meter = SwingMeter::new(RATE, &[(0, 60.0)]).unwrap();
        sound.chunks(size).for_each(|piece| meter.add(piece));
        assert_eq!(meter.finish().moves, Some(whole), "{size}");
    }
}

#[test]
fn a_rate_it_cant_measure_is_refused() {
    assert_eq!(SwingMeter::new(7_999, &[]).err(), Some(UnusableRate(7_999)));
}

/// Saws of half a second or so, with a filter that's at this many octaves above 400 Hz at each moment.
fn tune(seconds: f64, notes: &[(f64, f64)], filter: impl Fn(f64) -> f64) -> Option<f64> {
    let voice = |t: f64| {
        let (at, note) = notes.iter().rfind(|note| note.0 <= t).unwrap();
        let cutoff = 400.0 * 2f64.powf(filter(t));
        let level = |hz: f64| 1.0 / (1.0 + (hz / cutoff).powi(4));
        (-(t - at)).exp() * saw(hz(*note), t, level)
    };
    let found = all_of(&sound(seconds, voice), notes);
    println!("{found:.2?}");
    assert_eq!(found.moves, None);
    found.brighter
}

/// Nine notes in 8 s, as often as it's said, from this far in.
fn phrase(times: usize) -> Vec<(f64, f64)> {
    let pitches = [45.0, 48.0, 52.0, 50.0, 57.0, 52.0, 48.0, 50.0, 45.0];
    let all = (0..times).flat_map(|_| pitches);
    all.enumerate()
        .map(|(i, pitch)| (i as f64 * 8.0 / 9.0, pitch))
        .collect()
}

#[test]
fn a_filter_that_opens_or_closes_is_told_apart_from_the_tune() {
    let twice = tune(16.0, &phrase(2), |t| t / 8.0).expect("it opens");
    assert!(twice > 6.0, "{twice}");
    let once = tune(8.0, &phrase(1), |t| 1.0 - t / 4.0).expect("it closes");
    assert!(once < -3.0, "{once}");
    let same: Vec<(f64, f64)> = (0..8).map(|i| (f64::from(i) / 2.0, 45.0)).collect();
    assert!(tune(4.0, &same, |t| t / 2.0).expect("it opens") > 3.0);
}

#[test]
fn what_stands_still_or_comes_back_gets_no_brighter() {
    for times in [1, 2] {
        let long = 8.0 * times as f64;
        assert_eq!(tune(long, &phrase(times), |_| 0.5), None);
        assert_eq!(tune(long, &phrase(times), |t| sine(t / 8.0)), None);
    }
}

/// Its notes get brighter too, so nothing can be said.
#[test]
fn a_tune_that_climbs_says_nothing() {
    let climbs: Vec<(f64, f64)> = (0..13)
        .map(|i| (f64::from(i) * 0.6, 36.0 + 2.0 * f64::from(i)))
        .collect();
    for filter in [|_: f64| 0.5, |t: f64| t / 4.0, |t: f64| 1.0 - t / 4.0] {
        assert_eq!(tune(7.8, &climbs, filter), None);
    }
}

#[test]
fn too_little_sound_says_nothing() {
    // Only the first of the eight parts sound.
    let voice = |t: f64| {
        if t < 4.0 {
            saw(110.0, t, |hz| (1.0 + hz * t / 4_000.0).recip())
        } else {
            0.0
        }
    };
    assert_eq!(all_of(&sound(8.0, voice), &[(0.0, 45.0)]).brighter, None);
    assert_eq!(all_of(&[], &[]), Swings::default());
}

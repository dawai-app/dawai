use super::*;
use std::f32::consts::TAU;

const RATE: u32 = 48_000;
/// A quarter of a second from one note to the next.
const APART: u64 = 12_000;

/// So many samples, with a short burst from each of these.
fn bursts(samples: usize, from: &[u64]) -> Vec<[f32; 2]> {
    let mut sound = vec![[0.0; 2]; samples];
    for &start in from {
        for (i, sample) in sound[start as usize..].iter_mut().take(2_400).enumerate() {
            let level = 0.5 * (-(i as f32) / 400.0).exp();
            *sample = [level * (i as f32 * 0.9).cos(); 2];
        }
    }
    sound
}

/// What's found when it's handed over in pieces of this many.
fn timed(sound: &[[f32; 2]], starts: &[u64], from_silence: bool, piece: usize) -> Timing {
    let long = sound.len() as u64;
    let mut meter = TimingMeter::new(RATE, starts, long, from_silence).unwrap();
    for piece in sound.chunks(piece) {
        meter.add(piece);
    }
    meter.finish()
}

fn starts() -> [u64; 4] {
    [1, 2, 3, 4].map(|note| note * APART)
}

#[test]
fn bursts_40_ms_late_are_40_ms_late_and_those_on_time_give_nothing() {
    let late = starts().map(|start| start + 1_920);
    let found = timed(&bursts(72_000, &late), &starts(), true, 512);
    assert_eq!(found.notes, 4);
    assert_eq!((found.silent, found.unclear), (vec![], 0));
    let places: Vec<usize> = found.late.iter().map(|(place, _)| *place).collect();
    assert_eq!(places, [0, 1, 2, 3]);
    for (_, by) in found.late {
        assert!((by - 0.04).abs() <= 0.001, "{by}");
    }

    let found = timed(&bursts(72_000, &starts()), &starts(), true, 512);
    assert_eq!(
        found,
        Timing {
            notes: 4,
            ..Timing::default()
        }
    );
}

#[test]
fn a_burst_that_is_left_out_is_silent() {
    let [one, _, three, four] = starts();
    let found = timed(&bursts(72_000, &[one, three, four]), &starts(), true, 512);
    assert_eq!(
        (found.silent, found.late, found.unclear),
        (vec![1], vec![], 0)
    );
}

#[test]
fn one_that_is_left_out_at_the_very_start_is_only_silent_from_silence() {
    let starts = [0, APART, 2 * APART];
    let sound = bursts(48_000, &starts[1..]);
    let found = timed(&sound, &starts, true, 512);
    assert_eq!((found.silent, found.unclear), (vec![0], 0));
    let found = timed(&sound, &starts, false, 512);
    assert_eq!((found.silent, found.unclear), (vec![], 0));
}

#[test]
fn a_note_after_where_the_sound_ends_early_isnt_counted() {
    let [one, two, ..] = starts();
    // It was to be 72,000 long, and stops before the third note.
    let mut meter = TimingMeter::new(RATE, &starts(), 72_000, true).unwrap();
    meter.ends_at(3 * APART);
    meter.add(&bursts(3 * APART as usize, &[one, two]));
    assert_eq!(
        meter.finish(),
        Timing {
            notes: 2,
            ..Timing::default()
        }
    );
}

#[test]
fn right_before_the_end_nothing_is_said_of_one_that_is_not_there() {
    let starts = [APART, 2 * APART];
    let sound = bursts(2 * APART as usize + 4_000, &starts[..1]);
    let silent = timed(&sound, &starts, true, 512).silent;
    assert_eq!(silent, Vec::<usize>::new());
}

#[test]
fn a_pad_that_swells_in_is_never_late_or_silent() {
    let sound: Vec<[f32; 2]> = (0..72_000)
        .map(|i| {
            let swell = (i as f32 - APART as f32).clamp(0.0, 24_000.0) / 24_000.0;
            [0.5 * swell * (TAU * 220.0 * i as f32 / RATE as f32).sin(); 2]
        })
        .collect();
    let found = timed(&sound, &[APART], true, 512);
    assert_eq!((found.late, found.silent), (vec![], vec![]));
}

#[test]
fn a_low_saw_that_is_held_is_never_late_or_silent() {
    let sound: Vec<[f32; 2]> = (0..72_000)
        .map(|i| [0.5 * (2.0 * (41.0 * i as f32 / RATE as f32).fract() - 1.0); 2])
        .collect();
    for from_silence in [false, true] {
        let found = timed(&sound, &[0, APART, 2 * APART, 3 * APART], from_silence, 512);
        assert_eq!(
            (found.late, found.silent),
            (vec![], vec![]),
            "{from_silence}"
        );
    }
}

#[test]
fn two_that_start_20_ms_apart_are_one() {
    let sound = bursts(48_000, &[APART]);
    let found = timed(&sound, &[APART, APART + 960], true, 512);
    assert_eq!(
        found,
        Timing {
            notes: 1,
            ..Timing::default()
        }
    );
}

#[test]
fn the_size_of_the_pieces_changes_nothing() {
    let [one, two, three, _] = starts();
    let sound = bursts(72_000, &[one + 1_920, two, three + 700]);
    let small = timed(&sound, &starts(), true, 32);
    assert_eq!(small, timed(&sound, &starts(), true, 5_000));
    assert_eq!(small, timed(&sound, &starts(), true, sound.len()));
    assert_eq!(small.silent, [3]);
}

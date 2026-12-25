use super::Course;
use super::*;
use time::*;

fn map(bpm: f64) -> TimeMap {
    let signature = SignatureChange {
        at: Ticks(0),
        top: 7,
        bottom: 8,
    };
    let tempo = |at, bpm, glides| TempoChange {
        at: Ticks(at),
        bpm,
        glides,
    };
    let tempos = [tempo(0, bpm, true), tempo(50_000, bpm / 1.7, false)];
    TimeMap::new(&[signature], &tempos).unwrap()
}

fn round(at: i64, from: i64, to: i64) -> Start {
    Start {
        at: Ticks(at),
        round: Some((Ticks(from), Ticks(to))),
    }
}

/// Each tick that's played, and how many samples had been played when it was.
fn played(course: &Course, time: &TimeMap, blocks: std::ops::Range<i64>) -> Vec<(i64, i64)> {
    let mut all = vec![];
    for first in blocks.map(|block| block * BLOCK as i64) {
        let place = course.block(first, time);
        for s in place.stretches() {
            for tick in s.ticks.0.0..s.ticks.1.0 {
                let on = s.sample_of(Ticks(tick), Tempos::Song(time), course.of.rate());
                all.push((tick, first + on as i64));
            }
        }
    }
    all
}

#[test]
fn every_tick_of_every_time_round_is_played_once_and_in_its_place() {
    for (bpm, rate) in [
        (400.0, 8_000.0),
        (133.7, 44_100.0),
        (97.31, 48_000.0),
        (61.803, 96_000.0),
    ] {
        let time = map(bpm);
        let seconds = |tick| time.seconds(Ticks(tick)).0;
        for (from, to) in [(3_333, 3_600), (49_000, 50_111), (9_000_007, 9_000_969)] {
            let at = from - 101;
            let course = Course::new(round(at, from, to), &time, rate).unwrap();
            let long = seconds(to) - seconds(from);
            let first = (at..to).map(|tick| (tick, 0));
            let more = (1..).flat_map(|times| (from..to).map(move |tick| (tick, times)));
            let mut wanted = first.chain(more);
            for (tick, sample) in played(&course, &time, 0..20_000) {
                let (want, times) = wanted.next().unwrap();
                assert_eq!(tick, want, "at {bpm}, {from} to {to}");
                let should = seconds(tick) - seconds(at) + times as f64 * long;
                let out = sample as f64 - should * rate;
                assert!(out.abs() <= 1.5, "tick {tick} was {out} samples out");
            }
            assert!(wanted.next().unwrap().1 > 1, "it never went round");
        }
    }
}

#[test]
fn a_loop_is_as_exact_after_ten_hours_as_at_the_start() {
    let time = map(133.7);
    let (from, to) = (9_000_007, 9_000_969);
    let course = Course::new(round(from, from, to), &time, 44_100.0).unwrap();
    let samples = |a, b| (time.seconds(Ticks(b)).0 - time.seconds(Ticks(a)).0) * 44_100.0;
    let long = samples(from, to);
    let late = 10 * 3600 * 44_100 / BLOCK as i64;
    let heard = played(&course, &time, late..late + 20_000);
    assert!(heard.len() > 5_000);
    for (tick, sample) in heard {
        let times = (sample as f64 - samples(from, tick)) / long;
        let out = (times - times.round()) * long;
        assert!(out.abs() <= 1.5, "tick {tick} was {out} samples out");
    }
}

#[test]
fn a_jump_inside_a_block_is_seen_from_the_start_of_that_block() {
    let time = map(120.0);
    let course = Course::new(round(96_000, 96_000, 96_960), &time, 48_000.0).unwrap();
    let long = time.seconds(Ticks(96_960)).0 - time.seconds(Ticks(96_000)).0;
    let first = (long * 48_000.0).round() as i64 - 10; // a block that goes back on its sample 10
    let place = course.block(first, &time);
    assert!(place.jumped);
    assert!(!course.block(first - 32, &time).jumped && !course.block(first + 32, &time).jumped);
    // Beat 100 is at sample 10, to within the half sample each time round may be out.
    assert!((place.beat + 10.0 * place.each - 100.0).abs() <= place.each * 0.51);
    assert_eq!(place.stretches()[1].first, 10);
    let after = course.block(first + 32, &time);
    assert!((after.beat - place.beat - 32.0 * place.each).abs() < 1e-9);
}

#[test]
fn before_the_start_nothing_falls_in_a_block() {
    let time = map(120.0);
    let course = Course::new(Start::at(Ticks(960)), &time, 48_000.0).unwrap();
    let before = course.block(-64, &time);
    assert!(before.stretches().is_empty() && !before.jumped);
    let across = course.block(-20, &time);
    assert!(across.jumped);
    assert_eq!(across.stretches()[0].first, 20);
    assert_eq!(across.stretches()[0].ticks.0, Ticks(960));
}

#[test]
fn a_loop_shorter_than_a_block_is_refused() {
    assert!(Course::new(round(0, 0, 1), &map(120.0), 48_000.0).is_err());
}

#[test]
fn every_tick_that_was_played_is_found_again_from_any_later_time_round() {
    let (was, now) = (map(120.0), map(97.0));
    for at in [20, 120] {
        let first = Course::new(round(at, 100, 300), &was, 48_000.0).unwrap();
        let back = first.of.pass(0).ends;
        let again = first.of.pass(back).ends;
        // A new tempo comes in the first time round, and all around where it goes back.
        for cut in [1_000, back - 3, back, back + 1, again - 1, again] {
            let next = Course {
                of: first.of.go_on(cut, &was, &now),
                goes_on: true,
                ..first
            };
            // What's played, by the song's ticks and by the running ones.
            let mut played: Vec<(i64, i64)> = vec![];
            let mut go = |course: &Course, time: &TimeMap, from: i64, blocks: i64| {
                for block in 0..blocks {
                    let place = course.block(from + block * BLOCK as i64, time);
                    for s in place.stretches().iter().filter(|s| s.ticks.0 < s.ticks.1) {
                        for (tick, running) in &played {
                            let found = running - s.running_at(Ticks(*running));
                            assert_eq!(found, *tick, "from {at}, cut on {cut}");
                        }
                        played.push((s.ticks.0.0, s.ticks.0.0 + s.running));
                    }
                }
            };
            go(&first, &was, 0, cut / BLOCK as i64);
            go(&next, &now, cut, 700);
        }
    }
}

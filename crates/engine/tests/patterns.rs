//! Curves that go round in a stretch of the song, as a clip's do.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};
const HOLD: Then = Then::Hold;
const LINE: Then = Then::Line;

/// What a probe is set to at each sample, at 120 beats a minute: 25 samples to a tick.
fn set_from(is: &str, x: Set, start: Start, samples: usize) -> Vec<f32> {
    let mut w = Write::default();
    let probe = w.node(is, &[("x", x)]);
    let heard = w.hear(tempo(120.0), probe, start, samples);
    heard.into_iter().map(|x| x[0]).collect()
}

fn set(x: Set, samples: usize) -> Vec<f32> {
    set_from("test_semitones", x, START, samples)
}

fn most(heard: &[f32]) -> f32 {
    let steps = heard.windows(2).map(|w| (w[1] - w[0]).abs());
    steps.fold(0.0, f32::max)
}

/// How far a slide to a change reaches back: 5 ms, a third for its soft ends, and up to a block.
const BEFORE: usize = 300;

#[test]
fn it_sounds_as_if_it_were_written_out() {
    // From beat 2 to 5.5, a line from 0 to 24 in each beat, beginning half a beat in. Then back to 10.
    let line = [(0, 0.0), (960, 24.0)];
    let round = around(10.0, LINE, &[(1_920, Some(5_280), 960, 480, &line)]);
    // Written out, each line ends a tick before the next begins, because two points can't share a place.
    let end = 24.0 * 959.0 / 960.0;
    let mut points = vec![(0, 10.0, HOLD), (1_920, 12.0, LINE)];
    for began in [2_400, 3_360, 4_320] {
        points.extend([(began - 1, end, HOLD), (began, 0.0, LINE)]);
    }
    points.extend([(5_279, end, HOLD), (5_280, 10.0, HOLD)]);
    let points = points.into_iter().map(|(at, value, then)| Point {
        at: Ticks(at),
        value,
        then,
    });
    let written = Set::Curve(Curve {
        points: points.collect(),
        patterns: vec![],
    });
    let (heard, want) = (set(round, 160_000), set(written, 160_000));
    for (i, (x, want)) in heard.iter().zip(&want).enumerate() {
        assert!((x - want).abs() < 0.06, "at sample {i}: {x}, not {want}");
    }
    assert!(heard[60_000 - BEFORE] > 22.0 && heard[60_000] < 1.0);
    assert_eq!(heard[140_000], 10.0);
}

#[test]
fn its_start_its_end_and_each_time_round_arrive_on_their_beat() {
    // Silent for the second half of each round, and before and after it.
    let points = [(0, 0.0), (480, -60.0)];
    // At many places in a block: a tick is 25 samples.
    for from in 960..992 {
        let level = around(-60.0, HOLD, &[(from, Some(from + 2_880), 960, 0, &points)]);
        let kicks = [from, from + 480, from + 960, from + 1_920, from + 2_880];
        let hear = |level| {
            let mut w = Write::default();
            let kick = w.node("test_kick", &[("hit", changes(kicks))]);
            let out = w.node("level", &[("level", level)]);
            w.chain(&[kick, out]);
            w.hear(tempo(120.0), out, START, 110_000)
        };
        let (whole, heard) = (hear(Set::Still(0.0)), hear(level));
        for (beat, sounds) in kicks.into_iter().zip([true, false, true, true, false]) {
            let first = beat as usize * 25;
            assert!(whole[first][0].abs() > 0.5, "there's no kick to hear");
            let part = first..first + 480 * 25 - BEFORE;
            if sounds {
                assert!(heard[part.clone()] == whole[part], "{from}: {beat}");
            } else {
                assert!(heard[part].iter().all(|x| *x == [0.0; 2]), "{from}: {beat}");
            }
        }
    }
}

#[test]
fn it_steps_without_a_click() {
    let points = [(0, 0.0), (480, -60.0)];
    let level = around(-60.0, HOLD, &[(960, None, 960, 0, &points)]);
    let heard = set_from("test_level", level, START, 150_000);
    assert_eq!((heard[24_000], heard[24_000 - BEFORE]), (1.0, 0.0));
    assert!(
        most(&heard) < 1.02 / 240.0,
        "it went {} at once",
        most(&heard)
    );
}

#[test]
fn a_round_shorter_than_a_block_is_fine() {
    // A round of 1 tick is 25 samples, and a block is 32.
    let short = |round| {
        around(
            5.0,
            HOLD,
            &[(960, Some(1_920), round, 0, &[(0, 1.0), (1, 9.0)])],
        )
    };
    let heard = set(short(1), 60_000);
    assert!(heard[24_000..48_000 - BEFORE].iter().all(|x| *x == 1.0));
    assert!(heard[48_000..].iter().all(|x| *x == 5.0));
    let heard = set(short(2), 60_000);
    assert!(heard.iter().all(|x| (1.0..=9.0).contains(x)));
    assert!(heard[48_000..].iter().all(|x| *x == 5.0));
    // A switch that's on and off again for a tick each. It changes at most once in a block.
    for round in [1, 2, 3] {
        let on = around(
            0.0,
            HOLD,
            &[(960, Some(1_920), round, 0, &[(0, 1.0), (1, 0.0)])],
        );
        let mut w = Write::default();
        let probe = w.node("test_fade", &[("on", on)]);
        let heard = w.hear(tempo(120.0), probe, START, 60_000);
        let (before, rest) = heard.split_at(24_000);
        assert!(before.iter().all(|x| x[1] == 0.0));
        let (during, after) = rest.split_at(24_000);
        let on = during.iter().filter(|x| x[1] == 1.0).count();
        match round {
            1 => assert_eq!(on, 24_000),
            _ => assert!(on > 2_000 && on < 22_000, "{on}"),
        }
        assert!(after.iter().all(|x| *x == [0.0; 2]), "{round}");
        assert!(heard.iter().all(|x| (0.0..=1.0).contains(&x[0])));
    }
}

#[test]
fn a_cut_in_the_middle_of_a_line_cannot_be_heard() {
    let line = [(0, 0.0), (700, 30.0), (960, 5.0)];
    let whole = around(3.0, LINE, &[(960, Some(4_800), 960, 100, &line)]);
    for cut in [1_300, 1_301, 1_317, 1_820, 2_500] {
        let two = around(
            3.0,
            LINE,
            &[
                (960, Some(cut), 960, 100, &line),
                (cut, Some(4_800), 960, 100 + cut - 960, &line),
            ],
        );
        assert!(set(two, 130_000) == set(whole.clone(), 130_000), "at {cut}");
    }
}

#[test]
fn a_line_to_a_point_past_the_end_is_cut_off_there() {
    // It would get to 40 at beat 2, but goes back at beat 1.
    let line = [(0, 0.0), (1_920, 40.0)];
    let heard = set(around(0.0, LINE, &[(0, None, 960, 0, &line)]), 96_000);
    for beat in 0..4 {
        near(heard[beat * 24_000 + 12_000], 10.0, 0.05);
        near(heard[beat * 24_000 + 24_000 - BEFORE], 19.75, 0.05);
    }
}

#[test]
fn it_can_be_started_partway_and_gone_round() {
    let line = [(0, 0.0), (960, 24.0)];
    let long = around(10.0, LINE, &[(960, Some(6_720), 960, 480, &line)]);
    let all = set(long.clone(), 200_000);
    for at in [1_500, 2_880, 6_719, 6_720] {
        let part = set_from("test_semitones", long.clone(), Start::at(Ticks(at)), 20_000);
        let from = at as usize * 25;
        // A slide that was already on its way when it starts here has less time.
        for (i, (x, want)) in part.iter().zip(&all[from..]).enumerate().skip(BEFORE) {
            assert!((x - want).abs() < 0.05, "{at}: {x}, not {want} at {i}");
        }
    }
    // The song goes round from beat 4.5 to 2.5: both are at the start of a round, so nothing is late for the other.
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(2_400), Ticks(4_320))),
    };
    let heard = set_from("test_semitones", long, round, 250_000);
    for i in 0..48_000 - BEFORE {
        let (x, want) = (heard[4_320 * 25 + i], all[2_400 * 25 + i]);
        assert!((x - want).abs() < 0.05, "{x}, not {want} at {i}");
    }
}

#[test]
fn going_round_to_a_step_that_was_already_taken_is_no_step() {
    // It's 12 from beat 2 on, and the song goes round from beat 4 to right there.
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(1_920), Ticks(3_840))),
    };
    let points = around(0.0, HOLD, &[(1_920, None, 9_600, 0, &[(0, 12.0)])]);
    let heard = set_from("test_semitones", points, round, 200_000);
    assert!(heard[1_920 * 25 + BEFORE..].iter().all(|x| *x == 12.0));
}

#[test]
fn it_is_as_exact_after_ten_million_beats() {
    let points = [(0, 1.0), (480, 2.0)];
    let set = around(0.0, HOLD, &[(0, None, 960, 0, &points)]);
    let far = Start::at(Ticks(9_600_000_000));
    let heard = set_from(
        "test_count",
        around(3.0, HOLD, &[(0, None, 960, 0, &points)]),
        far,
        24_000,
    );
    assert!(heard[..11_999].iter().all(|x| *x == 1.0));
    assert!(heard[12_001..23_999].iter().all(|x| *x == 2.0));
    let heard = set_from("test_semitones", set, far, 24_000);
    assert_eq!((heard[6_000], heard[18_000]), (1.0, 2.0));
}

#[test]
fn a_box_has_room_for_the_most_voices_a_pattern_ever_asks_for() {
    // One voice, but for a pattern that asks for forty.
    let voices = around(1.0, HOLD, &[(960, None, 960, 0, &[(0, 40.0)])]);
    let forty = once((0..40).map(|i| note(1_920, 400, 40 + i, 127)));
    let heard = play(
        &[("voices", voices)],
        &[("test_ping", &[])],
        forty,
        START,
        60_000,
    );
    assert_eq!(heard[48_000 + 10][0], 40.0);
}

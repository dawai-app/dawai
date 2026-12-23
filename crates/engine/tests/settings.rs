//! What a setting ends up as: what sets it, what's added, and how it gets from one value to the next.
mod common;
use common::*;
use engine::*;
use kit::Try;
use std::f64::consts::TAU;
use time::*;

/// Plays a plan from the start at 120 beats a minute. What a probe was set to, at each sample.
fn set(w: Write, probe: NodeId, samples: usize) -> Vec<f32> {
    set_at(120.0, w, probe, samples)
}

fn set_at(bpm: f64, w: Write, probe: NodeId, samples: usize) -> Vec<f32> {
    let heard = w.hear(tempo(bpm), probe, Start::at(Ticks(0)), samples);
    heard.into_iter().map(|x| x[0]).collect()
}

#[test]
fn cables_add_to_a_setting_in_the_way_its_unit_says() {
    let sqrt = 2f32.sqrt();
    // What it's set to, what two controls at a half would move it by, and what comes out.
    for (is, x, by, want) in [
        ("test_hz", 800.0, [7.0, 5.0], 800.0 * sqrt),
        ("test_hz_fast", 800.0, [7.0, 5.0], 800.0 * sqrt),
        ("test_hz", 15_000.0, [48.0, 0.0], 20_000.0), // it stays in range
        ("test_semitones", -3.0, [7.0, 5.0], 3.0),
        ("test_db", -12.0, [6.0, 6.0], -6.0),
        ("test_level", -20.0, [10.0, 10.0], 10f32.powf(-0.5)), // it gets a multiplier
        ("test_level", -20.0, [-90.0, 0.0], 0.0),              // and off is silent
        ("test_percent", 35.0, [20.0, 10.0], 50.0),
        ("test_ms", 120.0, [2.0, 1.0], 120.0 * sqrt),
        ("test_ms", 120.0, [0.5, 0.5], 60.0),
        ("test_beats", 1.0, [4.0, 1.0], 2.0),
        ("test_ratio", 4.0, [2.0, 2.0], 8.0),
        ("test_count", 3.0, [2.0, 0.8], 4.0), // whole steps
    ] {
        let mut w = Write::default();
        let half = w.node("macro", &[("value", Set::Still(50.0))]);
        let probe = w.node(is, &[("x", Set::Still(x))]);
        for by in by {
            w.cable(half, probe, Goes::Setting("x", by));
        }
        for x in set(w, probe, 200) {
            near(x, want, want.abs() * 1e-5);
        }
    }
}

#[test]
fn a_line_follows_the_scale_and_is_on_time() {
    let points = [(480, 100.0), (4_320, 6_400.0)]; // from beat 0.5 to 4.5
    for bpm in [97.31, 120.0, 174.03] {
        let mut w = Write::default();
        let probe = w.node("test_hz", &[("x", curve(&points, Then::Line))]);
        let samples = (5.0 * 60.0 / bpm * RATE as f64) as usize;
        for (i, x) in set_at(bpm, w, probe, samples).into_iter().enumerate() {
            let beat = i as f64 / RATE as f64 * bpm / 60.0;
            let part = ((beat - 0.5) / 4.0).clamp(0.0, 1.0);
            let want = 100.0 * 64f64.powf(part) as f32;
            // Each block gets a straight line, so its two corners are rounded.
            near(x, want, want * 0.002);
        }
    }
}

#[test]
fn it_begins_at_its_value_wherever_the_song_starts() {
    let starts = [
        (0, 100.0, 100.0),
        (960, 100.0, 100.0),
        (1_920, 400.0, 100.0),
        (2_880, 1_600.0, 1_600.0),
        (9_999, 1_600.0, 1_600.0),
    ];
    for (start, line, hold) in starts {
        for (then, want) in [(Then::Line, line), (Then::Hold, hold)] {
            let mut w = Write::default();
            let points = [(960, 100.0), (2_880, 1_600.0)];
            let probe = w.node("test_hz", &[("x", curve(&points, then))]);
            let heard = w.hear(tempo(120.0), probe, Start::at(Ticks(start)), 32);
            near(heard[0][0], want, want * 1e-3);
        }
    }
}

/// Changes from one value to the other in the middle of a block: tick 961 is sample 24,025.
fn step(is: &str, from: f32, to: f32) -> Vec<f32> {
    let mut w = Write::default();
    let points = [(0, from), (961, to)];
    let probe = w.node(is, &[("x", curve(&points, Then::Hold))]);
    set(w, probe, 48_000)
}

#[test]
fn a_step_slides_so_that_it_does_not_click() {
    let heard = step("test_semitones", -20.0, 20.0);
    assert!(heard[..24_025 - 32].iter().all(|x| *x == -20.0));
    assert!(heard[24_025 + 32..].iter().all(|x| *x == 20.0));
    let steps = heard.windows(2).map(|w| (w[1] - w[0]).abs());
    near(steps.fold(0.0, f32::max), 40.0 / 32.0, 1e-4); // a cut would be 40
}

#[test]
fn what_is_only_ever_whole_never_goes_through_what_is_between() {
    for (is, from, to) in [("test_count", 2.0, 9.0), ("test_note", 40.0, 90.0)] {
        let heard = step(is, from, to);
        assert!(heard.iter().all(|x| [from, to].contains(x)));
        assert_eq!((heard[0], heard[47_999]), (from, to));
    }
}

#[test]
fn two_changes_of_a_switch_in_one_block_end_where_the_second_says() {
    let mut w = Write::default();
    let points = [(0, 0.0), (961, 1.0), (962, 0.0), (1_500, 1.0)];
    let click = w.node("test_click", &[("hit", curve(&points, Then::Hold))]);
    let sound = w.hear(tempo(400.0), click, Start::at(Ticks(0)), 48_000); // a tick is 7.5 samples
    assert_eq!(clicks(&sound), [11_250]);
}

fn tone(i: usize) -> f64 {
    (i as f64 * 440.0 / 48_000.0 * TAU).sin()
}

#[test]
fn a_sound_moves_a_fast_setting_at_every_sample() {
    // Straight from the sound, and through a fast control.
    for through_a_control in [false, true] {
        let mut w = Write::default();
        let mut mover = w.node("test_tone", &[]);
        if through_a_control {
            let follow = w.node("test_follow_fast", &[]);
            w.chain(&[mover, follow]);
            mover = follow;
        }
        let probe = w.node("test_hz_fast", &[]);
        w.cable(mover, probe, Goes::Setting("x", 7.0));
        for (i, x) in set(w, probe, 5_000).into_iter().enumerate() {
            let want = 800.0 * 2f64.powf(tone(i) * 7.0 / 12.0) as f32;
            near(x, want, want * 1e-4);
        }
    }
}

#[test]
fn a_curve_under_a_sound_slides_and_does_not_go_in_stairs() {
    let mut w = Write::default();
    let sine = w.node("test_tone", &[]);
    let up = curve(&[(0, 100.0), (1_920, 6_400.0)], Then::Line);
    let probe = w.node("test_hz_fast", &[("x", up)]);
    w.cable(sine, probe, Goes::Setting("x", 1e-4)); // too little to notice
    for (i, x) in set(w, probe, 48_000).into_iter().enumerate().skip(32) {
        let want = 100.0 * 64f64.powf(i as f64 / 48_000.0) as f32;
        near(x, want, want * 5e-4);
    }
}

#[test]
fn a_sound_moves_a_setting_by_the_middle_of_its_two_sides() {
    for late in ["in", "test_late"] {
        let mut w = Write::default();
        let sides = w.node("test_sides", &[]); // n on the left and -3n on the right
        let late = w.node(late, &[]);
        let probe = w.node("test_hz_fast", &[]);
        w.chain(&[late, probe]);
        w.cable(sides, probe, Goes::Setting("x", 0.01));
        for (i, x) in set(w, probe, 1_000).into_iter().enumerate() {
            let want = 800.0 * 2f32.powf(-0.01 * (i + 1) as f32 / 12.0);
            near(x, want, want * 1e-4);
        }
    }
}

#[test]
fn a_control_that_waits_was_there_before_the_song_began() {
    // It's an octave up all the time. Were it nothing before the start, the first few ms would be lower.
    for follow in ["test_follow", "test_follow_fast"] {
        let mut w = Write::default();
        let twelve = w.node("test_semitones", &[("x", Set::Still(12.0))]);
        let follow = w.node(follow, &[]);
        let late = w.node("test_later", &[]);
        let probe = w.node("test_hz_fast", &[("x", Set::Still(100.0))]);
        w.chain(&[twelve, follow]);
        w.chain(&[late, probe]);
        w.cable(follow, probe, Goes::Setting("x", 1.0));
        for x in set(w, probe, 2_000) {
            near(x, 200.0, 0.01);
        }
    }
}

#[test]
fn a_fast_control_moves_any_other_setting_once_a_block() {
    let mut w = Write::default();
    let sine = w.node("test_tone", &[]);
    let follow = w.node("test_follow_fast", &[]);
    let probe = w.node("test_hz", &[]);
    w.chain(&[sine, follow]);
    w.cable(follow, probe, Goes::Setting("x", 7.0));
    let heard = set(w, probe, 4_992);
    for i in (31..heard.len()).step_by(32) {
        let want = 800.0 * 2f64.powf(tone(i) * 7.0 / 12.0) as f32;
        near(heard[i], want, want * 1e-4);
    }
}

#[test]
fn a_macro_moves_a_macro_that_moves_an_lfo() {
    let mut w = Write::default();
    // Written against the order they run in.
    let probe = w.node("test_semitones", &[]);
    let square = [("depth", Set::Still(0.0)), ("shape", Set::Still(3.0))];
    let lfo = w.node("lfo", &square);
    let dirt = w.node("macro", &[("value", Set::Still(10.0))]);
    let energy = w.node("macro", &[("value", Set::Still(80.0))]);
    w.cable(energy, dirt, Goes::Setting("value", 50.0));
    w.cable(dirt, lfo, Goes::Setting("depth", 100.0));
    w.cable(lfo, probe, Goes::Setting("x", 12.0));
    // 10 % and 80 % of 50 % is a half, and the square is at its top.
    for x in set(w, probe, 1_000) {
        near(x, 6.0, 1e-4);
    }
}

#[test]
fn a_node_does_what_it_does_on_its_own_in_try() {
    let lfo = Try::node("lfo").set("cycle", 1.7).bpm(97.31);
    let alone = lfo.play(40.0).control;
    let mut w = Write::default();
    let lfo = w.node("lfo", &[("cycle", Set::Still(1.7))]);
    let probe = w.node("test_semitones", &[]);
    w.cable(lfo, probe, Goes::Setting("x", 1.0));
    let heard = set_at(97.31, w, probe, alone.len());
    for i in (31..alone.len()).step_by(32) {
        near(heard[i], alone[i], 1e-5);
    }
}

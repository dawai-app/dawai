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

#[test]
fn starting_right_on_a_step_begins_at_its_value_when_a_sound_moves_it_too() {
    let mut w = Write::default();
    let points = [(0, 100.0), (960, 1_600.0)];
    let probe = w.node("test_hz_fast", &[("x", curve(&points, Then::Hold))]);
    let sine = w.node("test_tone", &[]);
    w.cable(sine, probe, Goes::Setting("x", 1e-6)); // too little to notice
    for x in w.hear(tempo(120.0), probe, Start::at(Ticks(960)), 320) {
        near(x[0], 1_600.0, 0.01);
    }
}

/// Changes from one value to the other in the middle of a block: tick 961 is sample 24,025.
fn step(is: &str, from: f32, to: f32) -> Vec<f32> {
    let mut w = Write::default();
    let points = [(0, from), (961, to)];
    let probe = w.node(is, &[("x", curve(&points, Then::Hold))]);
    set(w, probe, 48_000)
}

/// The furthest it goes in one sample.
fn most(heard: &[f32]) -> f32 {
    let steps = heard.windows(2).map(|w| (w[1] - w[0]).abs());
    steps.fold(0.0, f32::max)
}

/// A step is there by the start of the block it falls in. It takes 5 ms and a third for its soft ends.
const BLOCK_OF_STEP: usize = 24_000;
const BEGINS: usize = BLOCK_OF_STEP - 256;

#[test]
fn a_step_slides_for_5_ms_and_arrives_on_its_beat() {
    for (is, from, end, gets) in [
        ("test_semitones", -20.0, 20.0, [-20.0, 20.0]),
        ("test_percent", 80.0, 10.0, [80.0, 10.0]),
        ("test_level", 0.0, -60.0, [1.0, 0.0]), // to real silence, and evenly in what it multiplies by
        ("test_level", -60.0, 0.0, [0.0, 1.0]),
        ("test_hz", 100.0, 6_400.0, [100.0, 6_400.0]),
        ("test_hz_fast", 100.0, 6_400.0, [100.0, 6_400.0]),
    ] {
        for a_sound_moves_it_too in [false, true] {
            if a_sound_moves_it_too && is != "test_hz_fast" {
                continue; // only this one takes it at every sample
            }
            let mut w = Write::default();
            let points = [(0, from), (961, end)];
            let probe = w.node(is, &[("x", curve(&points, Then::Hold))]);
            if a_sound_moves_it_too {
                let sine = w.node("test_tone", &[]);
                w.cable(sine, probe, Goes::Setting("x", 1e-6)); // too little to notice
            }
            let heard = set(w, probe, 48_000);
            let [from, end] = gets;
            let is_at = |x: f32, at: f32| (x - at).abs() <= at.abs() * 1e-6;
            assert!(heard[..BEGINS].iter().all(|x| is_at(*x, from)), "{is}");
            assert!(
                heard[BLOCK_OF_STEP..].iter().all(|x| is_at(*x, end)),
                "{is}"
            );
            let far = (end - from).abs();
            near(heard[BLOCK_OF_STEP - 129], (from + end) / 2.0, far * 0.01);
            let most = most(&heard);
            assert!(most < far / 240.0 * 1.02, "{is} went {most} at once");
        }
    }
}

/// A tone that goes on all the time, through a level, as it's heard. Its sound may be late.
fn tone_through_level(late: bool, level: Set, start: Start, samples: usize) -> Vec<[f32; 2]> {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[]);
    let late = w.node(if late { "test_later" } else { "in" }, &[]);
    let level = w.node("level", &[("level", level)]);
    w.chain(&[tone, late, level]);
    w.hear(tempo(120.0), level, start, samples)
}

#[test]
fn what_starts_on_a_step_is_whole_wherever_it_falls_in_a_block() {
    let start = Start::at(Ticks(0));
    for late in [false, true] {
        let whole = tone_through_level(late, Set::Still(0.0), start, 30_000);
        // A tick is 25 samples, so these are at 32 different places in a block.
        for at in 960..992 {
            let first = at as usize * 25;
            let opens = curve(&[(0, -60.0), (at, 0.0)], Then::Hold);
            let heard = tone_through_level(late, opens, start, 30_000);
            assert!(heard[first..] == whole[first..], "opening at {at}");
            assert!(heard[..first - 300].iter().all(|x| *x == [0.0; 2]));

            let shuts = curve(&[(0, 0.0), (at, -60.0)], Then::Hold);
            let heard = tone_through_level(late, shuts, start, 30_000);
            assert!(heard[first..].iter().all(|x| *x == [0.0; 2]), "{at}");
            assert!(heard[..first - 300] == whole[..first - 300]);
        }
    }
}

#[test]
fn what_starts_as_a_loop_goes_round_is_whole_too() {
    for (from, to) in [(-60.0, 0.0), (0.0, -60.0)] {
        for (late, end) in [(false, 1_920), (false, 1_921), (true, 1_926), (true, 1_939)] {
            let start = Start {
                at: Ticks(0),
                round: Some((Ticks(0), Ticks(end))),
            };
            // It begins the loop at one value and ends it at the other.
            let level = curve(&[(0, to), (960, from)], Then::Hold);
            let whole = tone_through_level(late, Set::Still(0.0), start, 150_000);
            let heard = tone_through_level(late, level, start, 150_000);
            for round in 1..3 {
                let (first, half) = (end as usize * 25 * round, 960 * 25);
                let now = &heard[first..first + half - 300];
                if to == 0.0 {
                    assert!(now == &whole[first..first + half - 300], "round {round}");
                } else {
                    assert!(now.iter().all(|x| *x == [0.0; 2]), "round {round}");
                }
            }
        }
    }
}

#[test]
fn a_line_right_after_a_step_is_not_late() {
    // At beat 1 it jumps up, and goes on in a line from there.
    let mut w = Write::default();
    let mut points = vec![(960, 20.0), (1_920, 40.0)];
    let Set::Curve(mut line) = curve(&points, Then::Line) else {
        unreachable!()
    };
    points = vec![(0, 0.0)];
    let Set::Curve(held) = curve(&points, Then::Hold) else {
        unreachable!()
    };
    line.points = held.points.iter().chain(&*line.points).copied().collect();
    let probe = w.node("test_semitones", &[("x", Set::Curve(line))]);
    let heard = set(w, probe, 48_000);
    for (i, x) in heard.iter().enumerate().skip(24_000 + 240 + 32) {
        near(*x, 20.0 * i as f32 / 24_000.0, 0.03);
    }
}

#[test]
fn a_step_right_after_another_has_what_time_there_is() {
    let mut w = Write::default();
    // 100 samples apart: up, and straight back.
    let points = [(0, 0.0), (961, 40.0), (965, 0.0), (2_000, 0.0)];
    let probe = w.node("test_semitones", &[("x", curve(&points, Then::Hold))]);
    let heard = set(w, probe, 48_000);
    // Both are there by their block, so the way back has the three blocks between them.
    assert_eq!((heard[BEGINS - 1], heard[BLOCK_OF_STEP - 1]), (0.0, 40.0));
    assert!(heard[BLOCK_OF_STEP + 96..].iter().all(|x| *x == 0.0));
    let most = most(&heard);
    assert!(most < 40.0 / 96.0 * 1.02, "it went {most} at once");
}

#[test]
fn a_step_arrives_whatever_else_moves_the_setting() {
    // What moves it, by how much, and between which values it steps.
    for (mover, is, from, to, by) in [
        ("test_tone", "test_hz_fast", 800.0, 1_200.0, 7.0),
        ("test_tone", "test_hz_fast", 800.0, 3_200.0, 24.0),
        ("test_tone", "test_level_fast", -30.0, -6.0, 12.0),
        ("lfo", "test_hz", 800.0, 1_200.0, 24.0), // a slow one
        ("lfo", "test_level", -30.0, -12.0, 12.0),
        ("lfo", "test_hz_fast", 1_200.0, 800.0, 24.0),
    ] {
        // Where the tone is at its top, where it crosses 0, and between.
        for at in [970, 975, 980, 985] {
            let hear = |x: Set| {
                let mut w = Write::default();
                let mover = match mover {
                    "lfo" => w.node(mover, &[("cycle", Set::Still(1.7))]),
                    _ => w.node(mover, &[("pitch", Set::Still(50.0))]),
                };
                let probe = w.node(is, &[("x", x)]);
                w.cable(mover, probe, Goes::Setting("x", by));
                set(w, probe, 30_000)
            };
            let heard = hear(curve(&[(0, from), (at, to)], Then::Hold));
            let (before, after) = (hear(Set::Still(from)), hear(Set::Still(to)));
            let block = at as usize * 25 / 32 * 32;
            assert!(heard[..block - 256] == before[..block - 256], "{is}");
            for (heard, after) in heard[block..].iter().zip(&after[block..]) {
                near(*heard, *after, after.abs() * 1e-5);
            }
            // It may move as fast as either does alone, and as far as the slide goes on top.
            let near = block - 256..block;
            let far = near
                .map(|i| (after[i] - before[i]).abs())
                .fold(0.0, f32::max);
            let may = most(&before).max(most(&after)) + far / 240.0 * 1.02;
            let most = most(&heard);
            assert!(
                most <= may,
                "{is} by {mover} at {at} went {most}, over {may}"
            );
        }
    }
}

#[test]
fn a_step_right_after_another_begins_where_that_one_ended_when_a_sound_moves_it_too() {
    let mut w = Write::default();
    let points = [(0, 100.0), (961, 500.0), (965, 100.0)];
    let probe = w.node("test_hz_fast", &[("x", curve(&points, Then::Hold))]);
    let sine = w.node("test_tone", &[]);
    w.cable(sine, probe, Goes::Setting("x", 1e-6)); // too little to notice
    let heard = set(w, probe, 48_000);
    near(heard[BLOCK_OF_STEP - 1], 500.0, 0.01);
    near(heard[BLOCK_OF_STEP + 96], 100.0, 0.01);
    let most = most(&heard);
    assert!(most < 400.0 / 96.0 * 1.02, "it went {most} at once");
}

#[test]
fn two_steps_in_one_block_are_one_from_the_first_to_the_last() {
    let mut w = Write::default();
    // Samples 24,000 and 24,025.
    let points = [(0, 0.0), (960, 40.0), (961, 10.0)];
    let probe = w.node("test_semitones", &[("x", curve(&points, Then::Hold))]);
    let heard = set(w, probe, 48_000);
    assert!(heard[..BEGINS].iter().all(|x| *x == 0.0));
    assert!(heard[BLOCK_OF_STEP..].iter().all(|x| *x == 10.0));
    let most = most(&heard);
    assert!(most < 10.0 / 240.0 * 1.02, "it went {most} at once");
}

#[test]
fn a_loop_going_round_slides_and_starting_does_not() {
    let points = [(0, -20.0), (960, 20.0)];
    for at in [0, 960] {
        let mut w = Write::default();
        let probe = w.node("test_semitones", &[("x", curve(&points, Then::Hold))]);
        let heard = w.hear(tempo(120.0), probe, Start::at(Ticks(at)), 9_000);
        let want = if at == 0 { -20.0 } else { 20.0 };
        assert!(heard.iter().all(|x| x[0] == want));
    }
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(0), Ticks(1_920))),
    };
    let mut w = Write::default();
    let probe = w.node("test_semitones", &[("x", curve(&points, Then::Hold))]);
    let heard = w.hear(tempo(120.0), probe, start, 96_000);
    let heard: Vec<_> = heard.into_iter().map(|x| x[0]).collect();
    assert_eq!((heard[47_743], heard[47_999]), (20.0, -20.0));
    assert!(most(&heard) < 0.17);
}

#[test]
fn what_a_cable_brings_is_quick_even_during_a_slide() {
    // A square goes from top to bottom at beat 2, within a block. It's not a step in what sets it.
    let mut w = Write::default();
    let square = [("shape", Set::Still(3.0)), ("cycle", Set::Still(4.0))];
    let lfo = w.node("lfo", &square);
    let points = [(0, 0.0), (1_919, 10.0)];
    let probe = w.node("test_semitones", &[("x", curve(&points, Then::Hold))]);
    w.cable(lfo, probe, Goes::Setting("x", 12.0));
    let heard = set(w, probe, 96_000);
    near(heard[47_967], 22.0, 1e-3); // the step is there already
    near(heard[47_999] - heard[47_967], -24.0, 2.0);
    near(heard[48_300], -2.0, 1e-3);
}

#[test]
fn turning_a_loud_low_note_up_down_or_across_leaves_no_tick() {
    let tick = |rate, (is, id), from: f32, to: f32, at: i64| {
        let mut w = Write::default();
        let tone = w.node("test_tone", &[("pitch", Set::Still(50.0))]);
        let set = curve(&[(0, from), (at, to)], Then::Hold);
        let turns = w.node(is, &[(id, set)]);
        w.chain(&[tone, turns]);
        let plan = w.plan(tempo(120.0), turns);
        let sound = hear_at(rate, plan, Start::at(Ticks(0)), rate as usize);
        let side = |side: usize| loudest_above_2_khz(rate, sound.iter().map(|x| x[side]));
        side(0).max(side(1))
    };
    assert!(
        tick(RATE, ("level", "level"), 0.0, 0.0, 970) < -100.0,
        "the measuring itself is wrong"
    );
    for (is, id, from, to, most) in [
        ("level", "level", 0.0, -60.0, -45.0),
        ("level", "level", -60.0, 0.0, -45.0),
        ("level", "pan", 0.0, -100.0, -45.0),
        ("level", "pan", -100.0, 0.0, -45.0),
        ("level", "pan", 100.0, -100.0, -42.0), // the whole way across in the same time
        ("mute", "mute", 0.0, 1.0, -45.0),
        ("mute", "mute", 1.0, 0.0, -45.0),
    ] {
        let mut worst = f64::MIN;
        for rate in [44_100, RATE, 96_000] {
            // At its top, where it crosses 0, and between.
            for at in (965..985).step_by(2) {
                worst = worst.max(tick(rate, (is, id), from, to, at));
            }
        }
        println!("{id} from {from} to {to}: {worst:.1} dB");
        assert!(worst < most, "{id} from {from} to {to} left {worst:.1} dB");
    }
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
    // It's an octave up all the time. Were it nothing before the start, the first few ms would be lower. They're heard
    // while playing, though a render leaves them out.
    for follow in ["test_follow", "test_follow_fast"] {
        let mut w = Write::default();
        let twelve = w.node("test_semitones", &[("x", Set::Still(12.0))]);
        let follow = w.node(follow, &[]);
        let late = w.node("test_later", &[]);
        let probe = w.node("test_hz_fast", &[("x", Set::Still(100.0))]);
        w.chain(&[twelve, follow]);
        w.chain(&[late, probe]);
        w.cable(follow, probe, Goes::Setting("x", 1.0));
        let ready = Ready::new(w.plan(tempo(120.0), probe), RATE).unwrap();
        let (mut player, _remote) = Player::new(ready, Start::at(Ticks(0))).unwrap();
        let mut sound = [[0.0; 2]; 2_016];
        player.fill(&mut sound);
        for x in &sound[32..] {
            near(x[0], 200.0, 0.01);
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

/// A setting at 10, with a curve that goes round for a while.
fn round_and_round(points: &[(i64, f32)], then: Then, to: Option<i64>, into: i64) -> Set {
    let (Set::Curve(mut around), Set::Curve(round)) =
        (curve(&[(0, 10.0)], Then::Hold), curve(points, then))
    else {
        unreachable!()
    };
    around.patterns = vec![CurvePattern {
        from: Ticks(1_920),
        to: to.map(Ticks),
        round: Ticks(960),
        into: Ticks(into),
        points: round.points,
    }];
    Set::Curve(around)
}

/// The same with every time round written out as points along the song.
fn written_out(points: &[(i64, f32, Then)]) -> Set {
    let point = |&(at, value, then): &(i64, f32, Then)| Point {
        at: Ticks(at),
        value,
        then,
    };
    Set::Curve(Curve {
        points: points.iter().map(point).collect(),
        patterns: vec![],
    })
}

#[test]
fn a_curve_that_goes_round_sounds_as_if_it_were_written_out() {
    // From beat 2 to 5.5, a line from 0 to 24 in each beat, beginning half a beat in. Then back to 10.
    let mut out = vec![(0, 10.0, Then::Hold), (1_920, 12.0, Then::Line)];
    for beat in 0..3 {
        let began = 2_400 + beat * 960;
        // It's cut off where the round ends, a tick before the next begins.
        out.push((began - 1, 24.0 * 959.0 / 960.0, Then::Hold));
        out.push((began, 0.0, Then::Line));
    }
    out.extend([(5_279, 24.0 * 959.0 / 960.0, Then::Hold), (5_280, 10.0, Then::Hold)]);
    for is in ["test_semitones", "test_count"] {
        let hear = |x| {
            let mut w = Write::default();
            let probe = w.node(is, &[("x", x)]);
            set(w, probe, 160_000)
        };
        if is == "test_count" {
            // It steps, and can't be 0.
            let steps = [(0, 2.0), (480, 5.0)];
            let heard = hear(round_and_round(&steps, Then::Hold, None, 0));
            assert!(heard[..48_000].iter().all(|x| *x == 10.0));
            for beat in 2..6 {
                assert_eq!(heard[beat * 24_000], 2.0);
                assert_eq!(heard[beat * 24_000 + 11_999], 2.0);
                assert_eq!(heard[beat * 24_000 + 12_000], 5.0);
            }
            continue;
        }
        let line = [(0, 0.0), (960, 24.0)];
        let heard = hear(round_and_round(&line, Then::Line, Some(5_280), 480));
        let want = hear(written_out(&out));
        for (i, (x, want)) in heard.iter().zip(&want).enumerate() {
            assert!((x - want).abs() < 0.06, "at sample {i} it's {x}, not {want}");
        }
        // It really moved, and went back in the end.
        assert!(heard[60_000 - 300] > 22.0 && heard[60_000 + 300] < 1.0);
        assert_eq!(heard[140_000], 10.0);
    }
}

#[test]
fn a_curve_that_goes_round_steps_on_its_moment_every_time() {
    // Off and on again: what starts on the beat a round begins has the new value from its first sample.
    let points = [(0, 0.0), (480, -60.0)];
    let mut w = Write::default();
    let probe = w.node("test_level", &[("x", round_and_round(&points, Then::Hold, None, 0))]);
    let heard = set(w, probe, 240_000);
    for beat in 3..9 {
        assert_eq!(heard[beat * 24_000], 1.0, "beat {beat}");
        assert_eq!(heard[beat * 24_000 - 300], 0.0, "just before beat {beat}");
    }
    assert!(most(&heard) < 0.01, "it clicks");
}

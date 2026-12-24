//! Another plan takes over while the song plays.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// How long a setting slides and a cable fades, with a few blocks to spare.
const SETTLED: usize = 400;

/// How long before its moment a plan is taken, and up to a block.
const SEEN: usize = 320;

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// A song with a bit of everything: a box with a filter and an envelope, a recording's worth of noise, an LFO, a curve, a
/// compressor that looks ahead and is triggered from another track, and a loop.
fn song() -> (Write, NodeId) {
    let mut w = Write::default();
    let notes = w.notes_box(&[("release", still(80.0)), ("play", still(0.0))]);
    let saw = w.inside(notes, "saw", &[]);
    let filter = w.inside(notes, "filter", &[("cutoff", still(400.0))]);
    let opens = w.inside(notes, "envelope", &[("decay", still(60.0))]);
    w.cable(opens, filter, Goes::Setting("cutoff", 30.0));
    w.chain(&[saw, filter, notes]);
    let level = w.node(
        "level",
        &[("level", curve(&[(0, -12.0), (700, 0.0)], Then::Line))],
    );
    let lfo = w.node("lfo", &[]);
    w.cable(lfo, filter, Goes::Setting("cutoff", 5.0));
    let on = [
        (0, 300, 40, 100),
        (100, 50, 52, 80),
        (350, 500, 47, 127),
        (600, 90, 40, 90),
    ];
    let on = on.map(|(at, long, key, velocity)| note(at, long, key, velocity));
    w.plays(once(on));
    w.track();
    let noise = w.node("test_random", &[]);
    let shutter = w.node(
        "test_fade",
        &[("on", curve(&[(0, 0.0), (333, 1.0), (450, 0.0)], Then::Hold))],
    );
    w.track();
    let mix = w.node("compressor", &[("threshold", still(-20.0))]);
    let out = w.node("out", &[]);
    w.chain(&[notes, level, mix, out]);
    w.chain(&[noise, mix]);
    w.chain(&[shutter, out]);
    w.cable(noise, mix, Goes::Trigger);
    (w, out)
}

#[test]
fn a_plan_that_changes_nothing_changes_nothing() {
    changes_nothing(8);
}

#[test]
#[ignore = "checks/deep/engine-random-sessions runs it"]
fn a_plan_that_changes_nothing_changes_nothing_all_of_it() {
    changes_nothing(200);
}

fn changes_nothing(seeds: usize) {
    let (w, out) = song();
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(200), Ticks(777))),
    };
    for start in [START, round] {
        let whole = play_on(w.clone().plan(tempo(120.0), out), start, &[], 40_000);
        assert!(whole.iter().any(|x| x[0].abs() > 0.05));
        for seed in 1..=seeds {
            // Moments all over a block, asked for early, late, and for as soon as it can. Several can be on their way.
            let mut other = w.clone().plan(tempo(120.0), out);
            if seed % 2 == 0 {
                other.tracks.reverse();
                other.tracks.iter_mut().for_each(|t| t.nodes.reverse());
            }
            let asks: Vec<_> = (1..9)
                .map(|i| {
                    let played = i * 4_000 + seed * 77 % 4_000;
                    let when = match (i + seed) % 4 {
                        0 => When::Now,
                        early => When::At((played + early * 731 - 700) as i64),
                    };
                    change(played, other.clone(), when)
                })
                .collect();
            let heard = play_on(w.clone().plan(tempo(120.0), out), start, &asks, 40_000);
            let same = heard.iter().zip(&whole).position(|(a, b)| a != b);
            assert_eq!(same, None, "seed {seed}, {start:?}");
        }
    }
}

/// One node on its own that gives what it's set to.
fn probe(is: &str, id: &'static str, set: Set) -> (Plan, NodeId) {
    let mut w = Write::default();
    let node = w.node(is, &[(id, set)]);
    (w.plan(tempo(120.0), node), node)
}

#[test]
fn a_setting_has_slid_by_the_moment_of_the_plan() {
    let plan = |x| probe("test_hz_fast", "x", still(x)).0;
    for at in [10_000, 10_007, 10_031] {
        let asks = [change(9_000, plan(900.0), When::At(at as i64))];
        let heard = play_on(plan(300.0), START, &asks, 20_000);
        // It's seen coming, so the slide is over by then.
        let before = heard[..at - SEEN].iter();
        assert!(before.clone().all(|x| (x[0] - 300.0).abs() < 0.01), "{at}");
        assert!(heard[at..].iter().all(|x| x[0] == 900.0), "{at}");
        let step = heard.windows(2).map(|w| w[1][0] - w[0][0]);
        // 600 Hz in 5 ms is 2.5 a sample.
        assert!(step.clone().all(|x| (-0.01..2.7).contains(&x)));
    }
}

#[test]
fn a_setting_begins_to_slide_when_a_plan_comes_late() {
    let plan = |x| probe("test_hz_fast", "x", still(x)).0;
    for (at, when) in [
        (10_016, When::Now),
        (10_240, When::Now),
        (10_016, When::At(9_990)),
    ] {
        let heard = play_on(plan(300.0), START, &[change(at, plan(900.0), when)], 20_000);
        // The next block it plays, and 5 ms from there.
        let begins = at.next_multiple_of(kit::BLOCK);
        assert!(heard[..begins].iter().all(|x| x[0] == 300.0), "{at}");
        assert!(heard[begins + 40][0] > 300.0 && heard[begins + 200][0] < 900.0);
        assert!(heard[at + SETTLED..].iter().all(|x| x[0] == 900.0));
        let mut step = heard.windows(2).map(|w| w[1][0] - w[0][0]);
        // 600 Hz in 5 ms is 2.5 a sample.
        assert!(step.all(|x| (-0.01..2.7).contains(&x)), "{at}");
    }
}

/// It's on its way to the step when the plan is taken. It goes on there, and then to what the plan sets, and never past either.
#[test]
fn a_step_in_a_curve_right_before_a_plan_is_still_on_time() {
    let steps = curve(&[(0, 300.0), (400, 600.0)], Then::Hold);
    let old = || probe("test_hz_fast", "x", steps.clone()).0;
    let alone = play_on(old(), START, &[], 12_000);
    let step = 400 * 25;
    for blocks in 1..=8 {
        for more in [0, 13] {
            let at = step + blocks * kit::BLOCK + more;
            let new = probe("test_hz_fast", "x", still(900.0)).0;
            let heard = play_on(
                old(),
                START,
                &[change(9_000, new, When::At(at as i64))],
                12_000,
            );
            let block = step - step % kit::BLOCK;
            assert!(heard[..block] == alone[..block], "{at}");
            assert!(
                heard[block..at]
                    .iter()
                    .all(|x| (599.9..900.1).contains(&x[0])),
                "{at}"
            );
            assert!(heard[at..].iter().all(|x| x[0] == 900.0), "{at}");
        }
    }
}

/// It's half-way to a step when a plan comes late, whose moment is before that step or in the same block. It goes evenly from
/// where it is to what the plan sets, and is there on time. (#665)
#[test]
fn a_late_plan_that_changes_a_step_on_its_way_makes_no_jump() {
    let steps = curve(&[(0, 300.0), (400, 600.0)], Then::Hold);
    let old = || probe("test_hz_fast", "x", steps.clone()).0;
    let begins = 308 * kit::BLOCK;
    for at in [9_920, 9_930, 9_960, 9_984, 9_990, 10_000, 10_010] {
        for to in [900.0, 600.0, 500.0, 300.0, 100.0] {
            let new = probe("test_hz_fast", "x", still(to)).0;
            let late = change(begins, new, When::At(at as i64));
            let heard = play_on(old(), START, &[late], 12_000);
            let was = heard[begins - 1][0];
            assert!((400.0..500.0).contains(&was), "half-way: {was}");
            let there = at - at % kit::BLOCK;
            let each = (to - was) / (there - begins) as f32;
            for (i, x) in heard[begins..there].iter().enumerate() {
                let should = was + each * (i + 1) as f32;
                assert!((x[0] - should).abs() < 0.1, "{at}, {to}: {x:?}, {should}");
            }
            assert!(heard[there..].iter().all(|x| x[0] == to), "{at}, {to}");
        }
    }
}

#[test]
fn a_switch_changes_on_the_exact_sample() {
    let plan = |x| probe("test_click", "hit", still(x)).0;
    for at in 10_000..10_032 {
        let asks = [change(9_000, plan(1.0), When::At(at))];
        let heard = play_on(plan(0.0), START, &asks, 12_000);
        let clicks: Vec<_> = (0..heard.len()).filter(|&i| heard[i][0] != 0.0).collect();
        assert_eq!(clicks, [at as usize]);
    }
}

#[test]
fn a_plan_that_comes_late_is_taken_at_the_next_block_and_it_says_when() {
    let plan = |x| probe("test_click", "hit", still(x)).0;
    let ready = Ready::new(plan(0.0), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, START).unwrap();
    let mut sound = vec![[0.0; 2]; 3_200];
    player.fill(&mut sound);
    let late = remote.change(plan(1.0), When::At(1_000), &[]).unwrap();
    let on_time = remote.change(plan(0.0), When::At(5_000), &[]).unwrap();
    assert_eq!(remote.landed(), None);
    player.fill(&mut sound);
    assert_eq!(remote.landed(), Some((late, 3_200)));
    assert_eq!(remote.landed(), Some((on_time, 5_000)));
    assert_eq!((sound[0][0], sound[1_800][0]), (1.0, 1.0));
}

#[test]
fn a_knob_waits_for_nothing_and_stays_until_a_plan_sets_it() {
    let (first, node) = probe("test_hz", "x", still(300.0));
    let plan = |x| probe("test_hz", "x", still(x)).0;
    let turn = |played, x| -> Ask {
        let ask = move |remote: &mut Remote| remote.turn(node, "x", x).unwrap();
        (played, Box::new(ask))
    };
    let asks = [
        // Made before the knob is turned, so it doesn't know of it.
        change(3_000, plan(300.0), When::At(8_000)),
        turn(4_000, 500.0),
        turn(10_000, 700.0),
        // These do set it, also the one that sets what the plan before it did.
        change(12_000, plan(300.0), When::Now),
        change(14_000, plan(400.0), When::Now),
    ];
    let heard = play_on(first, START, &asks, 20_000);
    let is = |from: usize, to: usize, x: f32| {
        assert!(
            heard[from + SETTLED..to].iter().all(|h| h[0] == x),
            "{from}"
        );
    };
    is(0, 4_000, 300.0);
    is(4_000, 10_000, 500.0);
    is(10_000, 12_000, 700.0);
    is(12_000, 14_000, 300.0);
    is(14_000, 20_000, 400.0);
}

/// Also where a curve would set it and a cable moves it, and when a plan with another curve was on its way (seed 913 of the
/// reviewer's trial of #393).
#[test]
fn a_knob_stays_where_a_curve_and_a_cable_set_it_too() {
    let plan = |last: f32| {
        let mut w = Write::default();
        let source = w.node("test_hz", &[("x", still(100.0))]);
        let follow = w.node("test_follow", &[]);
        let points = [(0, 500.0), (400, 200.0), (800, last)];
        let probe = w.node("test_hz", &[("x", curve(&points, Then::Hold))]);
        w.chain(&[source, follow]);
        // An octave up.
        w.cable(follow, probe, Goes::Setting("x", 0.12));
        (w.plan(tempo(120.0), probe), probe)
    };
    let (first, probe) = plan(900.0);
    let turn = |remote: &mut Remote| remote.turn(probe, "x", 300.0).unwrap();
    let asks: [Ask; 2] = [
        change(3_000, plan(700.0).0, When::At(8_000)),
        (4_000, Box::new(turn)),
    ];
    let heard = play_on(first, START, &asks, 25_000);
    let is = |from: usize, to: usize, x: f32| {
        let mut all = heard[from + SETTLED..to].iter();
        let other = all.find(|h| (h[0] / x - 1.0).abs() > 0.001);
        assert_eq!(other, None, "from {from}, not {x}");
    };
    is(0, 4_000, 1_000.0);
    // Before the plan is taken, after it, and past the curve's points on samples 10,000 and 20,000.
    is(4_000, 25_000, 600.0);
}

#[test]
fn a_knob_that_a_fast_cable_moves_too_does_not_jump() {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[("pitch", still(20.0))]);
    let follow = w.node("test_follow_fast", &[]);
    let probe = w.node("test_level_fast", &[("x", still(-20.0))]);
    w.chain(&[tone, follow]);
    w.cable(follow, probe, Goes::Setting("x", 12.0));
    let turn = |remote: &mut Remote| remote.turn(probe, "x", -14.0).unwrap();
    let asks: [Ask; 1] = [(10_000, Box::new(turn))];
    let heard = play_on(w.plan(tempo(120.0), probe), START, &asks, 20_000);
    let step = |range: std::ops::Range<usize>| {
        let steps = heard[range].windows(2).map(|w| (w[1][0] - w[0][0]).abs());
        steps.fold(0.0, f32::max)
    };
    // The cable adds up to 12 dB, so the knob's step is at most from 0.4 to 0.8, in 240 samples. That's on top of what the
    // cable does by itself. A jump would be 0.1 or more in one.
    let calm = step(2_000..9_000).max(step(12_000..19_000));
    let turned = step(9_900..10_500);
    assert!(turned < calm + 0.4 / 240.0, "{turned} after {calm}");
}

#[test]
fn a_setting_slides_when_a_cable_comes_goes_or_moves_it_further() {
    let plan = |amount: Option<f32>| {
        let mut w = Write::default();
        let source = w.node("test_hz", &[("x", still(100.0))]);
        let follow = w.node("test_follow", &[]);
        let probe = w.node("test_hz", &[("x", still(500.0))]);
        w.chain(&[source, follow]);
        if let Some(amount) = amount {
            w.cable(follow, probe, Goes::Setting("x", amount));
        }
        w.plan(tempo(120.0), probe)
    };
    // Half an octave up, and a whole one.
    let (half, whole) = (Some(0.06), Some(0.12));
    let is = |amount: Option<f32>| 500.0 * (amount.unwrap_or(0.0) * 100.0 / 12.0).exp2();
    for (was, then) in [(None, whole), (whole, None), (half, whole), (whole, half)] {
        let at = 10_007;
        let asks = [change(9_000, plan(then), When::At(at as i64))];
        let heard = play_on(plan(was), START, &asks, 20_000);
        let all = |range: std::ops::Range<usize>, x: f32| {
            let other = heard[range].iter().find(|h| (h[0] / x - 1.0).abs() > 0.001);
            assert_eq!(other, None, "from {was:?} to {then:?}, not {x}");
        };
        // It begins once the plan is there.
        all(SETTLED..at - SEEN, is(was));
        all(at + SETTLED..20_000, is(then));
        // An octave in 5 ms is at most 2.9 a sample. In a single block it would be over 10.
        let steps = heard[at - SEEN..at + SETTLED].windows(2);
        let most = steps.map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
        assert!(most < 3.5, "from {was:?} to {then:?} it jumps by {most}");
    }
}

#[test]
fn a_new_tempo_goes_on_from_the_tick_it_has_got_to() {
    let plan = |bpm| {
        let mut w = Write::default();
        let notes = w.notes_box(&[]);
        let ping = w.inside(notes, "test_ping", &[]);
        w.chain(&[ping, notes]);
        w.plays(once((0..40).map(|i| note(i * 100, 50, 60, 100))));
        w.plan(tempo(bpm), notes)
    };
    // 480 ticks at 120, and from there on at 60, where a tick is 50 samples.
    let asks = [change(11_000, plan(60.0), When::At(12_000))];
    let heard = play_on(plan(120.0), START, &asks, 60_000);
    let clicks: Vec<_> = (0..heard.len()).filter(|&i| heard[i][0] != 0.0).collect();
    let on = |i: usize| match i * 100 {
        tick if tick < 480 => tick * 25,
        tick => 12_000 + (tick - 480) * 50,
    };
    let all: Vec<_> = (0..40)
        .map(|i| on(i) + 10)
        .filter(|&at| at < 60_000)
        .collect();
    assert_eq!(clicks, all);
}

#[test]
fn a_plan_can_come_anywhere_around_the_moment_the_song_goes_back() {
    let (w, out) = song();
    // It goes back on sample 19_425, and every 14_425 after that.
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(200), Ticks(777))),
    };
    let whole = play_on(w.clone().plan(tempo(120.0), out), round, &[], 21_000);
    // Its block and the one before.
    for at in 19_425 - 34..19_425 + 8 {
        let asks = [change(
            15_000,
            w.clone().plan(tempo(120.0), out),
            When::At(at),
        )];
        let heard = play_on(w.clone().plan(tempo(120.0), out), round, &asks, 21_000);
        assert!(heard == whole, "taken on {at}");
    }
}

/// The curve steps from 1 to 5 right where the round begins, so 5 is what sounds all through it. A plan that sets it to 5, or to
/// something else, comes just as it goes back. What it slides from is 5, and never the 1 from before the round.
#[test]
fn a_setting_slides_from_what_was_heard_where_the_song_goes_back() {
    // From the second beat to the third, so it goes back on sample 72,000.
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(960), Ticks(1_920))),
    };
    let plan = |set| {
        let mut w = Write::default();
        let probe = w.node("test_semitones", &[("x", set)]);
        w.plan(tempo(120.0), probe)
    };
    let curve = || curve(&[(0, 1.0), (960, 5.0)], Then::Hold);
    for at in 72_000 - 34..72_000 + 34 {
        for to in [5.0, 9.0] {
            let asks = [change(60_000, plan(still(to)), When::At(at))];
            let heard = play_on(plan(curve()), round, &asks, 74_000);
            let after = heard[30_000..].iter().map(|x| x[0]);
            assert!(
                after.into_iter().all(|x| (5.0..=to).contains(&x)),
                "to {to}, taken on {at}"
            );
        }
    }
}

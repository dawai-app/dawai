//! A setting that's changed again and again, as by a hand on a knob, moves evenly from one change to the next.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// Where the node is that has the setting.
#[derive(Clone, Copy, Debug, PartialEq)]
enum In {
    Track,
    Box,
    /// And something in the box moves it too, so every voice has a value of its own.
    BoxWithACable,
}

const ALL: [In; 3] = [In::Track, In::Box, In::BoxWithACable];

/// A node that gives what it's set to.
fn probe(at: In, is: &str, x: f32) -> (Plan, NodeId) {
    let mut w = Write::default();
    let set = [("x", Set::Still(x))];
    if at == In::Track {
        let probe = w.node(is, &set);
        return (w.plan(tempo(120.0), probe), probe);
    }
    let holds = w.notes_box(&[]);
    let probe = w.inside(holds, is, &set);
    if at == In::BoxWithACable {
        // It gives 0.
        let follow = w.inside(holds, "test_follow", &[]);
        w.cable(follow, probe, Goes::Setting("x", 1.0));
    }
    w.chain(&[probe, holds]);
    w.plays(once([note(0, 1_000_000, 60, 100)]));
    (w.plan(tempo(120.0), holds), probe)
}

/// The setting is changed to this once so many samples have been played: as a knob, or by another plan.
fn set(at: In, by_plan: bool, played: usize, x: f32) -> Ask<'static> {
    let (plan, node) = probe(at, "test_hz", x);
    if by_plan {
        return change(played, plan, When::Now);
    }
    let turn = move |remote: &mut Remote| remote.turn(node, "x", x).unwrap();
    (played, Box::new(turn))
}

fn samples(ms: f64, rate: u32) -> usize {
    (ms * rate as f64 / 1_000.0).round() as usize
}

/// What the Tester recorded: Pad's filter opened by hand from 400 Hz to 8.2 kHz in 0.4 s. The window sends a move every 16 ms,
/// and the sound device takes them in after 11 and 21 by turns.
#[test]
fn a_knob_that_is_turned_quickly_never_stands_still() {
    const MOVES: usize = 25;
    let octaves = (8_200.0f32 / 400.0).log2();
    for (at, rate) in ALL.into_iter().flat_map(|at| [(at, RATE), (at, 96_000)]) {
        for (by_plan, gaps) in [(false, [11.0, 21.0]), (true, [21.0, 11.0])] {
            let mut ms = 100.0;
            let mut moves = vec![];
            for i in 1..=MOVES {
                let x = 400.0 * (octaves * i as f32 / MOVES as f32).exp2();
                moves.push((samples(ms, rate), x));
                ms += gaps[i % 2];
            }
            let asks: Vec<_> = moves
                .iter()
                .map(|&(played, x)| set(at, by_plan, played, x))
                .collect();
            let (last, end) = moves[MOVES - 1];
            let all = last + samples(100.0, rate);
            let heard = play_on_at(rate, probe(at, "test_hz", 400.0).0, START, &asks, all);
            let heard: Vec<_> = heard.iter().map(|x| x[0]).collect();
            let what = format!("{at:?} at {rate}, by a plan: {by_plan}");

            // The first two moves don't know yet that others follow.
            let still =
                heard[moves[2].0 + kit::BLOCK..last]
                    .windows(2)
                    .fold((0, 0), |(most, now), w| {
                        let now = if w[1] > w[0] { 0 } else { now + 1 };
                        (now.max(most), now)
                    });
            assert!(
                still.0 <= samples(2.0, rate),
                "{what}: it stands still for {} samples",
                still.0
            );
            let even = octaves * kit::BLOCK as f32 / samples(400.0, rate) as f32;
            let blocks: Vec<_> = heard[moves[1].0..].chunks(kit::BLOCK).collect();
            let most = blocks
                .windows(2)
                .map(|w| (w[1][0] / w[0][0]).log2())
                .fold(0.0, f32::max);
            assert!(most <= 2.0 * even, "{what}: {most} in a block, not {even}");
            // It's where the hand left it within 40 ms, and a block for where that began.
            let settled = &heard[last + samples(40.0, rate) + kit::BLOCK..];
            assert!(settled.iter().all(|x| *x == end), "{what}: not {end}");
        }
    }
}

#[test]
fn a_change_alone_takes_5_ms() {
    for (at, rate) in ALL.into_iter().flat_map(|at| [(at, RATE), (at, 96_000)]) {
        for by_plan in [false, true] {
            // The second comes 50 ms after the first, and the third 45 after that.
            let changes = [(100.0, 900.0), (150.0, 300.0), (195.0, 2_000.0)];
            let asks = changes.map(|(ms, x)| set(at, by_plan, samples(ms, rate), x));
            let first = probe(at, "test_hz", 400.0).0;
            let heard = play_on_at(rate, first, START, &asks, samples(300.0, rate));
            let mut was = 400.0;
            for (ms, x) in changes {
                let on = samples(ms, rate).next_multiple_of(kit::BLOCK);
                let half = heard[on + samples(2.5, rate) - 1][0];
                assert!(
                    (half - (was + x) / 2.0).abs() < 1.0,
                    "{at:?}: {half} halfway"
                );
                // And a block for what's lost to rounding.
                let there = on + samples(5.0, rate).next_multiple_of(kit::BLOCK) + kit::BLOCK;
                let next = samples(ms + 44.0, rate);
                assert!(heard[there..next].iter().all(|h| h[0] == x), "{at:?}: {x}");
                was = x;
            }
        }
    }
}

/// As when a window's move is heard at once, and the song that has it comes right after.
#[test]
fn a_plan_that_sets_what_the_knob_is_at_already_hurries_nothing() {
    for at in ALL {
        let turns = |more: bool| {
            let mut asks = vec![
                set(at, false, 9_600, 1_000.0),
                set(at, false, 10_560, 3_000.0),
            ];
            if more {
                asks.push(set(at, true, 10_720, 3_000.0));
            }
            // It's 20 ms after the last move, whatever came in between.
            asks.push(set(at, false, 11_520, 5_000.0));
            play_on(probe(at, "test_hz", 400.0).0, START, &asks, 14_400)
        };
        let (without, with) = (turns(false), turns(true));
        for (i, (a, b)) in without.iter().zip(&with).enumerate() {
            assert!((a[0] - b[0]).abs() < 0.1, "{at:?}: {a:?} and {b:?} at {i}");
        }
    }
}

/// Also when it's still on its way to where the knob was, and the curve is at that same value.
#[test]
fn a_curve_that_takes_over_from_a_moving_knob_is_on_time_at_its_next_point() {
    let mut w = Write::default();
    let points = [(0, 3_000.0), (468, 500.0)];
    let node = w.node("test_hz", &[("x", curve(&points, Then::Hold))]);
    let asks = [
        // 32 ms apart, so it slides for as long to the second.
        set(In::Track, false, 9_600, 1_000.0),
        set(In::Track, false, 11_136, 3_000.0),
        change(11_200, w.plan(tempo(120.0), node), When::Now),
    ];
    let heard = play_on(probe(In::Track, "test_hz", 400.0).0, START, &asks, 14_400);
    // The point is on sample 11,700, over 10 ms after the plan.
    let late = heard[11_700..].iter().find(|x| (x[0] - 500.0).abs() > 0.01);
    assert_eq!(late, None);
}

#[test]
fn after_any_moves_it_is_exactly_where_the_last_one_left_it() {
    let mut luck = Luck::of(458);
    let mut played = 0;
    let mut asks = vec![];
    let mut last = 0.0;
    for i in 0..1_000 {
        // Up to 50 ms, and often several in one block.
        played += luck.below([40, 700, 2_400][i % 3]) as usize;
        last = 100.0 + luck.below(9_000) as f32 / 7.0;
        asks.push(set(In::Track, luck.below(4) == 0, played, last));
        // So that no more plans are on their way than there's room for.
        played += kit::BLOCK;
    }
    let all = played + 9_600;
    let heard = play_on(probe(In::Track, "test_hz", 400.0).0, START, &asks, all);
    let settled = &heard[played + samples(40.0, RATE) + kit::BLOCK..];
    assert!(settled.iter().all(|x| x[0] == last));
    assert!(heard.iter().all(|x| (99.9..1_400.0).contains(&x[0])));
}

/// What's only ever whole, and what's one of a few, changes at once and never passes through what's between.
#[test]
fn what_does_not_slide_changes_at_once() {
    for (is, from, to) in [("test_count", 2.0, 9.0), ("test_note", 40.0, 90.0)] {
        for at in [In::Track, In::Box] {
            let node = probe(at, is, from).1;
            let turn = move |remote: &mut Remote| remote.turn(node, "x", to).unwrap();
            let asks: [Ask; 2] = [
                (9_600, Box::new(turn)),
                change(10_080, probe(at, is, from).0, When::Now),
            ];
            let heard = play_on(probe(at, is, from).0, START, &asks, 14_400);
            let other = heard[100..].iter().find(|x| ![from, to].contains(&x[0]));
            assert_eq!(other, None, "{is}, {at:?}");
            assert_eq!(
                [9_500, 9_700, 10_200].map(|i| heard[i][0]),
                [from, to, from]
            );
        }
    }
    // From the first of its choices to the last. Any of those between would make it fail.
    let plan = |how: f32| {
        let mut w = Write::default();
        let tone = w.node("test_tone", &[]);
        let breaks = w.node("test_breaks", &[("how", Set::Still(how))]);
        w.chain(&[tone, breaks]);
        w.plan(tempo(120.0), breaks)
    };
    let asks = [change(9_600, plan(UNDER_120_DB), When::At(9_615))];
    let heard = play_on(plan(0.0), START, &asks, 14_400);
    assert!(heard[9_614][0].abs() <= 1.0);
    assert!(heard[9_615..].iter().all(|x| x[0] == 0.9e6));
}

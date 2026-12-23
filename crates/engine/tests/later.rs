//! Something delayed begins to move a node, or stops, while the song plays. So the node runs later than it did, or earlier.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// How late `test_late` makes what it moves. The plan is taken on 10_016, so what's played twice or never are the samples
/// right before that.
const LATE: usize = 144;

/// At 120 beats a minute, in samples.
const TICK: usize = 25;

/// A sound that comes late and moves a setting of the node by next to nothing. So all it does is make the node late.
fn delays(w: &mut Write, to: NodeId, setting: &'static str, amount: f32) {
    let tone = w.node("test_tone", &[]);
    let late = w.node("test_late", &[]);
    let follow = w.node("test_follow", &[]);
    w.chain(&[tone, late, follow]);
    w.cable(follow, to, Goes::Setting(setting, amount));
}

#[derive(Clone, Copy, Debug)]
enum Moves {
    Nothing,
    TheBox,
    WhatIsInIt,
}

/// Each voice gives 1 on the right, up to its note's end.
fn in_a_box(notes: &[Note], moves: Moves) -> Plan {
    let mut w = Write::default();
    let holds = w.notes_box(&[("release", Set::Still(1.0))]);
    let count = w.inside(holds, "test_count_up", &[("on", Set::Still(1.0))]);
    let level = w.inside(holds, "level", &[]);
    w.chain(&[count, level, holds]);
    w.plays(once(notes.iter().copied()));
    let out = w.node("out", &[]);
    w.chain(&[holds, out]);
    w.track();
    match moves {
        Moves::Nothing => {}
        Moves::TheBox => delays(&mut w, holds, "release", 1.001),
        Moves::WhatIsInIt => delays(&mut w, level, "level", 0.0),
    }
    w.plan(tempo(120.0), out)
}

#[test]
fn each_note_is_played_once_when_its_box_gets_later_or_earlier() {
    // A few begin in the samples right before each of the plans, one is on its first tick, and all are held to the end.
    let ticks = [100, 394, 396, 398, 400, 402, 554, 556, 558, 560, 562];
    let notes: Vec<_> = (ticks.iter().zip(50..))
        .map(|(at, key)| note(*at, 5_000, key, 100))
        .collect();
    for moves in [Moves::TheBox, Moves::WhatIsInIt] {
        for off in [0, 7, 16, 31] {
            let asks = [
                change(9_000, in_a_box(&notes, moves), When::At(10_000 + off)),
                change(
                    12_000,
                    in_a_box(&notes, Moves::Nothing),
                    When::At(14_000 + off),
                ),
            ];
            let heard = play_on(in_a_box(&notes, Moves::Nothing), START, &asks, 18_000);
            for (at, voices) in [(9_600, 1.0), (12_000, 6.0), (17_000, 11.0)] {
                assert_eq!(heard[at][1], voices, "{moves:?}, taken on {off}, at {at}");
            }
        }
    }
}

/// A node outside a box that says on the right whether its note is held, and 2 more in the block where one begins.
fn outside(notes: &[Note], late: bool) -> Plan {
    let mut w = Write::default();
    let told = w.node("test_told", &[]);
    w.plays(once(notes.iter().copied()));
    if late {
        let tone = w.node("test_tone", &[]);
        let slow = w.node("test_late", &[]);
        w.chain(&[tone, slow, told]);
    }
    w.plan(tempo(120.0), told)
}

/// On which samples a block starts in which a note begins. At the start of the song it adds 4.
fn begins(heard: &[[f32; 2]]) -> Vec<usize> {
    let blocks = (0..heard.len()).step_by(kit::BLOCK);
    blocks.filter(|&i| heard[i][1] % 4.0 >= 2.0).collect()
}

#[test]
fn a_node_outside_a_box_hears_each_note_once_when_it_gets_later_or_earlier() {
    let held = note(100, 700, 60, 100);
    let asks = |notes: &[Note]| {
        [
            change(10_016, outside(notes, true), When::Now),
            change(14_016, outside(notes, false), When::Now),
        ]
    };
    // One that's held all along goes on, and ends when it's written to, on sample 20_000.
    let heard = play_on(outside(&[held], false), START, &asks(&[held]), 21_000);
    assert_eq!(begins(&heard).len(), 1);
    assert!(heard[2_560..19_968].iter().all(|x| x[1] == 1.0));
    assert_eq!(heard[20_100][1], 0.0);
    // One that ends right after that ends as much later.
    let short = note(100, 304, 60, 100);
    let heard = play_on(
        outside(&[short], false),
        START,
        &asks(&[short])[..1],
        12_000,
    );
    let ends = 10_100 + LATE;
    assert!(heard[2_560..ends - kit::BLOCK].iter().all(|x| x[1] == 1.0));
    assert_eq!(heard[ends + kit::BLOCK][1], 0.0);
    // One right before it gets later, and one in what it leaves out when it gets earlier. That one begins at once.
    let notes = [held, note(398, 700, 62, 100), note(558, 700, 64, 100)];
    let heard = play_on(outside(&notes, false), START, &asks(&notes), 21_000);
    let all = begins(&heard);
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(all[2], 14_016);
}

#[test]
fn a_step_that_was_seen_coming_comes_on_time_when_its_node_gets_later_or_earlier() {
    // The step is up to 14 blocks after the moment, which is on tick 401. The same cable moves the setting all along, so nothing
    // about the setting itself changes. Only what comes before the cable gets later.
    let build = |late: bool, on: i64| {
        let mut w = Write::default();
        let step = curve(&[(0, 300.0), (on, 900.0)], Then::Hold);
        let probe = w.node("test_hz", &[("x", step)]);
        let quiet = w.node("test_hz", &[("x", Set::Still(500.0))]);
        let follow = w.node("test_follow", &[]);
        w.cable(follow, probe, Goes::Setting("x", 0.0));
        if late {
            let slow = w.node("test_late", &[]);
            w.chain(&[quiet, slow, follow]);
        } else {
            w.chain(&[quiet, follow]);
        }
        w.plan(tempo(120.0), probe)
    };
    for (late, on) in (402..420).flat_map(|on| [(true, on), (false, on)]) {
        let whole = play_on(build(late, on), START, &[], 12_000);
        let asks = [change(9_000, build(late, on), When::At(10_016))];
        let heard = play_on(build(!late, on), START, &asks, 12_000);
        // One that's too near to be seen in time is a slide of 5 ms from where it's seen.
        let there = on as usize * TICK + if late { LATE } else { 0 };
        let from = if there < 10_016 + 300 {
            there + 300
        } else {
            10_048
        };
        for i in from..12_000 {
            near(heard[i][0], whole[i][0], 0.5);
        }
        assert_eq!(heard[there + 300][0], 900.0);
    }
}

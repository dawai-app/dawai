//! Notes that play to the end of their sound, and notes that cut others off.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use kit::describe::{Unit, find};
use std::sync::Arc;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// How long the recording is, in samples: a quarter of a second.
const LONG: usize = 12_000;

/// How long it then takes to go out, because it ends loud: 1 ms.
const OUT: usize = 48;

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// A sampler in a box, whose recording is 1 all through.
fn sampler(w: &mut Write, notes: NodeId, loops: bool) -> NodeId {
    let node = w.inside(notes, "sampler", &[]);
    let audio = Arc::new(kit::Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: loops.then_some((0, LONG)),
        sound: vec![[1.0; 2]; LONG].into(),
    });
    let list = find("sampler").unwrap().list.as_ref().unwrap();
    let values = list.each.iter().map(|s| match s.unit {
        Unit::Sample => EntryValue::Sample(Some(audio.clone())),
        Unit::Switch => EntryValue::Number(0.0), // every key at its own speed
        _ => EntryValue::Number(s.start),
    });
    let values = values.collect();
    w.find(node).list.push(Entry { id: 1, values });
    node
}

/// The last sample at which anything is heard.
fn last(sound: &[[f32; 2]]) -> usize {
    sound.iter().rposition(|x| x[0].abs() > 1e-4).unwrap_or(0)
}

/// A box that plays to the end, with a release of 1 ms.
fn to_the_end(w: &mut Write) -> NodeId {
    w.notes_box(&[("until", still(1.0)), ("release", still(1.0))])
}

#[test]
fn a_drum_plays_to_its_end_however_short_or_long_its_note() {
    // On its own, and through something that never finishes by itself.
    for through in [None, Some("test_late"), Some("test_breaks")] {
        for long in [1, 100, 900] {
            let mut w = Write::default();
            let notes = to_the_end(&mut w);
            let mut from = sampler(&mut w, notes, false);
            if let Some(through) = through {
                let through = w.inside(notes, through, &[]);
                w.chain(&[from, through]);
                from = through;
            }
            w.chain(&[from, notes]);
            w.plays(once([note(100, long, 60, 127)]));
            let heard = w.hear(tempo(120.0), notes, START, 40_000);
            assert!((2_505..2_500 + LONG).all(|i| (heard[i][0] - 1.0).abs() < 1e-5));
            assert!(heard[2_500 + LONG + OUT..].iter().all(|x| x[0] == 0.0));
        }
    }
}

#[test]
fn what_rings_on_after_the_end_fades_with_it() {
    let mut w = Write::default();
    let notes = to_the_end(&mut w);
    let drum = sampler(&mut w, notes, false);
    let filter = w.inside(notes, "filter", &[("cutoff", still(60.0))]);
    w.chain(&[drum, filter, notes]);
    w.plays(once([note(0, 1, 60, 127)]));
    let heard = w.hear(tempo(120.0), notes, START, 20_000);
    assert!(heard[LONG - 10][0] > 0.9);
    let steps = heard[LONG - 100..]
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs());
    assert!(steps.fold(0.0, f32::max) < 0.02, "it's cut off");
    let last = last(&heard);
    assert!(
        (LONG + OUT + 100..LONG + OUT + 300).contains(&last),
        "{last}"
    );
}

#[test]
fn a_note_that_would_never_end_is_let_go() {
    let sound = |long, build: fn(&mut Write, NodeId)| {
        let mut w = Write::default();
        let notes = to_the_end(&mut w);
        build(&mut w, notes);
        w.plays(once([note(0, long, 60, 127)]));
        last(&w.hear(tempo(120.0), notes, START, 60_000))
    };
    let looping = sound(800, |w, notes| {
        let drum = sampler(w, notes, true);
        w.chain(&[drum, notes]);
    });
    let beside = sound(800, |w, notes| {
        let drum = sampler(w, notes, false);
        w.chain(&[drum, notes]);
        let saw = w.inside(notes, "saw", &[]);
        w.chain(&[saw, notes]);
    });
    // One that only lets through what comes from outside has no end to play to.
    let outside = sound(800, |w, notes| {
        let on = w.node("test_count_up", &[("on", still(1.0))]);
        let filter = w.inside(notes, "filter", &[]);
        w.chain(&[on, filter, notes]);
    });
    for last in [looping, beside, outside] {
        assert!((20_000..20_200).contains(&last), "{last}");
    }
    // A saw that nobody hears doesn't count, nor does a node that's off.
    let unheard = sound(10, |w, notes| {
        let drum = sampler(w, notes, false);
        w.chain(&[drum, notes]);
        w.inside(notes, "saw", &[]);
        let off = w.inside(notes, "saw", &[]);
        w.find(off).on = false;
        w.chain(&[off, notes]);
    });
    assert_eq!(unheard, LONG + OUT - 2);
}

#[test]
fn the_end_of_the_sound_is_for_each_voice() {
    // The same drum twice, the second in the same eight, let go long before either is over.
    let mut w = Write::default();
    let notes = to_the_end(&mut w);
    let drum = sampler(&mut w, notes, false);
    w.chain(&[drum, notes]);
    w.plays(once([note(0, 10, 60, 127), note(201, 10, 61, 127)]));
    let heard = w.hear(tempo(120.0), notes, START, 30_000);
    let second = 201 * 25;
    for (from, to, wants) in [
        (5, second, 1.0),
        (second + 5, LONG, 2.0),
        (LONG + OUT, second + LONG, 1.0),
        (second + LONG + OUT, 30_000, 0.0),
    ] {
        assert!(heard[from..to].iter().all(|x| (x[0] - wants).abs() < 1e-5));
    }
}

#[test]
fn a_late_drum_plays_to_its_end_too() {
    // Something late moves its level, by nothing. The second note is for a voice that has already played to its end.
    let mut w = Write::default();
    let notes = to_the_end(&mut w);
    let click = w.inside(notes, "test_click", &[]);
    let late = w.inside(notes, "test_late", &[]);
    let follow = w.inside(notes, "test_follow", &[]);
    let drum = sampler(&mut w, notes, false);
    w.chain(&[click, late, follow]);
    w.cable(follow, drum, Goes::Setting("level", 1.0));
    w.chain(&[drum, notes]);
    w.plays(once([note(0, 1, 60, 127), note(800, 1, 60, 127)]));
    let heard = w.hear(tempo(120.0), notes, START, 40_000);
    let whole: Vec<_> = (0..40_000).filter(|&i| heard[i][0] > 0.99).collect();
    assert!(
        (2 * LONG - 10..=2 * LONG).contains(&whole.len()),
        "{}",
        whole.len()
    );
    // The first is at its loudest after 5 samples.
    let long = whole[whole.len() - 1] - whole[0];
    assert!((20_000 + LONG - 5..20_000 + LONG).contains(&long), "{long}");
}

#[test]
fn it_ends_with_the_last_that_finishes() {
    // Each says it only once, at another time.
    for blocks in [[10.0, 40.0], [40.0, 10.0]] {
        let mut w = Write::default();
        let notes = to_the_end(&mut w);
        for blocks in blocks {
            let ends = w.inside(notes, "test_ends", &[("blocks", still(blocks))]);
            w.chain(&[ends, notes]);
        }
        // Something to hear if the voice goes on for too long.
        let filter = w.inside(notes, "filter", &[]);
        let on = w.node("test_count_up", &[("on", still(1.0))]);
        w.chain(&[on, filter, notes]);
        w.plays(once([note(0, 1, 60, 127), note(200, 1, 60, 127)]));
        let heard = w.hear(tempo(120.0), notes, START, 10_000);
        for from in [0, 5_000] {
            near(heard[from + 300][1], 3.0, 0.01);
            near(heard[from + 40 * 32 - 1][1], 2.0, 0.01);
            assert_eq!(heard[from + 40 * 32 + 240][1], 0.0);
        }
    }
}

#[test]
fn what_rings_on_is_left_alone_until_the_note_is_let_go() {
    // The drum is over, but this box doesn't end with it.
    let mut w = Write::default();
    let notes = w.notes_box(&[("release", still(1.0))]);
    let drum = sampler(&mut w, notes, false);
    let filter = w.inside(notes, "filter", &[("cutoff", still(60.0))]);
    w.chain(&[drum, filter, notes]);
    w.plays(once([note(0, 1_000, 60, 127)]));
    let last = last(&w.hear(tempo(120.0), notes, START, 20_000));
    assert!(last > LONG + 600, "{last}");
}

#[test]
fn a_jump_lets_go_just_as_it_does_without_the_end() {
    // On the first sample of a block, and partway through one. The release is long, so it's heard.
    for to in [320, 400] {
        let sound = |until| {
            let mut w = Write::default();
            let notes = w.notes_box(&[("until", still(until)), ("release", still(100.0))]);
            let drum = sampler(&mut w, notes, false);
            w.chain(&[drum, notes]);
            w.plays(once([note(0, 1_600, 60, 127)]));
            let start = Start {
                at: Ticks(0),
                round: Some((Ticks(300), Ticks(to))),
            };
            w.hear(tempo(120.0), notes, start, 11_000)
        };
        assert!(sound(0.0) == sound(1.0), "{to}");
    }
}

#[test]
fn a_stop_and_a_jump_end_it_all_the_same() {
    let build = || {
        let mut w = Write::default();
        let notes = to_the_end(&mut w);
        let drum = sampler(&mut w, notes, false);
        w.chain(&[drum, notes]);
        w.plays(once([note(0, 10, 60, 127)]));
        (w, notes)
    };
    let (w, notes) = build();
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(300), Ticks(400))),
    };
    let heard = w.hear(tempo(120.0), notes, start, 30_000);
    let ends = last(&heard);
    assert!((10_000..10_120).contains(&ends), "{ends}");

    let (w, notes) = build();
    let ready = Ready::new(w.plan(tempo(120.0), notes), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, START).unwrap();
    let mut sound = vec![[0.0; 2]; 20_000];
    player.fill(&mut sound[..3_200]);
    remote.stop().unwrap();
    player.fill(&mut sound[3_200..]);
    assert!(last(&sound) < 4_000);
}

/// A row for this key, in this choke group.
fn row(w: &mut Write, notes: NodeId, id: u32, key: f32, choke: f32) {
    let values = vec![
        EntryValue::Text("A drum".into()),
        EntryValue::Number(key),
        EntryValue::Number(choke),
    ];
    w.find(notes).list.push(Entry {
        id: id.into(),
        values,
    });
}

/// Two boxes on one track, one for each of two keys, both in one group. Each voice gives 1. `swapped`: the second runs first.
fn hats(notes: &[Note], swapped: bool, change: impl Fn(&mut Write, [NodeId; 2])) -> Vec<[f32; 2]> {
    hats_from(START, notes, swapped, change)
}

fn hats_from(
    start: Start,
    notes: &[Note],
    swapped: bool,
    change: impl Fn(&mut Write, [NodeId; 2]),
) -> Vec<[f32; 2]> {
    let mut w = Write::default();
    let keys = if swapped { [46.0, 42.0] } else { [42.0, 46.0] };
    let mut boxes = keys.map(|key| {
        let set = [("lowest", still(key)), ("highest", still(key))];
        let notes = w.notes_box(&set);
        let on = w.inside(notes, "test_count_up", &[("on", still(1.0))]);
        w.chain(&[on, notes]);
        row(&mut w, notes, 1, key, 3.0);
        notes
    });
    if swapped {
        boxes.reverse();
    }
    change(&mut w, boxes);
    let mix = w.node("in", &[]);
    for notes in boxes {
        w.chain(&[notes, mix]);
    }
    w.plays(once(notes.iter().copied()));
    w.hear(tempo(120.0), mix, start, 40_000)
}

#[test]
fn a_closed_hat_cuts_off_an_open_one_in_another_box() {
    // Open, then closed over it, and then the other way round.
    for keys in [[46, 42], [42, 46]] {
        for swapped in [false, true] {
            for at in 400..432 {
                let two = [note(0, 1_500, keys[0], 127), note(at, 400, keys[1], 127)];
                let heard = hats(&two, swapped, |_, _| {});
                let new = at as usize * 25;
                assert_eq!(heard[new - 1][1], 1.0);
                // The old one fades over 240 samples, from up to a block after the new one's start.
                for i in 5..240 {
                    let late = heard[new + i][1] - 1.0 - (1.0 - (i + 1) as f32 / 240.0);
                    assert!((-0.001..0.134).contains(&late), "{late} at {i}");
                }
                assert_eq!(heard[new + 272][1], 1.0);
            }
        }
    }
}

#[test]
fn a_choked_legato_note_does_not_take_the_next_one_with_it() {
    // The next one begins over it, while it fades.
    let notes = [
        note(0, 1_500, 46, 127),
        note(400, 1_000, 42, 127),
        note(404, 900, 47, 127),
    ];
    let legato = |w: &mut Write, [_, open]: [NodeId; 2]| {
        let set = [
            ("play", 2.0),
            ("lowest", 46.0),
            ("highest", 47.0),
            ("attack", 0.1),
        ];
        w.find(open).set = set.map(|(id, x)| (id, still(x))).into();
    };
    for swapped in [false, true] {
        assert_eq!(hats(&notes, swapped, legato)[15_000][1], 2.0);
    }
}

/// What's left of three notes: 46 from the start, and then these two, of which 42 chokes 46. The first box plays 42 alone.
/// The other plays the rest in Legato, from `lowest` on.
fn slides_and_chokes(lowest: f32, notes: [Note; 2], swapped: bool) -> f32 {
    let legato = |w: &mut Write, [_, open]: [NodeId; 2]| {
        let set = [
            ("play", 2.0),
            ("lowest", lowest),
            ("highest", 47.0),
            ("attack", 0.1),
            ("release", 1.0),
        ];
        w.find(open).set = set.map(|(id, x)| (id, still(x))).into();
    };
    let [a, b] = notes;
    hats(&[note(0, 900, 46, 127), a, b], swapped, legato)[15_000][1]
}

#[test]
fn a_choke_comes_before_the_notes_of_its_tick_whatever_their_order() {
    for swapped in [false, true] {
        for key in [41, 47] {
            // The closed hat is over by the time it's heard. The one that slid isn't.
            let notes = [note(400, 800, key, 127), note(400, 50, 42, 127)];
            assert_eq!(slides_and_chokes(41.0, notes, swapped), 1.0, "{key}");
        }
    }
    // The same in one box.
    let mut w = Write::default();
    let notes = w.notes_box(&[("play", still(2.0)), ("release", still(1.0))]);
    let on = w.inside(notes, "test_count_up", &[("on", still(1.0))]);
    w.chain(&[on, notes]);
    row(&mut w, notes, 1, 46.0, 3.0);
    row(&mut w, notes, 2, 42.0, 3.0);
    let three = [
        note(0, 900, 46, 127),
        note(400, 800, 41, 127),
        note(400, 50, 42, 127),
    ];
    w.plays(once(three));
    let heard = w.hear(tempo(120.0), notes, START, 20_000);
    assert_eq!(heard[15_000][1], 1.0);
    // It began afresh, on the choke.
    assert_eq!(heard[15_000][0], 5_001.0);
}

#[test]
fn starting_among_many_held_notes_each_tick_chokes_those_before_it() {
    // The closed hat falls silent by itself, so all that's left is an open one that nothing has choked. A box has room for
    // 1,024 ticks, and what's beyond them chokes too.
    let silent = |w: &mut Write, [closed, _]: [NodeId; 2]| {
        let more = [("attack", 0.1), ("decay", 1.0), ("sustain", 0.0)];
        let set = &mut w.find(closed).set;
        set.extend(more.map(|(id, x)| (id, still(x))));
    };
    let start = Start::at(Ticks(2_000));
    for many in [3, 1_022, 1_023, 1_024, 1_025, 1_500] {
        for swapped in [false, true] {
            let mut notes: Vec<_> = (0..many).map(|at| note(at, 9_000, 42, 127)).collect();
            notes.push(note(many, 9_000, 46, 127));
            assert_eq!(
                hats_from(start, &notes, swapped, silent)[15_000][1],
                1.0,
                "{many}"
            );
            notes.push(note(many + 1, 9_000, 42, 127));
            assert_eq!(
                hats_from(start, &notes, swapped, silent)[15_000][1],
                0.0,
                "{many}"
            );
        }
    }
}

/// How many voices are left in one box whose keys 42 and 46 are in one choke group, and 51 and 53 in another.
fn two_groups(start: Start, notes: &[Note]) -> f32 {
    let mut w = Write::default();
    let all = w.notes_box(&[]);
    let on = w.inside(all, "test_count_up", &[("on", still(1.0))]);
    w.chain(&[on, all]);
    for (id, (key, group)) in (1..).zip([(42.0, 3.0), (46.0, 3.0), (51.0, 4.0), (53.0, 4.0)]) {
        row(&mut w, all, id, key, group);
    }
    w.plays(once(notes.iter().copied()));
    w.hear(tempo(120.0), all, start, 20_000)[15_000][1]
}

#[test]
fn a_tick_chokes_in_the_groups_of_all_its_notes() {
    let open = [note(0, 2_000, 46, 127), note(0, 2_000, 53, 127)];
    assert_eq!(two_groups(START, &open), 2.0);
    for [a, b] in [[42, 51], [51, 42]] {
        let closed = [note(400, 2_000, a, 127), note(400, 2_000, b, 127)];
        assert_eq!(two_groups(START, &[open, closed].concat()), 2.0);
    }
}

#[test]
fn a_tick_that_chokes_nothing_leaves_the_next_ones_theirs() {
    // All of them begin in the block it starts in. 41 is in no group, and plays on.
    let notes =
        [41, 46, 42].map(|key| note((key == 46) as i64 + 2 * (key == 42) as i64, 9_000, key, 127));
    assert_eq!(two_groups(Start::at(Ticks(2_000)), &notes), 2.0);
}

#[test]
fn a_choke_right_after_a_slide_meets_the_new_note() {
    // 25 samples apart, in one block. 47 is in no group, so nothing is left for 42 to choke.
    for swapped in [false, true] {
        let notes = [note(416, 800, 47, 127), note(417, 800, 42, 127)];
        assert_eq!(slides_and_chokes(43.0, notes, swapped), 2.0);
    }
}

#[test]
fn a_note_that_was_let_go_stays_let_go_whatever_until_is_turned_to() {
    // It's let go at 5,000, and the box is turned to play to the end at 6,000, while it fades.
    let sound = |until: Set| {
        let mut w = Write::default();
        let notes = w.notes_box(&[("until", until), ("release", still(300.0))]);
        let drum = sampler(&mut w, notes, false);
        let set = [
            ("attack", still(1.0)),
            ("sustain", still(100.0)),
            ("release", still(100.0)),
        ];
        let opens = w.inside(notes, "envelope", &set);
        w.cable(opens, drum, Goes::Setting("level", 40.0));
        w.find(drum).set = vec![("level", still(-40.0))];
        w.chain(&[drum, notes]);
        w.plays(once([note(0, 200, 60, 127)]));
        w.hear(tempo(120.0), notes, START, 11_900)
    };
    let turned = sound(curve(&[(0, 0.0), (240, 1.0)], Then::Hold));
    assert!(turned == sound(still(0.0)));
    // And one that's still held when it's turned does play to its end.
    let early = sound(curve(&[(0, 0.0), (100, 1.0)], Then::Hold));
    assert!(early[11_000][0] > 0.9);
}

#[test]
fn what_does_not_choke() {
    let open = note(0, 1_500, 46, 127);
    let closed = note(400, 1_000, 42, 127);
    let both = |heard: Vec<[f32; 2]>| heard[15_000][1] == 2.0;
    for swapped in [false, true] {
        assert!(!both(hats(&[open, closed], swapped, |_, _| {})));
        // Written on the same tick, both play.
        let closed_too = note(0, 1_500, 42, 127);
        assert!(both(hats(&[open, closed_too], swapped, |_, _| {})));
        // Another group, or none.
        for group in [4.0, 0.0] {
            let other = |w: &mut Write, [closed, _]: [NodeId; 2]| {
                w.find(closed).list.clear();
                row(w, closed, 1, 42.0, group);
            };
            assert!(both(hats(&[open, closed], swapped, other)));
        }
        // The first row with a key counts.
        let twice = |w: &mut Write, [closed, _]: [NodeId; 2]| {
            w.find(closed).list.clear();
            row(w, closed, 1, 42.0, 0.0);
            row(w, closed, 2, 42.0, 3.0);
        };
        assert!(both(hats(&[open, closed], swapped, twice)));
        // One that its own box doesn't play, whether it's out of range, or the box is off.
        let range = |w: &mut Write, [closed, _]: [NodeId; 2]| {
            w.find(closed).set = vec![("highest", still(41.0))];
        };
        assert_eq!(hats(&[open, closed], swapped, range)[15_000][1], 1.0);
        let off = |w: &mut Write, [closed, _]: [NodeId; 2]| w.find(closed).on = false;
        assert_eq!(hats(&[open, closed], swapped, off)[15_000][1], 1.0);
        // Once the range takes it in, it chokes.
        let moves = |w: &mut Write, [closed, _]: [NodeId; 2]| {
            let up = curve(&[(0, 41.0), (300, 42.0)], Then::Hold);
            w.find(closed).set = vec![("highest", up)];
        };
        assert!(!both(hats(&[open, closed], swapped, moves)));
        let moves = |w: &mut Write, [closed, _]: [NodeId; 2]| {
            let down = curve(&[(0, 43.0), (300, 42.0)], Then::Hold);
            w.find(closed).set = vec![("lowest", down), ("highest", still(42.0))];
        };
        assert!(!both(hats(&[open, closed], swapped, moves)));
        // And once it no longer does, it doesn't, so the open one plays on alone.
        let moves = |w: &mut Write, [closed, _]: [NodeId; 2]| {
            let away = curve(&[(0, 42.0), (300, 43.0)], Then::Hold);
            w.find(closed).set = vec![("lowest", away), ("highest", still(43.0))];
        };
        assert_eq!(hats(&[open, closed], swapped, moves)[15_000][1], 1.0);
    }
}

#[test]
fn a_box_on_another_track_chokes_nothing() {
    // The first one's rows have the second one's closed hat, but it isn't on that track.
    let mut w = Write::default();
    w.track();
    let other = w.notes_box(&[]);
    row(&mut w, other, 1, 42.0, 3.0);
    w.track();
    let notes = w.notes_box(&[]);
    let on = w.inside(notes, "test_count_up", &[("on", still(1.0))]);
    w.chain(&[on, notes]);
    row(&mut w, notes, 1, 46.0, 3.0);
    w.plays(once([note(0, 1_000, 46, 127), note(400, 1_000, 42, 127)]));
    let mix = w.node("in", &[]);
    w.chain(&[other, mix]);
    w.chain(&[notes, mix]);
    assert_eq!(w.hear(tempo(120.0), mix, START, 20_000)[15_000][1], 2.0);

    let mut w = Write::default();
    let mut boxes = vec![];
    for (at, key) in [(0, 46), (400, 42)] {
        w.track();
        let notes = w.notes_box(&[]);
        let on = w.inside(notes, "test_count_up", &[("on", still(1.0))]);
        w.chain(&[on, notes]);
        row(&mut w, notes, 1, key as f32, 3.0);
        w.plays(once([note(at, 1_000, key, 127)]));
        boxes.push(notes);
    }
    let mix = w.node("in", &[]);
    for notes in boxes {
        w.chain(&[notes, mix]);
    }
    assert_eq!(w.hear(tempo(120.0), mix, START, 20_000)[15_000][1], 2.0);
}

/// A recording that's 1 all through, this long, with a loop over the whole of it and a length in beats, in a box on its own.
fn round(w: &mut Write, notes: NodeId, rate: f32, long: usize) {
    let drum = sampler(w, notes, false);
    let audio = Arc::new(kit::Audio {
        rate,
        root: 60.0,
        beats: Some(0.5),
        loops: Some((0, long)),
        sound: vec![[1.0; 2]; long].into(),
    });
    w.find(drum).list[0].values[0] = EntryValue::Sample(Some(audio));
    w.chain(&[drum, notes]);
}

/// A note for every round of a looping recording. A round is 481 ticks, so it ends partway through a block.
#[test]
fn a_note_every_round_is_not_heard_twice_where_they_join() {
    let ticks = 481;
    for (rate, long) in [(48_000.0, 12_025), (44_100.0, 11_048)] {
        let mut w = Write::default();
        // An attack of 1 ms, as a new box has: the one here comes in ten times as fast.
        let notes = w.node("notes", &[("attack", still(1.0)), ("velocity", still(0.0))]);
        round(&mut w, notes, rate, long);
        let each = [0, 1, 2].map(|n| note(n * ticks, ticks, 60, 127));
        w.plays(once(each));
        let heard = w.hear(tempo(120.0), notes, START, 40_000);
        let rounds = &heard[100..3 * ticks as usize * 25 - 100];
        let (least, most) = rounds.iter().fold((2.0f32, 0.0f32), |(least, most), x| {
            (least.min(x[0]), most.max(x[0]))
        });
        assert!(
            least > 0.95 && most < 1.2,
            "at {rate}: from {least} to {most}"
        );
    }
}

#[test]
fn a_short_note_plays_a_looping_recording_to_the_end_once() {
    for (long_note, is_over) in [(10, true), (2_000, false)] {
        let mut w = Write::default();
        let notes = to_the_end(&mut w);
        round(&mut w, notes, 48_000.0, LONG);
        w.plays(once([note(0, long_note, 60, 127)]));
        let heard = w.hear(tempo(120.0), notes, START, 40_000);
        assert!((100..LONG).all(|i| (heard[i][0] - 1.0).abs() < 1e-5));
        let after = last(&heard);
        assert_eq!(after < LONG + 300, is_over, "{long_note} ticks: {after}");
    }
}

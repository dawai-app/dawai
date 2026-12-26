//! Notes that somebody tries: beside a song that plays, and while it stands still.
use common::notes::{note, once};
use common::*;
use engine::*;
use time::*;

mod common;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};
/// Two seconds of the song, over and over.
const ROUND: Start = Start {
    at: Ticks(0),
    round: Some((Ticks(0), Ticks(3_840))),
};
/// A fade on a block's edge, and what 20 ms of release take.
const EDGE: usize = 64;
const RELEASE: usize = 960 + EDGE;

/// A box that says on the left which keys it plays, all added up, and on the right for how long each has gone on.
fn plan(set: &[(&'static str, Set)], notes: Vec<Note>) -> (Plan, NodeId) {
    let mut w = Write::default();
    let notes_box = w.notes_box(set);
    let key = w.inside(notes_box, "test_key", &[]);
    w.chain(&[key, notes_box]);
    w.plays(once(notes));
    (w.plan(tempo(120.0), notes_box), notes_box)
}

fn tries<'a>(at: usize, node: NodeId, key: u8, number: u64) -> Ask<'a> {
    let ask = move |remote: &mut Remote| remote.try_note(node, (key, 127), number).unwrap();
    (at, Box::new(ask))
}

fn lets_go<'a>(at: usize, number: u64) -> Ask<'a> {
    let ask = move |remote: &mut Remote| remote.let_go_of_note(number).unwrap();
    (at, Box::new(ask))
}

/// Many notes, close together and over each other.
fn busy() -> Vec<Note> {
    let all = (0..60).map(|i| note(i * 61, 60 + i % 7 * 40, 40 + (i * 5 % 24) as u8, 100));
    all.collect()
}

fn left(sound: &[[f32; 2]]) -> Vec<f32> {
    sound.iter().map(|x| x[0]).collect()
}

/// A player whose song stands still, played for so many samples with these asks on the way.
fn stands(plan: Plan) -> (Player, Remote) {
    Player::standing(Ready::new(plan, RATE).unwrap(), START).unwrap()
}

fn fill(player: &mut Player, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![[0.0; 2]; samples];
    let before = kit::CountMemory::uses();
    player.fill(&mut sound);
    assert_eq!(before, kit::CountMemory::uses(), "it reserves or frees");
    sound
}

/// With every voice taken, in Mono and in Legato, and on both sides of where the bars come round.
#[test]
fn beside_the_song_only_the_tried_note_differs() {
    for (play, voices) in [(0.0, 2.0), (0.0, 16.0), (1.0, 16.0), (2.0, 16.0)] {
        let set = [("play", Set::Still(play)), ("voices", Set::Still(voices))];
        let (plan, notes) = plan(&set, busy());
        let without = play_on(plan.clone(), ROUND, &[], 200_000);
        assert!(without.iter().any(|x| x[0] > 0.0), "the song plays");
        for (from, to) in [(20_000, 60_000), (90_000, 95_000), (97_000, 120_000)] {
            let asks = [tries(from, notes, 100, 1), lets_go(to, 1)];
            let with = play_on(plan.clone(), ROUND, &asks, 200_000);
            assert!(with[..from] == without[..from]);
            let after = to + RELEASE;
            // The voices can be added up in another order, so the last digits differ.
            for (a, b) in with[after..].iter().zip(&without[after..]) {
                near(a[0], b[0], 0.001);
            }
            for i in from + EDGE..to {
                near(with[i][0] - without[i][0], 100.0, 0.01);
            }
        }
    }
}

#[test]
fn a_tried_note_ends_no_others_in_its_choke_group_and_isnt_ended_by_them() {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let key = w.inside(notes, "test_key", &[]);
    w.chain(&[key, notes]);
    let row = |id, key: f32| Entry {
        id,
        values: vec![
            EntryValue::Text("Hat".into()),
            EntryValue::Number(key),
            EntryValue::Number(1.0),
        ],
    };
    w.find(notes).list.extend([row(1, 42.0), row(2, 46.0)]);
    // One hat until sample 10,000, and then the other.
    w.plays(once([note(40, 1_800, 46, 127), note(400, 600, 42, 127)]));
    let plan = w.plan(tempo(120.0), notes);
    let without = play_on(plan.clone(), START, &[], 40_000);
    let asks = [tries(5_000, notes, 42, 1), lets_go(20_000, 1)];
    let with = play_on(plan, START, &asks, 40_000);
    for i in 5_000 + EDGE..20_000 {
        near(with[i][0] - without[i][0], 42.0, 0.01);
    }
    near(without[9_000][0], 46.0, 0.01);
    near(without[15_000][0], 42.0, 0.01);
}

/// What's outside the box follows the song's notes while it plays, and the tried one while it stands still.
#[test]
fn a_node_outside_a_box_only_hears_of_it_while_the_song_stands_still() {
    let mut w = Write::default();
    let outside = w.node("test_key", &[]);
    w.plays(once([note(0, 400, 50, 127)]));
    let plan = w.plan(tempo(120.0), outside);
    let asks = [tries(2_000, outside, 70, 1), lets_go(8_000, 1)];
    let with = play_on(plan.clone(), START, &asks, 12_000);
    assert!(with == play_on(plan.clone(), START, &[], 12_000));
    let (mut player, mut remote) = stands(plan);
    fill(&mut player, 1_000);
    remote.try_note(outside, (70, 127), 1).unwrap();
    near(fill(&mut player, 1_000)[500][0], 70.0, 0.01);
}

#[test]
fn while_the_song_stands_still_only_the_tried_note_is_heard() {
    let (plan, notes) = plan(&[], busy());
    let (mut player, mut remote) = stands(plan);
    assert!(fill(&mut player, 10_000).iter().all(|x| x[0] == 0.0));
    let at = remote.next();
    remote.try_note(notes, (60, 127), 1).unwrap();
    let held = left(&fill(&mut player, 20_000));
    assert!(held[EDGE..].iter().all(|x| (x - 60.0).abs() < 0.01));
    remote.try_note(notes, (72, 127), 2).unwrap();
    let both = left(&fill(&mut player, 5_000));
    assert!(both[EDGE..].iter().all(|x| (x - 132.0).abs() < 0.01));
    // Each has its own end, and one that's over is let go of in vain.
    remote.let_go_of_note(1).unwrap();
    remote.let_go_of_note(1).unwrap();
    let one = left(&fill(&mut player, 5_000));
    assert!(one[RELEASE..].iter().all(|x| (x - 72.0).abs() < 0.01));
    remote.let_go_of_note(2).unwrap();
    let none = left(&fill(&mut player, 5_000));
    assert!(none[RELEASE..].iter().all(|x| *x == 0.0));
    assert_eq!(remote.next(), at, "the song stays where it is");
}

/// The next Play is the same as if nobody had tried anything.
#[test]
fn the_song_begins_as_if_nothing_had_been_tried() {
    let begins = |tried: bool| {
        // Legato and a glide go by the note before.
        let set = [
            ("play", Set::Still(2.0)),
            ("glide", Set::Still(100.0)),
            ("release", Set::Still(500.0)),
        ];
        let (plan, notes) = plan(&set, busy());
        let (mut player, mut remote) = stands(plan.clone());
        if tried {
            remote.try_note(notes, (90, 127), 1).unwrap();
        }
        fill(&mut player, 10_000);
        remote.let_go_of_note(1).unwrap();
        fill(&mut player, 86_000);
        let map = tempo(120.0);
        let course = Course::begin(Ticks(0), None, (96_000, Ticks(0)), &map, RATE as f64);
        remote.begin_again(plan, course, &[]).unwrap();
        left(&fill(&mut player, 48_000))
    };
    let without = begins(false);
    assert!(without.iter().any(|x| *x > 0.0));
    assert!(begins(true) == without);
}

/// An edit while the key is down: with another setting it goes on, and with another patch in the box it ends.
#[test]
fn another_plan_only_ends_it_if_its_box_goes() {
    for is_playing in [false, true] {
        let (first, notes) = plan(&[], vec![]);
        let (second, _) = plan(&[("decay", Set::Still(500.0))], vec![]);
        let gives = |remote: &mut Remote, plan: Plan| match is_playing {
            true => remote.change(plan, When::Now, &[]),
            false => remote.change_standing(plan, Ticks(0), When::Now, &[]),
        };
        let (mut player, mut remote) = match is_playing {
            true => Player::new(Ready::new(first, RATE).unwrap(), START).unwrap(),
            false => stands(first),
        };
        fill(&mut player, 3_200);
        remote.try_note(notes, (60, 127), 1).unwrap();
        fill(&mut player, 3_200);
        gives(&mut remote, second).unwrap();
        let on = fill(&mut player, 9_600);
        for (i, x) in on.iter().enumerate() {
            near(x[0], 60.0, 0.01);
            near(x[1], (3_200 + i + 1) as f32, 0.5);
        }
        let mut w = Write::default();
        let gone = w.node("in", &[]);
        gives(&mut remote, w.plan(tempo(120.0), gone)).unwrap();
        let off = left(&fill(&mut player, 9_600));
        assert!(off[4_800..].iter().all(|x| *x == 0.0), "{is_playing}");
    }
}

/// While stopped, a note waits for the plan that was asked for before it, so it's heard through the track as it is now.
#[test]
fn a_note_is_heard_through_the_plan_that_was_asked_for_before_it() {
    let mut w = Write::default();
    let other = w.node("in", &[]);
    let (mut player, mut remote) = stands(w.plan(tempo(120.0), other));
    fill(&mut player, 3_200);
    let (plan, notes) = plan(&[], busy());
    let at = Ticks(0);
    remote.change_standing(plan, at, When::Now, &[]).unwrap();
    remote.try_note(notes, (60, 127), 1).unwrap();
    let heard = left(&fill(&mut player, 9_600));
    assert!(heard[4_800..].iter().all(|x| (x - 60.0).abs() < 0.01));
}

/// Whoever lets go can be gone, or its message lost.
#[test]
fn nobody_lets_go_and_it_ends_after_30_seconds() {
    // One that plays to its end, whose sound has none.
    for until in [0.0, 1.0] {
        let mut w = Write::default();
        let notes = w.notes_box(&[("until", Set::Still(until))]);
        let told = w.inside(notes, "test_told", &[]);
        w.chain(&[told, notes]);
        let plan = w.plan(tempo(120.0), notes);
        let asks = [tries(0, notes, 60, 1)];
        let heard = play_on(plan, START, &asks, 31 * RATE as usize);
        // Whether it's held is on the right.
        let heard: Vec<_> = heard.iter().map(|x| x[1]).collect();
        let end = 30 * RATE as usize;
        assert!(heard[EDGE..end - EDGE].iter().all(|x| *x == 1.0));
        assert!(heard[end + RELEASE..].iter().all(|x| *x == 0.0), "{until}");
    }
}

#[test]
fn all_of_them_end_at_once_also_those_that_play_to_their_end() {
    let mut w = Write::default();
    let notes = w.notes_box(&[("until", Set::Still(1.0))]);
    let ends_later = w.inside(notes, "test_ends", &[("blocks", Set::Still(512.0))]);
    w.chain(&[ends_later, notes]);
    let plan = w.plan(tempo(120.0), notes);
    let ends = |remote: &mut Remote| remote.end_tried(None).unwrap();
    let asks = [
        tries(1_000, notes, 60, 1),
        lets_go(2_000, 1),
        tries(3_000, notes, 61, 2),
        (9_000, Box::new(ends) as Box<dyn Fn(&mut Remote)>),
    ];
    let heard = left(&play_on(plan, START, &asks, 12_000));
    near(heard[8_000], 2.0, 0.01);
    assert!(heard[9_000 + RELEASE..].iter().all(|x| *x == 0.0));
}

#[test]
fn a_box_plays_eight_at_once_and_one_in_mono() {
    for (play, most) in [(0.0, 8), (1.0, 1), (2.0, 1)] {
        let (plan, notes) = plan(&[("play", Set::Still(play))], vec![]);
        let asks: Vec<_> = (0..12)
            .map(|i| tries(1_000 * (i + 1), notes, 60, i as u64 + 1))
            .collect();
        let heard = left(&play_on(plan, START, &asks, 20_000));
        near(heard[19_000], 60.0 * most as f32, 0.01);
    }
}

/// A device that's being opened asks for nothing for a while, and whoever hears nothing presses again.
#[test]
fn many_taps_before_the_first_block_are_no_louder_than_one() {
    let mut w = Write::default();
    let notes = w.notes_box(&[("until", Set::Still(1.0))]);
    let ends_later = w.inside(notes, "test_ends", &[("blocks", Set::Still(512.0))]);
    w.chain(&[ends_later, notes]);
    let plan = w.plan(tempo(120.0), notes);
    let loudest = |taps: u64, held: u64| {
        let (mut player, mut remote) = stands(plan.clone());
        for number in 1..=taps {
            remote.try_note(notes, (60, 127), number).unwrap();
            remote.let_go_of_note(number).unwrap();
        }
        for number in taps + 1..=taps + held {
            remote.try_note(notes, (60, 127), number).unwrap();
        }
        let heard = left(&fill(&mut player, 9_600));
        heard.into_iter().fold(0.0, f32::max)
    };
    near(loudest(1, 0), 1.0, 0.01);
    near(loudest(8, 0), 1.0, 0.01);
    // Keys that are still down are all heard, and only they.
    near(loudest(8, 2), 2.0, 0.01);
}

/// A box takes no more than eight for one block, so those that fill the line are for a track that isn't there.
#[test]
fn a_note_that_was_let_go_before_it_began_never_hangs_however_many_wait() {
    let (plan, notes) = plan(&[], vec![]);
    let other = NodeId(notes.0 + 1_000);
    for before in 0..80 {
        let (mut player, mut remote) = stands(plan.clone());
        // One stays down, so what waits is never only pairs.
        remote.try_note(other, (60, 127), 1).unwrap();
        for number in 2..before + 2 {
            remote.try_note(other, (60, 127), number).unwrap();
            remote.let_go_of_note(number).unwrap();
        }
        remote.try_note(notes, (61, 127), 100).unwrap();
        remote.let_go_of_note(100).unwrap();
        let over = left(&fill(&mut player, 4_800));
        assert!(over[RELEASE..].iter().all(|x| *x == 0.0), "{before}");
    }
}

/// Somebody goes elsewhere while the song is stopped. The next note has the automation of that place, and the next Play is what it
/// would have been.
#[test]
fn after_a_jump_while_stopped_a_note_is_heard_as_it_is_there() {
    let plan = || {
        let mut w = Write::default();
        // Quiet in the first bar, and at its own level after that.
        let level = curve(&[(0, -40.0), (1_920, 0.0)], Then::Hold);
        let notes = w.notes_box(&[]);
        let key = w.inside(notes, "test_key", &[]);
        let level = w.node("level", &[("level", level)]);
        w.chain(&[key, notes]);
        w.chain(&[notes, level]);
        w.plays(once(busy()));
        (w.plan(tempo(120.0), level), notes)
    };
    let (first, notes) = plan();
    let (mut player, mut remote) = stands(first);
    fill(&mut player, 3_200);
    remote.try_note(notes, (60, 127), 1).unwrap();
    let before = left(&fill(&mut player, 9_600));
    near(before[9_000], 0.6, 0.01);
    remote.let_go_of_note(1).unwrap();
    fill(&mut player, 9_600);
    // To the second bar, and back.
    for (number, at, heard) in [(2, 2_000, 60.0), (3, 100, 0.6)] {
        remote
            .change_standing(plan().0, Ticks(at), When::Now, &[])
            .unwrap();
        remote.try_note(notes, (60, 127), number).unwrap();
        let there = left(&fill(&mut player, 9_600));
        near(there[9_000], heard, 0.02);
        let most = there.iter().fold(0.0, |most, x| x.max(most));
        assert!(most < heard * 1.02, "never louder on the way: {most}");
        remote.let_go_of_note(number).unwrap();
        fill(&mut player, 9_600);
    }
    let begins = |remote: &mut Remote| {
        let map = tempo(120.0);
        let course = Course::begin(Ticks(2_000), None, (60_800, Ticks(0)), &map, RATE as f64);
        remote.begin_again(plan().0, course, &[]).unwrap();
    };
    begins(&mut remote);
    let with = left(&fill(&mut player, 48_000));
    let (mut player, mut remote) = stands(plan().0);
    fill(&mut player, 60_800);
    begins(&mut remote);
    let without = left(&fill(&mut player, 48_000));
    assert!(without.iter().any(|x| *x > 1.0));
    for (a, b) in with.iter().zip(&without) {
        near(*a, *b, 0.01);
    }
}

/// A player that begins with the song standing still: automation counts right from the first key, wherever it is, how late that
/// node runs and wherever the song stands, also in the middle of a line. And then the song begins as if it had played from there.
#[test]
fn where_the_song_stands_still_a_note_has_the_automation_of_that_place() {
    let plan = |place: &str, late: &str, notes: Vec<Note>| {
        let mut w = Write::default();
        let goes_up = |is: &str| match is == place {
            true => vec![("level", curve(&[(0, -40.0), (1_920, 0.0)], Then::Line))],
            false => vec![],
        };
        let notes_box = w.notes_box(&[]);
        let key = w.inside(notes_box, "test_key", &[]);
        let inside = w.inside(notes_box, "level", &goes_up("box"));
        let late = w.node(late, &[]);
        let track = w.node("level", &goes_up("track"));
        w.plays(once(notes));
        w.track();
        let master = w.node("level", &goes_up("master"));
        w.chain(&[key, inside, notes_box]);
        w.chain(&[notes_box, late, track, master]);
        (w.plan(tempo(120.0), master), notes_box)
    };
    for place in ["box", "track", "master"] {
        // On time, and 4 blocks and a half late.
        for late in ["in", "test_late"] {
            for at in [0, 960, 1_920].map(Ticks) {
                let which = format!("{place}, {late}, {at:?}");
                let start = Start { at, round: None };
                let make = |notes| Ready::new(plan(place, late, notes).0, RATE).unwrap();
                let notes = plan(place, late, vec![]).1;
                // What it is there when the song plays: soon after its start, as a line goes on.
                let (mut player, mut remote) = Player::new(make(vec![]), start).unwrap();
                remote.try_note(notes, (60, 127), 1).unwrap();
                let there = left(&fill(&mut player, 480))[479];

                let (mut player, mut remote) = Player::standing(make(busy()), start).unwrap();
                remote.try_note(notes, (60, 127), 1).unwrap();
                let heard = left(&fill(&mut player, 9_600));
                near(heard[9_000] / there, 1.0, 0.06);
                let most = heard.iter().fold(0.0, |most, x| x.max(most));
                assert!(most < there * 1.02, "{which}: {most} and {there}");
                remote.let_go_of_note(1).unwrap();
                fill(&mut player, 48_000);

                let map = tempo(120.0);
                let course = Course::begin(at, None, (57_600, Ticks(0)), &map, RATE as f64);
                let next = plan(place, late, busy()).0;
                remote.begin_again(next, course, &[]).unwrap();
                let song = left(&fill(&mut player, 24_000));
                let (mut player, _remote) = Player::new(make(busy()), start).unwrap();
                let as_ever = left(&fill(&mut player, 24_000));
                assert!(as_ever.iter().any(|x| *x > 0.1), "{which}");
                for (i, (a, b)) in song.iter().zip(&as_ever).enumerate() {
                    let fair = b.abs().max(1.0) * 0.01;
                    assert!((a - b).abs() <= fair, "{which}, {i}: {a} and {b}");
                }
            }
        }
    }
}

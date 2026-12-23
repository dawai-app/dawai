//! What moves a voice, what leaves it, and what happens when the song jumps, stops or a node fails.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// Where the first note of many tests begins: tick 41 is sample 1,025, one into a block.
const AT: i64 = 41;
const ON: usize = 1_025;

#[test]
fn a_note_begins_with_its_settings_where_they_are_then() {
    let told = |at: i64, set: &Set| {
        let x = [("x", set.clone())];
        let one = once([note(at, 400, 60, 127)]);
        play(&[], &[("test_semitones", &x)], one, START, 24_000)
    };
    // It goes up by 48 in 24,000 samples.
    let up = curve(&[(0, 0.0), (960, 48.0)], Then::Line);
    for at in 300..332 {
        let heard = told(at, &up);
        let on = at as usize * 25;
        for i in 5..2_000 {
            // Up to a block behind the song, and never ahead of it. A line within a block counts from 1.
            let behind = (on + i + 1) as f32 - heard[on + i][0] * 500.0;
            assert!((-0.1..32.1).contains(&behind), "{behind} samples at {i}");
        }
    }
    // A step on the very tick it begins: it has the new value from its first sample.
    let step = curve(&[(0, 5.0), (316, -7.0)], Then::Hold);
    let heard = told(316, &step);
    assert!(heard[316 * 25 + 5..][..5_000].iter().all(|x| x[0] == -7.0));
    let heard = told(200, &step);
    assert_eq!(heard[290 * 25][0], 5.0);
    assert_eq!(heard[318 * 25 + 32][0], -7.0);
}

#[test]
fn a_switch_has_changed_for_a_note_that_begins_with_it() {
    for at in 300..332 {
        let on = [("on", curve(&[(0, 0.0), (at, 1.0)], Then::Hold))];
        let one = once([note(at, 400, 60, 127)]);
        let heard = play(&[], &[("test_count_up", &on)], one, START, 12_000);
        let on = at as usize * 25;
        assert!(heard[on + 5..][..400].iter().all(|x| x[1] == 1.0));
    }
}

/// The settings of an envelope that rises for 2,400 samples and stays there.
fn rises() -> [(&'static str, Set); 2] {
    [("attack", Set::Still(50.0)), ("sustain", Set::Still(100.0))]
}

#[test]
fn a_control_in_the_box_moves_each_voice_by_itself() {
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let probe = w.inside(notes, "test_semitones", &[]);
    let envelope = w.inside(notes, "envelope", &rises());
    w.chain(&[probe, notes]);
    w.cable(envelope, probe, Goes::Setting("x", 12.0));
    // The second begins 1,200 samples later.
    w.plays(once([note(AT, 900, 60, 127), note(AT + 48, 900, 67, 127)]));
    let heard = w.hear(tempo(120.0), notes, START, 24_000);
    let rise = |i: usize| (i as f32 / 2_400.0).min(1.0) * 12.0;
    for i in 100..4_000 {
        let wanted = rise(i) + if i >= 1_200 { rise(i - 1_200) } else { 0.0 };
        near(heard[ON + i][0], wanted, 0.17);
    }
}

#[test]
fn a_control_that_leaves_the_box_follows_the_newest_note() {
    for fast in [true, false] {
        let mut w = Write::default();
        let outside = w.node("test_semitones", &[]);
        let notes = w.notes_box(&[]);
        let told = w.inside(notes, "test_told", &[]);
        let control = if fast {
            w.inside(notes, "envelope", &rises())
        } else {
            let follow = w.inside(notes, "test_follow", &[]);
            w.chain(&[told, follow]);
            follow
        };
        w.chain(&[told, notes]);
        w.cable(control, outside, Goes::Setting("x", 10.0));
        w.plays(once([note(AT, 400, 60, 127), note(AT + 240, 100, 64, 127)]));
        let heard = w.hear(tempo(120.0), outside, START, 24_000);
        assert!(heard[..1_000].iter().all(|x| x[0] == 0.0));
        // The other one gives the note's age in beats, which are 24,000 samples.
        let one = |i: usize| match fast {
            true => (i as f32 / 2_400.0).min(1.0) * 10.0,
            false => i as f32 / 2_400.0,
        };
        for i in (64..5_900).chain(6_100..8_000) {
            let wanted = one(if i < 6_000 { i } else { i - 6_000 });
            near(heard[ON + i][0], wanted, 0.2);
        }
        // Once that note is over, it stays where it was, though the first one is still held.
        assert_eq!(heard[15_000][0], heard[23_990][0]);
    }
}

#[test]
fn going_back_lets_go_and_what_is_held_there_plays() {
    // The loop goes from 960 to 2,000. One note is held as it ends, and one began before its start.
    let notes = once([note(900, 200, 60, 127), note(1_900, 700, 62, 127)]);
    let start = Start {
        at: Ticks(960),
        round: Some((Ticks(960), Ticks(2_000))),
    };
    let release = [("release", Set::Still(50.0))];
    let heard = play(&release, &[("test_told", &[])], notes, start, 60_000);
    // It starts partway: 60 ticks into the first note, which is held for 140 more.
    near(heard[5][0], 60.0 / 960.0, 1e-3);
    assert_eq!([heard[5][1], heard[3_400][1]], [3.0, 1.0]);
    assert!(heard[3_540][1] < 1.0);
    assert_eq!(heard[6_000][1], 0.0);
    let back = 1_040 * 25;
    assert_eq!(heard[back - 5][1], 1.0);
    // The one that's let go fades, with its age going on, while the first begins again.
    let ages = heard[back + 40..back + 2_300].windows(2);
    let most = ages.map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
    assert!(most < 1e-3, "an age jumped by {most}");
    near(heard[back + 2_460][0], (60.0 + 98.4) / 960.0, 1e-3);
    assert_eq!(heard[back + 2_460][1], 1.0);
    // The new one starts, which is 3, beside the old. A jump would be 4 more.
    assert!(heard.iter().all(|x| x[1] <= 4.0), "it was told of a jump");
}

#[test]
fn stopping_lets_go_and_what_rings_goes_on() {
    let mut w = Write::default();
    let notes = w.notes_box(&[("release", Set::Still(200.0))]);
    let node = w.inside(notes, "test_told", &[]);
    let late = w.node("test_later", &[]);
    let place = w.node("test_place", &[("cycle", Set::Still(1_024.0))]);
    w.chain(&[node, notes, late, place]);
    w.plays(once((0..80).map(|i| note(i * 240, 230, 60, 127))));
    let ready = Ready::new(w.plan(tempo(120.0), place), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, START).unwrap();
    let mut sound = vec![[0.0; 2]; 48_000];
    player.fill(&mut sound[..12_800]);
    remote.stop().unwrap();
    let uses = kit::CountMemory::uses();
    player.fill(&mut sound[12_800..]);
    assert_eq!(
        kit::CountMemory::uses(),
        uses,
        "it reserves or frees memory"
    );
    // The left side is where the song is, and the right side is what the note is told.
    let end = sound[47_999][0];
    let stopped = sound.iter().position(|x| x[0] == end).unwrap();
    assert!((12_800..13_700).contains(&stopped), "{stopped}");
    assert!(sound[400..].windows(2).all(|w| w[1][0] >= w[0][0]));
    let held = sound.iter().rposition(|x| x[1] >= 0.99).unwrap();
    assert!((12_800..13_700).contains(&held), "{held}");
    // 200 ms is 9,600 samples.
    assert!(sound[held + 4_000][1] == 0.0, "it's told it was let go");
}

#[test]
fn a_saw_outside_a_box_carries_on_through_a_new_note() {
    let sound = |notes: &[Note]| {
        let mut w = Write::default();
        let saw = w.node("saw", &[]);
        w.plays(once(notes.iter().copied()));
        w.hear(tempo(120.0), saw, START, 48_000)
    };
    let one = sound(&[note(0, 1_900, 57, 100)]);
    let two = sound(&[note(0, 641, 57, 100), note(641, 1_259, 57, 90)]);
    assert!(one.iter().any(|x| x[0] > 0.3));
    assert!(one == two, "the second note is heard to begin");
    // It follows the newest note, though the one before is still held.
    let other = sound(&[note(0, 1_900, 57, 100), note(641, 100, 69, 100)]);
    let until = 641 * 25 - 32;
    assert!(one[..until] == other[..until]);
    let rises = |sound: &[[f32; 2]]| {
        let pairs = sound[24_000..].windows(2);
        pairs.filter(|w| w[0][0] < 0.0 && w[1][0] >= 0.0).count()
    };
    assert!((109..=111).contains(&rises(&one)) && (219..=221).contains(&rises(&other)));
}

#[test]
fn a_node_outside_a_box_is_told_of_the_newest_note() {
    let mut w = Write::default();
    let told = w.node("test_told", &[]);
    w.plays(once([note(AT, 400, 57, 100), note(400, 40, 60, 100)]));
    let heard = w.hear(tempo(120.0), told, START, 20_000);
    // The song's start is a jump. From then on it's by the block.
    for (i, right) in [
        (0, 4.0),
        (500, 0.0),
        (1_024, 3.0),
        (1_055, 3.0),
        (1_056, 1.0),
        (9_980, 1.0),
        (10_000, 3.0),
        (10_100, 1.0),
        (10_990, 1.0),
        (11_100, 0.0),
    ] {
        assert_eq!(heard[i][1], right, "at {i}");
    }
    near(heard[10_000][0], 10_001.0 / 24_000.0, 1e-5); // its age is the song's place
}

#[test]
fn luck_belongs_to_the_note_and_the_box_and_random_numbers_to_the_node() {
    // The second of these nodes is heard, or the first.
    let sound = |which: usize| {
        let mut w = Write::default();
        let notes = w.notes_box(&[]);
        let nodes = ["test_lucky"; 2].map(|is| w.inside(notes, is, &[]));
        w.chain(&[nodes[which], notes]);
        w.plays(vec![Pattern {
            from: Ticks(0),
            to: None,
            round: Ticks(200),
            into: Ticks(0),
            notes: [note(10, 50, 60, 100), note(110, 50, 61, 100)].into(),
        }]);
        w.hear(tempo(120.0), notes, START, 24_000)
    };
    let heard = sound(0);
    assert!(heard == sound(0), "it isn't the same every time");
    // Two notes, each time round.
    let at = [10, 110, 210, 310, 410].map(|tick| tick * 25 + 300);
    let luck = at.map(|i| heard[i][0]);
    for (i, a) in luck.iter().enumerate() {
        assert!(*a > 0.0 && *a < 1.0 && !luck[..i].contains(a), "{luck:?}");
    }
    let other = sound(1);
    for i in at {
        assert_eq!(
            heard[i][0], other[i][0],
            "one note's luck is the same for all"
        );
        assert_eq!(heard[i][0], heard[i + 600][0]);
        assert!(heard[i][1] != other[i][1] && heard[i][1] != heard[i + 600][1]);
    }
}

#[test]
fn sound_that_is_late_in_a_box_is_evened_out() {
    // One way through something late and one straight there, in the box, and a click beside it.
    let mut w = Write::default();
    let notes = w.notes_box(&[]);
    let ping = w.inside(notes, "test_ping", &[]);
    let late = w.inside(notes, "test_late", &[]);
    let mix = w.node("in", &[]);
    let click = w.node("test_click", &[("hit", changes([AT, AT + 401]))]);
    w.chain(&[ping, late, notes, mix]);
    w.chain(&[ping, notes]);
    w.chain(&[click, mix]);
    let two = [note(AT, 100, 60, 127), note(AT + 401, 100, 62, 127)];
    w.plays(once(two));
    let ready = Ready::new(w.plan(tempo(120.0), mix), RATE).unwrap();
    assert_eq!(ready.late(), 160); // 144, in whole blocks
    let mut sound = vec![];
    render(ready, START, 24_000, |p| sound.extend_from_slice(p)).unwrap();
    let loud = sound.iter().enumerate().filter(|(_, x)| x[0] > 0.01);
    let loud: Vec<_> = loud.map(|(i, x)| (i, x[0])).collect();
    let on = ON + 401 * 25;
    assert_eq!(loud, [(ON, 1.0), (ON + 10, 2.0), (on, 1.0), (on + 10, 2.0)]);
}

#[test]
fn a_node_that_fails_in_a_box_is_switched_off_for_every_voice() {
    for how in [NOT_A_NUMBER, STOPS] {
        let mut w = Write::default();
        let notes = w.notes_box(&[("voices", Set::Still(20.0))]);
        let count = w.inside(notes, "test_count_up", &[("on", Set::Still(1.0))]);
        let breaks = w.inside(notes, "test_breaks", &[("how", breaks_at(500, how))]);
        w.chain(&[count, breaks, notes]);
        w.plays(once((0..12).map(|i| note(100, 900, 50 + i, 127))));
        let ready = Ready::new(w.plan(tempo(120.0), notes), RATE).unwrap();
        let mut sound = vec![];
        let failed = render(ready, START, 20_000, |p| sound.extend_from_slice(p)).unwrap();
        let failed: Vec<_> = failed.iter().map(|f| f.node).collect();
        assert_eq!(failed, [breaks]);
        // It only lets sound through, so with it gone round nothing changes.
        let after = &sound[2_600..19_000];
        assert!(after.iter().all(|x| (x[1] - 12.0).abs() < 0.001));
    }
}

#[test]
fn a_box_takes_all_its_settings_and_rows() {
    let mut w = Write::default();
    let still = Set::Still;
    let set = [
        ("play", still(2.0)),
        ("glide", still(80.0)),
        ("until", still(1.0)),
    ];
    let notes = w.notes_box(&set);
    let ping = w.inside(notes, "test_ping", &[]);
    w.chain(&[ping, notes]);
    let row = |id, name: &str, note, choke| {
        let (name, number) = (EntryValue::Text(name.into()), EntryValue::Number);
        let values = vec![name, number(note), number(choke)];
        Entry { id, values }
    };
    let rows = [
        row(1, "Closed hat", 42.0, 1.0),
        row(2, "Open hat", 46.0, 1.0),
    ];
    w.find(notes).list.extend(rows);
    w.plays(once([note(AT, 100, 42, 127)]));
    let heard = w.hear(tempo(120.0), notes, START, 3_000);
    assert_eq!(heard.iter().filter(|x| x[0] == 1.0).count(), 1);
}

//! One example of each rule, with the words a person or an agent reads.
use song::*;
use time::Ticks;

mod common;
use common::{by, make, set};

/// A song with a track (t3), a clip in it (c4), a note in that (x5) and a wobbler node (n6).
fn song() -> Song {
    let mut song = Song::new(common::nodes());
    let ids = [Kind::Track, Kind::Clip, Kind::Note, Kind::Node].map(|kind| song.new_id(kind));
    let [track, clip, note, node] = ids;
    let steps = vec![
        make(track, "name=Bass colour=4 order=1.0"),
        make(clip, "in=t3 name=Answer loop=16q from=0q at=0q for=16q"),
        make(note, "in=c4 at=2.5q pitch=44 len=0.5q vel=96"),
        make(node, "in=t3 is=wobbler name=Wobble on=yes set.speed=800.0"),
    ];
    song.edit(steps, by("anna")).unwrap();
    song
}

fn refusal(song: &mut Song, step: Step) -> String {
    let before = song.records().clone();
    let refusal = song.edit(vec![step], by("anna")).unwrap_err();
    assert!(before == *song.records());
    refusal.to_string()
}

#[test]
fn a_refusal_says_where_what_and_how_to_fix_it() {
    let mut song = song();
    for (step, words) in [
        (
            set("x5", "velocity", "96"),
            "x5.velocity: a note has no 'velocity'. It can be one of: in, at, pitch, len, vel.",
        ),
        (
            set("x5", "vel", "140"),
            "x5.vel: it can't be 140. It can be a whole number from 1 to 127.",
        ),
        (
            set("x5", "in", "c99"),
            "x5.in: there's no c99. Name one that's there, or make it in the same edit.",
        ),
        (
            set("x5", "in", "t3"),
            "x5.in: it can't be t3, a track. It can be a clip.",
        ),
        (
            set("x5", "len", "0q"),
            "x5.len: it can't be 0. It's a length of time, above 0 and up to 10000000.",
        ),
        (
            set("n6", "set.wibble", "1.0"),
            "n6.set.wibble: \"wobbler\" has no such setting. It can be one of: speed, depth, shape, count, hold.",
        ),
        (
            set("n6", "set.speed", "30000.0"),
            "n6.set.speed: it can't be 30000. It can be a number from 0.1 to 20000.",
        ),
        (
            set("n6", "is", "nonsense"),
            "n6.is: there's no node called \"nonsense\". It can be one of: plain, wobbler, knob, sender, crate, tape.",
        ),
        (
            set("n6", "is", "plain"),
            "n6.set.speed: \"plain\" has no such setting. Leave it out: there's nothing to choose from.",
        ),
        (
            set("c4", "row", "r9"),
            "c4: a clip has to be in exactly one place. Give it only row, or only at and for.",
        ),
        (
            set("c4", "top", "4"),
            "c4.top: 'top' only goes with 'row'. Leave it out, or give both.",
        ),
        (
            Step::Remove(Id::MAIN),
            "main: the final mix can't be removed. Change its fields instead.",
        ),
        (
            Step::Remove("b1".parse().unwrap()),
            "b1: a song always has a tempo at the start. Change that one's other fields instead of moving or removing it.",
        ),
        (
            Step::Remove("x99".parse().unwrap()),
            "x99: there's no x99. Look at the song again for what's there.",
        ),
    ] {
        assert_eq!(refusal(&mut song, step), words);
    }
    let cable = song.new_id(Kind::Cable);
    for (fields, words) in [
        (
            "from=t3 to=n6 into=trigger",
            "w7.tap: a cable needs 'tap' when 'from' is a track. Give it a value.",
        ),
        (
            "from=t3 tap=raw to=n6 into=trigger amount=7.0",
            "w7.amount: a cable only has 'amount' when 'into' is a setting, not an input. Leave it out.",
        ),
        (
            "from=t3 tap=raw to=n6 into=shape amount=7.0",
            "w7.into: no cable can go into \"shape\" there. It can be one of: sound, trigger, speed, depth, count.",
        ),
    ] {
        assert_eq!(refusal(&mut song, make(cable, fields)), words);
    }
}

#[test]
fn removing_a_track_takes_everything_and_undo_brings_it_back() {
    let mut song = song();
    let [other, node, cable, curve, point] = [
        Kind::Track,
        Kind::Node,
        Kind::Cable,
        Kind::Curve,
        Kind::Point,
    ]
    .map(|k| song.new_id(k));
    let steps = vec![
        make(other, "name=Pads colour=1 order=2.0"),
        make(node, "in=t7 is=wobbler name=Pump on=yes"),
        make(cable, "from=t3 tap=raw to=n8 into=trigger"),
        make(curve, "in=c4 node=n6 setting=depth"),
        make(point, "in=v10 at=0q value=50.0 then=line"),
    ];
    song.edit(steps, by("agent")).unwrap();
    let before = song.records().clone();

    let bass = "t3".parse().unwrap();
    let removed = song
        .edit(vec![Step::Remove(bass)], by("anna"))
        .unwrap()
        .unwrap();
    // The other track and its node stay. The cable to it and the clip's curve don't.
    let left: Vec<_> = song
        .records()
        .iter()
        .map(|(id, _)| id.to_string())
        .collect();
    assert_eq!(left, ["song", "b1", "g2", "main", "t7", "n8"]);
    assert_eq!(
        song.change(removed).unwrap().lines,
        ["deleted the track Bass, with 1 clip, 1 note, 1 node, 1 cable, 1 curve, 1 point"]
    );

    song.undo(removed, by("anna")).unwrap();
    assert!(before == *song.records());
}

#[test]
fn a_sample_stays_while_its_used() {
    let mut song = song();
    let [sample, slice, tape] = [Kind::Sample, Kind::Entry, Kind::Node].map(|k| song.new_id(k));
    let steps = vec![
        make(
            sample,
            "name=Break file=ab12.wav rate=44100 frames=1000 channels=2",
        ),
        make(slice, "in=a7 list=slices set.at=999"),
        make(tape, "in=t3 is=tape name=Tape on=yes set.reel=a7"),
    ];
    song.edit(steps, by("anna")).unwrap();
    assert_eq!(
        refusal(&mut song, set("i8", "set.at", "1000")),
        "i8.set.at: it can't be 1000. It can be a whole number from 0 to 999."
    );
    // Making the sample shorter would leave the slice outside it.
    assert_eq!(
        refusal(&mut song, set("a7", "frames", "500")),
        "i8.set.at: it can't be 999. It can be a whole number from 0 to 499."
    );
    assert_eq!(
        refusal(&mut song, Step::Remove(sample)),
        "a7: it can't go while it's used by n9. Remove or change those too, in the same edit if you like."
    );
    // Not used any more, it takes its slices with it.
    let steps = vec![Step::Remove(sample), Step::clear(tape, "set.reel")];
    song.edit(steps, by("anna")).unwrap();
    assert!(song.records().get(slice).is_none());
}

#[test]
fn a_switch_has_no_line_through_it() {
    let mut song = song();
    let [curve, point] = [Kind::Curve, Kind::Point].map(|k| song.new_id(k));
    let steps = |then| {
        vec![
            make(curve, "node=n6 setting=hold"),
            make(point, &format!("in=v7 at=0q value=yes then={then}")),
        ]
    };
    let refusal = song
        .edit(steps("line"), by("anna"))
        .unwrap_err()
        .to_string();
    assert_eq!(
        refusal,
        "p8.then: it can't be \"line\". It can only be hold."
    );
    song.edit(steps("hold"), by("anna")).unwrap();
    // A curve can't turn to a setting that its points don't fit.
    let refusal = song
        .edit(vec![set("v7", "setting", "depth")], by("anna"))
        .unwrap_err();
    assert_eq!(refusal.id, Some(point));
}

#[test]
fn settings_are_rounded_and_times_are_not() {
    let mut song = song();
    let [x5, n6] = ["x5", "n6"].map(|id| id.parse::<Id>().unwrap());
    let steps = vec![
        Step::set(n6, "set.speed", 1234.5678),
        Step::set(x5, "at", Ticks(1_234_567)),
    ];
    song.edit(steps, by("anna")).unwrap();
    assert_eq!(song.records().value(n6, "set.speed"), Some(1234.57.into()));
    assert_eq!(
        song.records().value(x5, "at"),
        Some(Ticks(1_234_567).into())
    );
    // The same once rounded, so nothing changes and there's nothing to undo.
    let again = song.edit(vec![Step::set(n6, "set.speed", 1234.5681)], by("anna"));
    assert_eq!(again, Ok(None));
    // There's always room between two tracks.
    let bass = "t3".parse().unwrap();
    song.edit(vec![Step::set(bass, "order", 1.000_000_001)], by("anna"))
        .unwrap();
    assert_eq!(
        song.records().value(bass, "order"),
        Some(1.000_000_001.into())
    );
    // A setting nobody has set is where it starts.
    song.edit(vec![Step::clear(n6, "set.speed")], by("anna"))
        .unwrap();
    assert_eq!(song.records().get(n6).unwrap().get("set.speed"), None);
    assert_eq!(song.records().value(n6, "set.speed"), Some(800.0.into()));
}

/// Many programs write 900.0 as 900, and JavaScript always does.
#[test]
fn a_whole_number_is_a_number_where_a_number_goes() {
    let mut song = song();
    let n6: Id = "n6".parse().unwrap();
    let whole = |field: &'static str, to: i64| vec![Step::set(n6, field, to)];
    song.edit(whole("set.speed", 900), by("anna")).unwrap();
    assert_eq!(song.records().value(n6, "set.speed"), Some(900.0.into()));
    // It's what was there already, so nothing changed.
    assert_eq!(song.edit(whole("set.speed", 900), by("anna")), Ok(None));
    // A count stays a count.
    song.edit(whole("set.count", 5), by("anna")).unwrap();
    assert_eq!(song.records().value(n6, "set.count"), Some(5i64.into()));
    let bass: Id = "t3".parse().unwrap();
    song.edit(vec![Step::set(bass, "order", 7i64)], by("anna"))
        .unwrap();
    assert_eq!(song.records().value(bass, "order"), Some(7.0.into()));

    // What a point's value may be hangs on its curve, which can come later in the same step.
    let [curve, first, second] =
        [Kind::Curve, Kind::Point, Kind::Point].map(|kind| song.new_id(kind));
    let point = |id, at: i64, setting: &[(&'static str, Value)]| {
        let own = [("at", Ticks(at).into()), ("then", "hold".into())];
        Step::make(id, setting.iter().cloned().chain(own))
    };
    let steps = vec![
        Step::make(
            curve,
            [("node", Value::Id(n6)), ("setting", "speed".into())],
        ),
        point(first, 0, &[("value", 400i64.into()), ("in", curve.into())]),
        point(
            second,
            960,
            &[("in", curve.into()), ("value", 1_234_567i64.into())],
        ),
    ];
    let refusal = song.edit(steps.clone(), by("anna")).unwrap_err();
    assert_eq!(
        refusal.id,
        Some(second),
        "it's too much, but it is a number"
    );
    song.edit(steps[..2].to_vec(), by("anna")).unwrap();
    assert_eq!(song.records().value(first, "value"), Some(400.0.into()));
}

#[test]
fn a_refusal_says_what_the_thing_is_called() {
    let mut song = song();
    let name = |song: &mut Song, steps| song.edit(steps, by("anna")).unwrap_err().name;
    let speed = vec![set("n6", "set.speed", "-1.0")];
    assert_eq!(name(&mut song, speed).as_deref(), Some("Bass Speed"));
    // Something new goes by the name it would have had, and where.
    let clip = song.new_id(Kind::Clip);
    let steps = vec![make(clip, "in=t3 name=Reply loop=4q from=0q at=8q for=4q")];
    let refusal = song.edit(steps, by("anna")).unwrap_err();
    assert_eq!(refusal.id, Some(clip));
    assert_eq!(refusal.name.as_deref(), Some("\"Reply\" on Bass"));
    // Nobody has looked at how long that is.
    let long = "x".repeat(100_000);
    let clip = song.new_id(Kind::Clip);
    let steps = vec![make(
        clip,
        &format!("in=t3 name={long} loop=4q from=0q at=8q for=4q"),
    )];
    assert!(name(&mut song, steps).unwrap().len() < 100);
    // A name that's refused with the rest never was its name.
    let steps = vec![set("t3", "name", "Sub"), set("t3", "colour", "13")];
    assert_eq!(name(&mut song, steps).as_deref(), Some("Bass"));
    assert_eq!(
        name(&mut song, vec![Step::Remove("x99".parse().unwrap())]),
        None
    );
    // New boxes that hold each other are nowhere, so there's no saying where they'd have been.
    let [one, two] = [(); 2].map(|_| song.new_id(Kind::Node));
    let holds = |id, holder: Id| make(id, &format!("in={holder} is=crate name=Crate on=yes"));
    let steps = vec![holds(one, two), holds(two, one)];
    assert_eq!(name(&mut song, steps), None);
}

/// What a refused edit did on the way was never looked at, so nothing may be worked out from it.
#[test]
fn a_refusal_is_not_worked_out_from_a_half_done_edit() {
    let mut song = song();
    let [row, clip, note] = [Kind::Row, Kind::Clip, Kind::Note].map(|kind| song.new_id(kind));
    let steps = vec![
        make(row, "name=Drop order=1.0"),
        make(
            clip,
            &format!("in=t3 name=Odd loop=4q from=0q row={row} top=4 bottom=4"),
        ),
        make(note, &format!("in={clip} at=1q pitch=44 len=1q vel=96")),
    ];
    song.edit(steps, by("anna")).unwrap();
    for (thing, field, to) in [
        ("g2", "bottom", "0"),
        ("g2", "top", "0"),
        ("g2", "bottom", "10000"),
        ("b1", "bpm", "0.0"),
        ("b1", "bpm", "-1.0"),
    ] {
        for bad in ["x5", &note.to_string()] {
            let steps = vec![set(thing, field, to), set(bad, "bogus", "1")];
            let refusal = song.edit(steps, by("anna")).unwrap_err();
            assert_eq!(refusal.id, bad.parse().ok(), "{thing}.{field}={to}");
            assert!(refusal.name.is_some());
        }
    }
    for (field, to) in [("bottom", "0"), ("top", "0"), ("bottom", "10000")] {
        let steps = vec![
            set(&clip.to_string(), field, to),
            set(&note.to_string(), "bogus", "1"),
        ];
        let refusal = song.edit(steps, by("anna")).unwrap_err();
        assert_eq!(refusal.id, Some(note), "{field}={to}");
    }
}

#[test]
fn there_is_only_one_song() {
    let mut song = song();
    let second = song.new_id(Kind::Song);
    let refusal = song
        .edit(vec![make(second, "name=Another")], by("anna"))
        .unwrap_err();
    assert_eq!(refusal.id, Some(second));
    assert_eq!(refusal.wrong, "there's only ever one song");
}

fn turn(song: &mut Song, field: &'static str, to: f64, who: &str) -> u64 {
    let node = "n6".parse().unwrap();
    song.edit(vec![Step::set(node, field, to)], by(who))
        .unwrap()
        .unwrap()
}

fn speed(song: &Song) -> f64 {
    let value = song.records().value("n6".parse().unwrap(), "set.speed");
    value.unwrap().number().unwrap()
}

#[test]
fn undo_is_refused_when_someone_changed_the_same_field_since() {
    let mut song = song();
    let first = turn(&mut song, "set.speed", 900.0, "anna");
    turn(&mut song, "set.depth", 50.0, "agent"); // another field of the same node
    let theirs = turn(&mut song, "set.speed", 700.0, "agent");
    let refusal = song.undo(first, by("anna")).unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "n6.set.speed: change 4 has changed it since. Undo change 4 first."
    );
    let cause = Cause {
        id: Some("n6".parse().unwrap()),
        name: Some("Bass Speed".into()),
        field: Some("set.speed".into()),
        change: Some(theirs),
        who: Some(Who::new("agent")),
    };
    assert_eq!(
        (refusal.why, refusal.causes),
        (Why::ChangedSince, vec![cause])
    );
    song.undo(theirs, by("anna")).unwrap();
    song.undo(first, by("anna")).unwrap();
    assert_eq!(speed(&song), 800.0);
}

#[test]
fn undoing_again_and_again_walks_back_and_then_forward() {
    let mut song = song();
    let turns = [900.0, 1000.0, 1100.0].map(|to| turn(&mut song, "set.speed", to, "anna"));
    let mut undos = vec![];
    for (change, now) in turns.into_iter().rev().zip([1000.0, 900.0, 800.0]) {
        undos.push(song.undo(change, by("anna")).unwrap());
        assert_eq!(speed(&song), now);
    }
    let refusal = song.undo(turns[2], by("anna")).unwrap_err().to_string();
    assert_eq!(
        refusal,
        "change 4 is already undone, by change 5. To bring it back, undo change 5."
    );
    for (undo, now) in undos.into_iter().rev().zip([900.0, 1000.0, 1100.0]) {
        let redo = song.undo(undo, by("anna")).unwrap();
        assert_eq!(speed(&song), now);
        assert!(
            song.change(redo)
                .unwrap()
                .title
                .starts_with("brought back: ")
        );
    }
}

/// As the stage's session 33214 once found, where its test had this wrong. What's in the way can have been made before the change
/// that's taken back: it was gone meanwhile, and someone brought it back. The change that made it is the one that's named.
#[test]
fn what_was_brought_back_can_be_in_the_way_of_an_older_undo() {
    let mut song = song();
    let [first, second] = [(); 2].map(|_| song.new_id(Kind::Note));
    let note = |id| vec![make(id, "in=c4 at=8q pitch=60 len=1q vel=96")];
    let made = song.edit(note(first), by("anna")).unwrap().unwrap();
    let gone = song.undo(made, by("anna")).unwrap();
    // Another takes its place, and leaves it again.
    song.edit(note(second), by("bob")).unwrap();
    let leaves = vec![Step::set(second, "pitch", 61i64)];
    let leaves = song.edit(leaves, by("bob")).unwrap().unwrap();
    song.undo(gone, by("anna")).unwrap();
    let refusal = song.cancel(leaves, by("bob")).unwrap_err();
    let cause = &refusal.causes[0];
    assert_eq!((cause.id, cause.change), (Some(first), Some(made)));
    assert!(made < leaves);
}

#[test]
fn undo_doesnt_take_what_others_put_in_since() {
    let mut song = song();
    let note = song.new_id(Kind::Note);
    let step = make(note, "in=c4 at=0q pitch=40 len=1q vel=90");
    song.edit(vec![step], by("agent")).unwrap();
    let refusal = song.undo(1, by("anna")).unwrap_err().to_string();
    assert_eq!(
        refusal,
        "c4: change 2 has made x7 use it since. Undo change 2 first."
    );
}

#[test]
fn a_group_belongs_to_one_person_and_ends_when_its_undone() {
    let mut song = song();
    let fill = |song: &mut Song, field: &'static str, to: f64, who: &str| {
        let step = Step::set("n6".parse().unwrap(), field, to);
        let number = song
            .edit_group("fills", vec![step], by(who))
            .unwrap()
            .unwrap();
        let group = song.change(number).unwrap().group.clone().unwrap();
        (number, group.first, group.place)
    };
    assert_eq!(fill(&mut song, "set.speed", 900.0, "one"), (2, 2, 1));
    assert_eq!(fill(&mut song, "set.depth", 30.0, "two"), (3, 3, 1));
    assert_eq!(fill(&mut song, "set.speed", 1000.0, "one"), (4, 2, 2));
    // Undoing either of its changes undoes both, and nothing of the other's.
    let undo = song.undo(2, by("anna")).unwrap();
    assert_eq!(song.change(undo).unwrap().undoes, [4, 2]);
    assert_eq!(speed(&song), 800.0);
    assert_eq!(song.undone_by(3), None);
    // The name starts a new group.
    assert_eq!(fill(&mut song, "set.speed", 500.0, "one"), (6, 6, 1));
    assert_eq!(fill(&mut song, "set.speed", 600.0, "one"), (7, 6, 2));
    // Cancelling takes back only one, and the group goes on.
    song.cancel(7, by("anna")).unwrap();
    assert_eq!(speed(&song), 500.0);
    assert_eq!(fill(&mut song, "x", 20.0, "one"), (9, 6, 3));
    let undo = song.undo(6, by("anna")).unwrap();
    assert_eq!(song.change(undo).unwrap().undoes, [9, 6]);
}

#[test]
fn a_change_made_by_a_player_says_which() {
    let mut song = song();
    let player = song.new_id(Kind::Player);
    let fields = "name=Vary on=c4 code=loop seed=1 by=anna";
    song.edit(vec![make(player, fields)], by("anna")).unwrap();
    let vary = |player| By {
        player: Some(player),
        ..by("anna")
    };
    let step = || vec![set("x5", "vel", "50")];
    let change = song.edit(step(), vary(player)).unwrap().unwrap();
    let last = song.last_changed("x5".parse().unwrap(), "vel").unwrap();
    assert_eq!((last.number, last.by.player), (change, Some(player)));
    let refusal = song.edit(step(), vary("y99".parse().unwrap())).unwrap_err();
    assert_eq!(refusal.wrong, "there's no player y99");
}

#[test]
fn a_copy_refuses_a_change_that_doesnt_start_from_what_it_has() {
    let mut song = song();
    let change = turn(&mut song, "set.speed", 900.0, "anna");
    let facts = song.change(change).unwrap().facts.clone();
    let mut sounding = Records::new(common::nodes());
    assert!(sounding.apply(facts.clone()).is_err()); // it has no n6 yet
    assert!(sounding == Records::new(common::nodes()));
    sounding
        .apply(song.change(1).unwrap().facts.clone())
        .unwrap();
    sounding.apply(facts.clone()).unwrap();
    assert!(sounding == *song.records());
    assert!(sounding.apply(facts).is_err()); // it's been done
}

#[test]
fn ids_read_back_and_only_one_way() {
    for kind in KINDS {
        let same = KINDS
            .iter()
            .filter(|k| k.letter == kind.letter || k.name == kind.name);
        assert_eq!(same.count(), 1, "{}", kind.name);
        let id = Id::new(kind.kind, 12);
        if kind.kind != Kind::Song {
            assert_eq!(id.to_string().parse(), Ok(id));
        }
    }
    assert_eq!("main".parse(), Ok(Id::MAIN));
    assert_eq!("song".parse(), Ok(Id::SONG));
    for wrong in [
        "",
        "t",
        "t0",
        "t03",
        "t+3",
        "q3",
        "é3",
        "song1",
        "t99999999999999999999",
    ] {
        assert!(wrong.parse::<Id>().is_err(), "{wrong}");
    }
}

/// Adds a pads track (t7) that goes to `main` (w8), and a send from it to another track, Hall (t9),
/// through a sender (n10) by two cables (w11 and w12), with a curve for its level (v13).
fn with_a_send(song: &mut Song) {
    let kinds = [
        Kind::Track,
        Kind::Cable,
        Kind::Track,
        Kind::Node,
        Kind::Cable,
        Kind::Cable,
        Kind::Curve,
    ];
    let ids = kinds.map(|kind| song.new_id(kind));
    let fields = [
        "name=Pads colour=1 order=2.0",
        "from=t7 tap=after to=main",
        "name=Hall colour=2 order=3.0",
        "in=t7 is=sender name=Hall on=yes",
        "from=t7 tap=after to=n10 into=sound",
        "from=n10 to=t9",
        "node=n10 setting=level",
    ];
    let steps = ids
        .into_iter()
        .zip(fields)
        .map(|(id, fields)| make(id, fields));
    song.edit(steps.collect(), by("anna")).unwrap();
}

#[test]
fn a_send_with_nowhere_to_go_goes_too() {
    for removed in ["t9", "w12"] {
        let mut song = song();
        with_a_send(&mut song);
        let before = song.records().clone();
        let steps = vec![Step::Remove(removed.parse().unwrap())];
        let change = song.edit(steps, by("anna")).unwrap().unwrap();
        for gone in ["w12", "n10", "w11", "v13"] {
            assert!(
                song.records().get(gone.parse().unwrap()).is_none(),
                "{gone}"
            );
        }
        // The pads still go to `main`.
        let facts = &song.change(change).unwrap().facts;
        assert_eq!(song.records().left_going_nowhere(facts), []);
        song.undo(change, by("anna")).unwrap();
        assert!(before == *song.records());
    }
}

#[test]
fn only_removing_clears_up_a_send() {
    let mut song = song();
    with_a_send(&mut song);
    let send = "n10".parse().unwrap();
    // Pointed somewhere else, or swapped for another cable in the same edit, it has a way out.
    song.edit(vec![set("w12", "to", "t3")], by("anna")).unwrap();
    let cable = song.new_id(Kind::Cable);
    let steps = vec![
        Step::Remove("w12".parse().unwrap()),
        make(cable, "from=n10 to=t9"),
    ];
    song.edit(steps, by("anna")).unwrap();
    assert!(song.records().get(send).is_some());
    // A new one has no way out yet.
    let new = song.new_id(Kind::Node);
    song.edit(
        vec![make(new, "in=t3 is=sender name=New on=yes")],
        by("anna"),
    )
    .unwrap();
    // Undoing "made the cable" isn't removing: it brings back exactly what was there.
    let cable = song.new_id(Kind::Cable);
    let before = song.records().clone();
    let steps = vec![make(cable, &format!("from={new} to=t9"))];
    let made = song.edit(steps, by("anna")).unwrap().unwrap();
    song.undo(made, by("anna")).unwrap();
    assert!(before == *song.records());
}

#[test]
fn a_removal_says_which_tracks_now_go_nowhere() {
    let mut song = song();
    with_a_send(&mut song);
    let pads = "t7".parse().unwrap();
    song.edit(vec![Step::Remove("w8".parse().unwrap())], by("anna"))
        .unwrap();
    assert!(!song.records().goes_nowhere(pads)); // it still goes to Hall
    let steps = vec![Step::Remove("t9".parse().unwrap())];
    let change = song.edit(steps, by("anna")).unwrap().unwrap();
    let change = song.change(change).unwrap();
    assert_eq!(song.records().left_going_nowhere(&change.facts), [pads]);
    assert_eq!(
        change.lines,
        [
            "deleted the track Hall, with 1 node, 2 cables, 1 curve",
            "Pads now goes nowhere"
        ]
    );
}

#[test]
fn changes_share_their_numbers_with_cues() {
    let mut song = song();
    assert_eq!(song.new_number(), 2);
    assert_eq!(turn(&mut song, "set.speed", 900.0, "anna"), 3);
    let refusal = song.undo(2, by("anna")).unwrap_err();
    assert_eq!(refusal.wrong, "2 isn't a change to the song");
    assert_eq!(song.undo(3, by("anna")), Ok(4));
    let numbers: Vec<_> = song.since(1).map(|c| c.number).collect();
    assert_eq!(numbers, [3, 4]);
}

#[test]
fn a_refusal_lists_whats_behind_it() {
    // Undoing "made a track" never takes what others have put on it since.
    let mut song = song();
    let track = song.new_id(Kind::Track);
    let steps = vec![make(track, "name=Keys colour=3 order=4.0")];
    let made = song.edit(steps, by("anna")).unwrap().unwrap();
    for n in 0..12 {
        let clip = song.new_id(Kind::Clip);
        let fields = format!("in=t7 name=Riff{n} loop=4q from=0q at={}q for=4q", n * 4);
        song.edit(vec![make(clip, &fields)], by("agent")).unwrap();
    }
    let refusal = song.undo(made, by("anna")).unwrap_err();
    assert_eq!((refusal.why, refusal.id), (Why::AddedToSince, Some(track)));
    // The first ten of twelve.
    assert_eq!((refusal.causes.len(), refusal.causes_in_all), (10, 12));
    let first = &refusal.causes[0];
    assert_eq!(first.name.as_deref(), Some("\"Riff0\" on Keys"));
    assert_eq!(
        (first.change, first.who.clone()),
        (Some(3), Some(Who::new("agent")))
    );

    // Something that's only in the way: who made it, or nobody if it was there from the start.
    let tempo = song.new_id(Kind::Tempo);
    let step = |id| vec![make(id, "at=8q bpm=90.0 then=hold")];
    song.edit(step(tempo), by("agent")).unwrap();
    let second = song.new_id(Kind::Tempo);
    let refusal = song.edit(step(second), by("anna")).unwrap_err();
    assert_eq!(refusal.why, Why::InTheWay);
    let cause = &refusal.causes[0];
    assert_eq!((cause.id, cause.change), (Some(tempo), Some(15)));
    let third = song.new_id(Kind::Tempo);
    let refusal = song.edit(vec![make(third, "at=0q bpm=90.0 then=hold")], by("anna"));
    let cause = &refusal.unwrap_err().causes[0];
    assert_eq!((cause.id, cause.change), ("b1".parse().ok(), None));
}

#[test]
fn a_box_cant_go_inside_itself() {
    let mut song = song();
    let [outer, inner, plain] = [Kind::Node; 3].map(|k| song.new_id(k));
    let steps = vec![
        make(outer, "in=t3 is=crate name=Outer on=yes"),
        make(inner, "in=n7 is=crate name=Inner on=yes"),
        make(plain, "in=n8 is=plain name=Plain on=yes"),
    ];
    song.edit(steps, by("anna")).unwrap();
    assert_eq!(
        refusal(&mut song, set("n7", "in", "n8")),
        "n7.in: n7 would end up inside itself. Put it in something that isn't in it."
    );
    // What's only in the box isn't blamed, even if it was changed as well.
    let steps = vec![set("n9", "name", "Changed"), set("n8", "in", "n8")];
    assert_eq!(song.edit(steps, by("anna")).unwrap_err().id, Some(inner));
    assert_eq!(
        refusal(&mut song, set("n7", "in", "n9")),
        "n7.in: n9 isn't a node that holds other nodes. Put it in the song, a track, or a node that holds others."
    );
}

#[test]
fn a_send_that_feeds_a_send_goes_too() {
    let mut song = song();
    let [last, first, second] = [Kind::Track, Kind::Node, Kind::Node].map(|k| song.new_id(k));
    let cables = [Kind::Cable; 3].map(|k| song.new_id(k));
    let steps = vec![
        make(last, "name=Hall colour=2 order=2.0"),
        make(first, "in=t3 is=sender name=First on=yes set.level=-6.0"),
        make(second, "in=t3 is=sender name=Second on=yes set.level=-9.0"),
        make(cables[0], "from=t3 tap=after to=n8 into=sound"),
        make(cables[1], "from=n8 to=n9 into=sound"),
        make(cables[2], "from=n9 to=t7"),
    ];
    song.edit(steps, by("anna")).unwrap();
    let before = song.records().clone();
    let mut expected = before.taken_with(last);
    expected.sort();
    let removed = song
        .edit(vec![Step::Remove(last)], by("anna"))
        .unwrap()
        .unwrap();
    let gone = before.iter().map(|(id, _)| id);
    let gone: Vec<_> = gone
        .filter(|id| song.records().get(*id).is_none())
        .collect();
    let mut all = vec![last, first, second];
    all.extend(cables);
    all.sort();
    assert_eq!(gone, all);
    assert_eq!(expected, all); // what it said it would take
    song.undo(removed, by("anna")).unwrap();
    assert!(before == *song.records());
}

#[test]
fn an_undo_that_needs_something_gone_says_who_removed_it() {
    let mut song = song();
    let clip = song.edit(vec![Step::Remove("c4".parse().unwrap())], by("anna"));
    let clip = clip.unwrap().unwrap();
    let track = song.edit(vec![Step::Remove("t3".parse().unwrap())], by("bob"));
    let track = track.unwrap().unwrap();
    let refusal = song.undo(clip, by("anna")).unwrap_err();
    assert_eq!(
        refusal.to_string(),
        r#"c4.in: change 3 has removed the track "Bass" (t3) since. Undo change 3 first."#
    );
    assert_eq!(refusal.why, Why::GoneSince);
    let cause = Cause {
        id: Some("t3".parse().unwrap()),
        name: Some("Bass".into()),
        field: None,
        change: Some(track),
        who: Some(Who::new("bob")),
    };
    assert_eq!(refusal.causes, [cause]);
    // What it says to do works.
    song.undo(track, by("bob")).unwrap();
    song.undo(clip, by("anna")).unwrap();
    assert!(song.records().get("x5".parse().unwrap()).is_some());
}

#[test]
fn undoing_a_move_needs_where_it_was() {
    let mut song = song();
    let pads = song.new_id(Kind::Track);
    let steps = vec![make(pads, "name=Pads colour=2 order=2.0")];
    song.edit(steps, by("anna")).unwrap();
    let moved = song.edit(vec![set("c4", "in", "t7")], by("anna"));
    let moved = moved.unwrap().unwrap();
    song.edit(vec![Step::Remove("t3".parse().unwrap())], by("bob"))
        .unwrap();
    let refusal = song.undo(moved, by("anna")).unwrap_err();
    assert_eq!(
        refusal.to_string(),
        r#"c4.in: change 4 has removed the track "Bass" (t3) since. Undo change 4 first."#
    );
    assert_eq!(refusal.causes[0].who, Some(Who::new("bob")));
}

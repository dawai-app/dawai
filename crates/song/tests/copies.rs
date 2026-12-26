//! Copying a track or a node, and moving things. "Copying and moving" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::{all_nodes, by, make, with_tracks};
use song::random::{Dice, allowed};
use song::*;
use std::sync::Arc;

mod common;

/// Everything on a track, each thing told by what it holds and not by its id. So two tracks that are alike are told the same.
struct Told<'a> {
    records: &'a Records,
    track: Id,
}

impl Told<'_> {
    fn is_on(&self, id: Id) -> bool {
        let named = |field| self.records.value(id, field).and_then(|value| value.id());
        match id.kind() {
            Kind::Curve => named("node").is_some_and(|node| self.is_on(node)),
            Kind::Point => named("in").is_some_and(|curve| self.is_on(curve)),
            _ => self.records.track_of(id) == Some(self.track),
        }
    }

    fn tell(&self, id: Id) -> String {
        if id == self.track {
            return "the track".into();
        }
        let fields = self.records.get(id).unwrap().fields();
        let fields = fields.map(|(field, value)| match value.id() {
            Some(id) if self.is_on(id) => format!("{field}=({})", self.tell(id)),
            _ => format!("{field}={value:?}"),
        });
        format!("{} {}", id.kind(), fields.collect::<Vec<_>>().join(" "))
    }

    /// What a copy of it should have. `into` is a sound's way in: those are called `sound` here, and `out` on a box.
    fn all(&self) -> Vec<String> {
        let goes_along = |id: Id| {
            let field = |field| self.records.value(id, field);
            let end = |name| field(name).and_then(|value| value.id());
            match id.kind() {
                Kind::Player => false,
                Kind::Cable => {
                    let (from, to) = (end("from").unwrap(), end("to").unwrap());
                    let sound = field("into") == Some("sound".into());
                    match (self.is_on(from), self.is_on(to)) {
                        (true, on) => on || to.kind() == Kind::Track,
                        (false, on) => on && to != self.track && !sound,
                    }
                }
                _ => id != self.track && self.is_on(id),
            }
        };
        let all = self.records.iter().map(|(id, _)| id);
        let mut all: Vec<_> = all
            .filter(|id| goes_along(*id))
            .map(|id| self.tell(id))
            .collect();
        all.sort();
        all
    }
}

fn copy(track: Id) -> CopyTrack {
    CopyTrack {
        track,
        name: "Copy".into(),
        colour: None,
    }
}

/// Copies every track of random songs. How the copy is told is worked out here from the rules, and not from what `song` did.
#[test]
fn a_copy_is_the_same_track_again() {
    let mut told = 0;
    for seed in 0..50 {
        let (mut song, mut dice) = (Song::new(all_nodes()), Dice::new(seed));
        for _ in 0..60 {
            let steps = allowed(&mut song, &mut dice);
            song.edit(steps, by("anna")).unwrap();
        }
        let tracks: Vec<Id> = song.records().of(Kind::Track).map(|(id, _)| id).collect();
        let mut desk = Desk { song };
        for track in tracks.into_iter().filter(|id| *id != Id::MAIN) {
            let before = Told {
                records: &desk.song.records().clone(),
                track,
            }
            .all();
            let (new, outcome) = desk.does(|draft| draft.copy_track(copy(track)));
            let records = desk.song.records();
            for track in [track, new] {
                assert!(
                    before == Told { records, track }.all(),
                    "seed {seed}, {track}"
                );
            }
            assert_eq!(outcome.copied, [(track, new)]);
            assert_eq!(outcome.gone, []);
            told += before.len();
        }
    }
    assert!(
        told > 2_000,
        "too little was copied to say anything: {told}"
    );
}

fn names(records: &Records, kind: Kind) -> Vec<String> {
    let mut all: Vec<_> = records.of(kind).filter(|(id, _)| *id != Id::MAIN).collect();
    all.sort_by(|a, b| {
        let order = |record: &Record| record.get("order").unwrap().number().unwrap();
        order(a.1).total_cmp(&order(b.1))
    });
    let names = all
        .iter()
        .map(|(id, _)| records.name(*id).unwrap().to_string());
    names.collect()
}

#[test]
fn a_copy_comes_right_after_the_first_with_a_colour_of_its_own() {
    let mut desk = Desk::new(all_nodes());
    let bass = desk.track("Bass");
    desk.track("Pad");
    let (new, _) = desk.does(|draft| draft.copy_track(copy(bass)));
    let records = desk.song.records();
    assert_eq!(names(records, Kind::Track), ["Bass", "Copy", "Pad"]);
    assert_eq!(records.value(new, "colour"), Some(3i64.into()));
    for (id, wrong) in [(Id::MAIN, "one final mix"), (Id::SONG, "no track")] {
        let refusal = desk.refuses(|draft| draft.copy_track(copy(id)));
        assert!(refusal.wrong.contains(wrong), "{refusal}");
    }
}

/// A track with a wobbler, and all that can go from and to it.
#[test]
fn what_stays_with_the_first_is_told() {
    let mut desk = Desk::new(all_nodes());
    let [bass, pad, echo, lead] = ["Bass", "Pad", "Echo", "Lead"].map(|name| desk.track(name));
    let inside = desk.adds(Place::In(bass), "wobbler", "In");
    let outside = desk.adds(Place::In(lead), "wobbler", "Out");
    let turn = desk.adds(Place::In(bass), "sway", "Turn");
    let hand = desk.adds(Place::In(pad), "sway", "Hand");
    let mut adds = |kind: Kind, fields: String| {
        desk.does(|draft| {
            let id = draft.new_id(kind);
            draft.step(make(id, &fields)).map(|()| id)
        })
        .0
    };
    let elsewhere = adds(
        Kind::Cable,
        format!("from={turn} to={outside} into=depth amount=5"),
    );
    let moved = adds(
        Kind::Cable,
        format!("from={hand} to={inside} into=depth amount=5"),
    );
    let trigger = adds(
        Kind::Cable,
        format!("from={echo} tap=raw to={inside} into=trigger"),
    );
    let taken = adds(
        Kind::Cable,
        format!("from={bass} tap=raw to={outside} into=trigger"),
    );
    let sent = adds(Kind::Cable, format!("from={pad} tap=after to={bass}"));
    let sends = adds(Kind::Cable, format!("from={bass} tap=before to={lead}"));
    let player = adds(
        Kind::Player,
        format!("name=Moves on={inside} setting=depth code=x seed=1 by=anna"),
    );
    let (new, outcome) = desk.does(|draft| draft.copy_track(copy(bass)));
    let mut expected = vec![elsewhere, taken, player];
    expected.sort();
    assert_eq!(outcome.left_out, expected);
    let records = desk.song.records();
    let there: Vec<Id> = [moved, trigger, taken, sent, sends].into();
    assert!(there.iter().all(|id| records.get(*id).is_some()));
    let goes = |from: Id| {
        let cables = records
            .of(Kind::Cable)
            .filter(move |(_, cable)| cable.get("from") == Some(&from.into()));
        let mut to: Vec<Id> = cables
            .filter_map(|(_, cable)| cable.get("to")?.id())
            .collect();
        to.sort();
        to
    };
    // The final mix, and the send. Not the trigger.
    let mut own = vec![Id::MAIN, lead];
    own.sort();
    assert_eq!(goes(new), own);
    assert_eq!(goes(hand).len(), 2);
}

fn copied(node: Id, place: Place) -> CopyNode {
    CopyNode {
        node,
        place,
        name: "Copy".into(),
        box_name: "Box".into(),
    }
}

/// What a node is and is set to, without its name, its place and where it lies.
fn set_to(records: &Records, node: Id) -> Vec<(String, Value)> {
    let fields = records.get(node).unwrap().fields();
    let fields = fields.map(|(field, value)| (field.to_string(), value.clone()));
    fields
        .filter(|(field, _)| !["name", "in", "x", "y"].contains(&field.as_str()))
        .collect()
}

#[test]
fn a_copied_node_is_joined_like_a_new_one() {
    let mut desk = Desk::new(all_nodes());
    let [bass, pad] = ["Bass", "Pad"].map(|name| desk.track(name));
    let tape = desk.adds(Place::In(bass), "tape", "Tape");
    let first = desk.adds(Place::In(bass), "wobbler", "First");
    let sway = desk.adds(Place::In(bass), "sway", "Sway");
    desk.does(|draft| {
        let cable = draft.new_id(Kind::Cable);
        draft.step(make(
            cable,
            &format!("from={sway} to={first} into=speed amount=5"),
        ))?;
        let curve = draft.new_id(Kind::Curve);
        draft.step(make(curve, &format!("node={first} setting=depth")))?;
        let point = draft.new_id(Kind::Point);
        draft.step(make(
            point,
            &format!("in={curve} at=0q value=5.0 then=hold"),
        ))?;
        draft.step(Step::set(first, "x", 40.0))?;
        draft.step(Step::set(first, "set.speed", 300.0))
    });
    let (added, outcome) = desk.does(|draft| draft.copy_node(copied(first, Place::After(first))));
    assert_eq!(outcome.copied, [(first, added.node)]);
    let ways = desk.ways(tape);
    assert_eq!(ways.len(), 1);
    assert!(ways[0].starts_with("Tape > First > Copy > "), "{ways:?}");
    let records = desk.song.records();
    assert_eq!(set_to(records, first), set_to(records, added.node));
    assert_eq!(records.value(added.node, "x"), None);
    // What moves it stays with the first.
    assert_eq!(records.of(Kind::Curve).count(), 1);
    assert_eq!(records.naming_of(sway, Kind::Cable).count(), 1);

    let (added, _) = desk.does(|draft| draft.copy_node(copied(first, Place::In(pad))));
    assert_eq!(desk.song.records().track_of(added.node), Some(pad));
    let own = desk.song.records().of(Kind::Node);
    let own: Vec<Id> = own
        .filter(|(_, node)| node.get("own").is_some())
        .map(|(id, _)| id)
        .collect();
    let refusal = desk.refuses(|draft| draft.copy_node(copied(own[0], Place::In(pad))));
    assert!(refusal.wrong.contains("every track has"), "{refusal}");
}

#[test]
fn a_box_is_copied_with_all_thats_in_it() {
    let mut desk = Desk::new(all_nodes());
    let [bass, pad] = ["Bass", "Pad"].map(|name| desk.track(name));
    let case = desk.adds(Place::In(bass), "case", "Case");
    desk.adds(Place::In(case), "tape", "Tape");
    desk.adds(Place::In(case), "wobbler", "Wobble");
    let inside = |records: &Records, case: Id| {
        let nodes = records.naming_of(case, Kind::Node);
        let mut nodes: Vec<_> = nodes
            .filter(|id| records.get(*id).unwrap().owner() == Some(case))
            .map(|id| records.name(id).unwrap().to_string())
            .collect();
        nodes.sort();
        nodes
    };
    let (added, outcome) = desk.does(|draft| draft.copy_node(copied(case, Place::In(pad))));
    let records = desk.song.records();
    assert_eq!(inside(records, added.node), ["Tape", "Wobble"]);
    assert_eq!(inside(records, case), ["Tape", "Wobble"]);
    let tape = outcome
        .made
        .iter()
        .find(|id| records.name(**id) == Some("Tape"));
    assert_eq!(desk.ways(*tape.unwrap()), ["Tape > Wobble > the way out"]);
    assert_eq!(added.around, None);
}

#[test]
fn a_moved_node_keeps_what_moves_it_and_the_ends_are_joined() {
    let mut desk = Desk::new(all_nodes());
    let [bass, pad] = ["Bass", "Pad"].map(|name| desk.track(name));
    let tape = desk.adds(Place::In(bass), "tape", "Tape");
    let a = desk.adds(Place::In(bass), "wobbler", "A");
    let b = desk.adds(Place::In(bass), "wobbler", "B");
    let sway = desk.adds(Place::In(bass), "sway", "Sway");
    let (cable, _) = desk.does(|draft| {
        let cable = draft.new_id(Kind::Cable);
        let fields = format!("from={sway} to={a} into=speed amount=5");
        draft.step(make(cable, &fields)).map(|()| cable)
    });
    let goes = |desk: &Desk, start: &str| {
        let ways = desk.ways(tape);
        assert_eq!(ways.len(), 1, "{ways:?}");
        assert!(ways[0].starts_with(start), "{ways:?}");
    };
    goes(&desk, "Tape > A > B > ");
    let (_, outcome) = desk.does(|draft| draft.move_node(a, Place::After(b)));
    goes(&desk, "Tape > B > A > ");
    assert!(desk.song.records().get(cable).is_some());
    assert_eq!(outcome.move_nothing, []);
    desk.does(|draft| draft.move_node(a, Place::After(tape)));
    goes(&desk, "Tape > A > B > ");
    let own = desk.song.records().of(Kind::Node);
    let own = own.filter(|(_, node)| node.get("own").is_some());
    let own: Vec<Id> = own.map(|(id, _)| id).collect();
    for (node, place, wrong) in [
        (a, Place::In(pad), "stays on its track"),
        (sway, Place::After(b), "gives no sound"),
        (own[0], Place::After(b), "every track has"),
    ] {
        let refusal = desk.refuses(|draft| draft.move_node(node, place));
        assert!(refusal.wrong.contains(wrong), "{refusal}");
    }
}

/// The usual nodes and one that plays notes, and a track with a box that has it in it: the track, the box and the horn.
fn with_a_box() -> (Desk, [Id; 3]) {
    let horn = NodeInfo {
        id: "horn",
        gives_sound: true,
        plays_notes: true,
        ..NodeInfo::default()
    };
    let mut desk = Desk::new(Arc::new(with_tracks(vec![horn])));
    let bass = desk.track("Bass");
    let case = desk.adds(Place::In(bass), "case", "Case");
    let horn = desk.adds(Place::In(case), "horn", "Horn");
    (desk, [bass, case, horn])
}

fn adds_a_cable(desk: &mut Desk, fields: &str) -> Id {
    desk.does(|draft| {
        let cable = draft.new_id(Kind::Cable);
        draft.step(make(cable, fields)).map(|()| cable)
    })
    .0
}

#[test]
fn a_node_goes_into_a_box_and_out_again() {
    let (mut desk, [bass, case, horn]) = with_a_box();
    let pad = desk.track("Pad");
    desk.adds(Place::In(case), "wobbler", "Inside");
    let a = desk.adds(Place::In(bass), "wobbler", "A");
    let sway = desk.adds(Place::In(bass), "sway", "Sway");
    let cable = adds_a_cable(
        &mut desk,
        &format!("from={sway} to={a} into=speed amount=5"),
    );
    let (curve, _) = desk.does(|draft| {
        draft.step(Step::set(a, "x", 40.0))?;
        draft.step(Step::set(a, "set.speed", 300.0))?;
        let curve = draft.new_id(Kind::Curve);
        draft.step(make(curve, &format!("node={a} setting=depth")))?;
        let point = draft.new_id(Kind::Point);
        let fields = format!("in={curve} at=0q value=5.0 then=hold");
        draft.step(make(point, &fields)).map(|()| curve)
    });
    let on_the_track = ["Case > A > Mute > Level > Out"];
    assert_eq!(desk.ways(case), on_the_track);
    let was = set_to(desk.song.records(), a);

    let (_, outcome) = desk.does(|draft| draft.move_node(a, Place::After(horn)));
    assert_eq!(outcome.cleared, []);
    assert_eq!(desk.ways(horn), ["Horn > A > Inside > the way out"]);
    assert_eq!(desk.ways(case), ["Case > Mute > Level > Out"]);
    let records = desk.song.records();
    assert_eq!(set_to(records, a), was);
    assert_eq!(records.value(a, "x"), None);
    assert!([cable, curve].iter().all(|id| records.get(*id).is_some()));

    // The control comes after it, and then both go out again.
    desk.does(|draft| draft.move_node(sway, Place::In(case)));
    desk.does(|draft| draft.move_node(sway, Place::In(bass)));
    let (_, outcome) = desk.does(|draft| draft.move_node(a, Place::After(case)));
    assert_eq!(outcome.cleared, []);
    assert_eq!(desk.ways(horn), ["Horn > Inside > the way out"]);
    assert_eq!(desk.ways(case), on_the_track);
    let records = desk.song.records();
    assert_eq!(set_to(records, a), was);
    assert!([cable, curve].iter().all(|id| records.get(*id).is_some()));

    let other = desk.adds(Place::In(bass), "case", "Other");
    let hand = desk.adds(Place::In(bass), "hand", "Hand");
    let far = desk.adds(Place::In(pad), "case", "Far");
    for (node, place, wrong) in [
        (horn, Place::In(bass), "plays the notes"),
        (other, Place::In(case), "holds other nodes"),
        (hand, Place::In(case), "runs once"),
        (a, Place::In(far), "stays on its track"),
    ] {
        let refusal = desk.refuses(|draft| draft.move_node(node, place));
        assert!(refusal.wrong.contains(wrong), "{refusal}");
    }
    desk.does(|draft| draft.move_node(horn, Place::In(other)));
    assert_eq!(desk.ways(horn), ["Horn > the way out"]);
}

#[test]
fn a_cable_that_cannot_cross_the_edge_of_a_box_is_told() {
    let (mut desk, [bass, case, horn]) = with_a_box();
    let kick = desk.track("Kick");
    let duck = desk.adds(Place::In(kick), "wobbler", "Duck");
    let a = desk.adds(Place::In(bass), "wobbler", "A");
    let sway = desk.adds(Place::In(bass), "sway", "Sway");
    let echo = desk.adds(Place::In(bass), "pause", "Echo");
    let told = |cable| {
        [Cleared {
            id: cable,
            setting: None,
        }]
    };

    // Sound only leaves a box through it.
    let trigger = adds_a_cable(&mut desk, &format!("from={a} to={duck} into=trigger"));
    let (_, outcome) = desk.does(|draft| draft.move_node(a, Place::In(case)));
    assert_eq!(outcome.cleared, told(trigger));
    assert_eq!(outcome.lost_trigger, [duck]);

    // From in there it would move itself.
    let level = adds_a_cable(
        &mut desk,
        &format!("from={sway} to={case} into=level amount=5"),
    );
    let speed = adds_a_cable(
        &mut desk,
        &format!("from={sway} to={a} into=speed amount=5"),
    );
    let (_, outcome) = desk.does(|draft| draft.move_node(sway, Place::In(case)));
    assert_eq!(outcome.cleared, told(level));
    assert!(desk.song.records().get(speed).is_some());

    // What a Delay gives back to itself goes along.
    let back = adds_a_cable(&mut desk, &format!("from={echo} to={echo} into=sound"));
    let (_, outcome) = desk.does(|draft| draft.move_node(echo, Place::After(horn)));
    assert_eq!(outcome.cleared, []);
    assert!(desk.song.records().get(back).is_some());
}

#[test]
fn tracks_and_rows_go_where_theyre_put() {
    let mut desk = Desk::new(all_nodes());
    let [a, _, c] = ["A", "B", "C"].map(|name| desk.track(name));
    let mut moves = |id, place, expected: [&str; 3]| {
        desk.does(|draft| draft.reorder(id, place));
        assert_eq!(names(desk.song.records(), Kind::Track), expected);
    };
    moves(a, Order::Last, ["B", "C", "A"]);
    moves(a, Order::First, ["A", "B", "C"]);
    moves(c, Order::After(a), ["A", "C", "B"]);
    // Again and again between the same two, until there's no number left between them.
    let b = desk.song.records().of(Kind::Track);
    let b = b.filter(|(id, _)| ![Id::MAIN, a, c].contains(id));
    let b = b.map(|(id, _)| id).next().unwrap();
    for round in 0..60 {
        let id = if round % 2 == 0 { b } else { c };
        desk.does(|draft| draft.reorder(id, Order::After(a)));
        let expected = if round % 2 == 0 {
            ["A", "B", "C"]
        } else {
            ["A", "C", "B"]
        };
        assert_eq!(names(desk.song.records(), Kind::Track), expected);
    }
    // It's there already.
    let mut draft = desk.song.draft();
    draft.reorder(a, Order::First).unwrap();
    assert_eq!(draft.done().0, []);
    let refusal = desk.refuses(|draft| draft.reorder(Id::MAIN, Order::First));
    assert!(refusal.fix.contains("always last"), "{refusal}");
}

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
        (sway, Place::In(pad), "a control can't move"),
        (tape, Place::In(pad), "a whole Notes box"),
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
        (horn, Place::In(far), "a whole Notes box"),
    ] {
        let refusal = desk.refuses(|draft| draft.move_node(node, place));
        assert!(refusal.wrong.contains(wrong), "{refusal}");
    }
    desk.does(|draft| draft.move_node(horn, Place::In(other)));
    assert_eq!(desk.ways(horn), ["Horn > the way out"]);
}

/// A curve of this setting with one point, in a clip or in the arrangement.
fn adds_a_curve(desk: &mut Desk, node: Id, setting: &str, clip: Option<Id>) -> Id {
    let place = clip.map_or(String::new(), |clip| format!("in={clip} "));
    desk.does(|draft| {
        let curve = draft.new_id(Kind::Curve);
        draft.step(make(
            curve,
            &format!("{place}node={node} setting={setting}"),
        ))?;
        let point = draft.new_id(Kind::Point);
        let fields = format!("in={curve} at=0q value=5.0 then=hold");
        draft.step(make(point, &fields)).map(|()| curve)
    })
    .0
}

fn adds_a_clip(desk: &mut Desk, track: Id) -> Id {
    desk.does(|draft| {
        let clip = draft.new_id(Kind::Clip);
        let fields = format!("in={track} name=Riff loop=4q from=0q at=0q for=4q");
        draft.step(make(clip, &fields)).map(|()| clip)
    })
    .0
}

fn cleared(outcome: &Outcome) -> Vec<Id> {
    let all = outcome.cleared.iter();
    all.map(|one| {
        assert_eq!(one.setting, None);
        one.id
    })
    .collect()
}

/// `Desk::does` also undoes each edit in a copy of the song, and compares all of it with the song before.
#[test]
fn an_effect_goes_to_another_track_with_what_can_come() {
    let (mut desk, [bass, case, horn]) = with_a_box();
    let [pad, kick] = ["Pad", "Kick"].map(|name| desk.track(name));
    let tape = desk.adds(Place::In(pad), "tape", "Tape");
    let a = desk.adds(Place::In(bass), "wobbler", "A");
    let b = desk.adds(Place::In(bass), "wobbler", "B");
    let last = desk.adds(Place::In(pad), "wobbler", "Last");
    let duck = desk.adds(Place::In(kick), "wobbler", "Duck");
    let sway = desk.adds(Place::In(bass), "sway", "Sway");
    let hand = desk.adds(Place::In(Id::SONG), "hand", "Hand");
    desk.does(|draft| draft.step(Step::set(a, "set.speed", 300.0)));
    let clip = adds_a_clip(&mut desk, bass);
    let in_the_song = adds_a_curve(&mut desk, a, "depth", None);
    let in_a_clip = adds_a_curve(&mut desk, a, "depth", Some(clip));
    let mut cable = |fields: String| adds_a_cable(&mut desk, &fields);
    let from_a_macro = cable(format!("from={hand} to={a} into=speed amount=5"));
    let from_a_control = cable(format!("from={sway} to={a} into=count amount=1"));
    let triggers = cable(format!("from={a} to={duck} into=trigger"));
    let triggered = cable(format!("from={case} to={a} into=trigger"));
    // Its sound also goes to a third track by itself. That one would suddenly get the pad's.
    let sends = cable(format!("from={a} to={kick}"));
    let was = set_to(desk.song.records(), a);
    assert_eq!(desk.ways(case), ["Case > A > B > Mute > Level > Out"]);

    let (_, outcome) = desk.does(|draft| draft.move_node(a, Place::After(tape)));
    let mut gone = vec![in_a_clip, from_a_control, triggered, sends];
    gone.sort();
    assert_eq!(cleared(&outcome), gone);
    assert_eq!(desk.ways(case), ["Case > B > Mute > Level > Out"]);
    assert_eq!(desk.ways(tape), ["Tape > A > Last > Mute > Level > Out"]);
    let records = desk.song.records();
    assert_eq!(set_to(records, a), was);
    for id in [in_the_song, from_a_macro, triggers] {
        assert!(records.get(id).is_some(), "{id}");
    }

    // A trigger from a third track can come. Into a box there, after what plays in it, and last on the final mix.
    let from_kick = adds_a_cable(
        &mut desk,
        &format!("from={kick} tap=raw to={b} into=trigger"),
    );
    desk.does(|draft| draft.move_node(b, Place::In(pad)));
    assert!(desk.song.records().get(from_kick).is_some());
    assert_eq!(
        desk.ways(tape),
        ["Tape > A > Last > B > Mute > Level > Out"]
    );
    desk.does(|draft| draft.move_node(b, Place::After(horn)));
    assert_eq!(desk.ways(horn), ["Horn > B > the way out"]);
    desk.does(|draft| draft.move_node(b, Place::In(Id::MAIN)));
    assert_eq!(desk.ways(b), ["B > Mute > Level > Out"]);
}

#[test]
fn a_box_goes_to_another_track_with_everything_in_it() {
    let (mut desk, [bass, case, horn]) = with_a_box();
    let pad = desk.track("Pad");
    let tape = desk.adds(Place::In(pad), "tape", "Tape");
    desk.adds(Place::In(pad), "wobbler", "Last");
    let inside = desk.adds(Place::In(case), "wobbler", "Inside");
    let own = desk.adds(Place::In(case), "sway", "Own");
    let beside = desk.adds(Place::In(bass), "tape", "Beside");
    let sway = desk.adds(Place::In(bass), "sway", "Sway");
    let duck = desk.adds(Place::In(bass), "wobbler", "Duck");
    let clip = adds_a_clip(&mut desk, bass);
    let in_a_clip = adds_a_curve(&mut desk, inside, "depth", Some(clip));
    let in_the_song = adds_a_curve(&mut desk, inside, "depth", None);
    let mut cable = |fields: String| adds_a_cable(&mut desk, &fields);
    let within = cable(format!("from={own} to={inside} into=speed amount=5"));
    let from_a_control = cable(format!("from={sway} to={inside} into=count amount=1"));
    let sound_from_beside = cable(format!("from={beside} to={inside} into=sound"));
    let moves = cable(format!("from={own} to={duck} into=speed amount=5"));

    let (_, outcome) = desk.does(|draft| draft.move_node(case, Place::In(pad)));
    let mut gone = vec![in_a_clip, from_a_control, sound_from_beside];
    gone.sort();
    assert_eq!(cleared(&outcome), gone);
    assert_eq!(desk.ways(horn), ["Horn > Inside > the way out"]);
    assert_eq!(desk.ways(case), ["Case > Last > Mute > Level > Out"]);
    assert_eq!(desk.ways(tape), ["Tape > Last > Mute > Level > Out"]);
    let records = desk.song.records();
    for id in [in_the_song, within, moves] {
        assert!(records.get(id).is_some(), "{id}");
    }
    assert_eq!(records.track_of(horn), Some(pad));

    let refusal = desk.refuses(|draft| draft.move_node(case, Place::In(Id::MAIN)));
    assert!(refusal.wrong.contains("the final mix"), "{refusal}");
}

#[test]
fn a_move_that_would_make_sound_go_round_is_refused() {
    let mut desk = Desk::new(all_nodes());
    let [bass, pad] = ["Bass", "Pad"].map(|name| desk.track(name));
    desk.adds(Place::In(pad), "tape", "Tape");
    let a = desk.adds(Place::In(bass), "wobbler", "A");
    // The pad ducks it. On the pad's own track it would come before what ducks it.
    adds_a_cable(
        &mut desk,
        &format!("from={pad} tap=after to={a} into=trigger"),
    );
    let before = desk.song.records().clone();
    let mut draft = desk.song.draft();
    draft.move_node(a, Place::In(pad)).unwrap();
    let steps = draft.done().0;
    desk.song.edit(steps, by("anna")).unwrap_err();
    assert!(before == *desk.song.records());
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

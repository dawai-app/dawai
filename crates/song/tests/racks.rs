//! Racks: a name round nodes that are next to each other on one track. "Racks" in plan/song-format.md has the rules.
use common::desk::Desk;
use common::{by, nodes_with_a_macro};
use song::*;
use std::collections::BTreeMap;

mod common;

/// A track where the sound goes from Tape through One, Two and Three.
struct Line {
    desk: Desk,
    track: Id,
    tape: Id,
    one: Id,
    two: Id,
    three: Id,
}

fn line() -> Line {
    let mut desk = Desk::new(nodes_with_a_macro());
    let track = desk.track("Bass");
    let mut adds = |is, name| desk.adds(Place::In(track), is, name);
    let tape = adds("tape", "Tape");
    let [one, two, three] = ["One", "Two", "Three"].map(|name| adds("wobbler", name));
    Line {
        desk,
        track,
        tape,
        one,
        two,
        three,
    }
}

impl Line {
    /// A control on the track that moves these.
    fn control(&mut self, is: &str, name: &str, moves: &[(Id, &'static str)]) -> Id {
        let id = self.desk.adds(Place::In(self.track), is, name);
        for (to, into) in moves {
            self.desk.does(|draft| cable(draft, id, *to, into));
        }
        id
    }

    fn group(&mut self, nodes: &[Id]) -> Id {
        self.desk.does(|draft| draft.group(nodes, "Growl")).0
    }

    fn inside(&self, rack: Id) -> Vec<Id> {
        let records = self.desk.song.records();
        records.naming_of(rack, Kind::Node).collect()
    }

    fn rack_of(&self, node: Id) -> Option<Id> {
        self.desk.song.records().value(node, "rack")?.id()
    }

    fn value(&self, id: Id, field: &str) -> Option<Value> {
        self.desk.song.records().value(id, field)
    }

    /// A macro in this rack that moves these.
    fn knob(&mut self, rack: Id, name: &str, moves: &[Id]) -> Id {
        let done = self.desk.does(|draft| {
            let knob = draft.add_macro(rack, name)?;
            for to in moves {
                cable(draft, knob, *to, "speed")?;
            }
            Ok(knob)
        });
        done.0
    }

    /// Every way its sound takes, by the names of the track's devices, without its own four.
    fn sound(&self, from: Id) -> Vec<String> {
        let records = self.desk.song.records();
        let nodes = records.of(Kind::Node);
        let its = nodes.filter(|(_, node)| node.get("own").is_none());
        let its: Vec<&str> = its.filter_map(|(id, _)| records.name(id)).collect();
        let ways = self.desk.ways(from).into_iter().map(|way| {
            let way: Vec<&str> = way.split(" > ").filter(|name| its.contains(name)).collect();
            way.join(" ")
        });
        ways.collect()
    }

    /// The cables from here to there.
    fn cables(&self, from: Id, to: Id) -> Vec<Id> {
        let records = self.desk.song.records();
        let cables = records.of(Kind::Cable).filter(|(_, cable)| {
            let end = |field| cable.get(field).and_then(Value::id);
            (end("from"), end("to")) == (Some(from), Some(to))
        });
        cables.map(|(id, _)| id).collect()
    }

    fn between(&self, from: Id, to: Id) -> usize {
        self.cables(from, to).len()
    }

    fn title(&self) -> &str {
        &self.desk.song.since(0).next_back().unwrap().title
    }

    /// The song's own answer to an edit that's fine step by step.
    fn edit_refused(&mut self, act: impl FnOnce(&mut SongDraft) -> Result<(), Refusal>) -> Refusal {
        let mut draft = self.desk.song.draft();
        act(&mut draft).unwrap();
        let steps = draft.done().0;
        self.desk.song.edit(steps, by("anna")).unwrap_err()
    }
}

fn cable(draft: &mut SongDraft, from: Id, to: Id, into: &'static str) -> Result<Id, Refusal> {
    let id = draft.new_id(Kind::Cable);
    let fields = [
        ("from", Value::Id(from)),
        ("to", to.into()),
        ("into", into.into()),
        ("amount", 5.0.into()),
    ];
    draft.step(Step::make(id, fields))?;
    Ok(id)
}

type Plain = BTreeMap<Id, Vec<(String, Value)>>;

/// Everything in the song but its racks, and what nodes have for being in one.
fn but_racks(song: &Song) -> Plain {
    let all = song.records().iter();
    let all = all.filter(|(id, _)| id.kind() != Kind::Rack);
    let all = all.map(|(id, record)| {
        let fields = record.fields();
        let fields = fields.map(|(f, value)| (f.to_string(), value.clone()));
        let fields = fields.filter(|(f, _)| !["rack", "pinned"].contains(&&**f));
        (id, fields.collect())
    });
    all.collect()
}

#[test]
fn a_group_is_only_a_name_round_its_nodes() {
    let mut line = line();
    let before = but_racks(&line.desk.song);
    let rack = line.group(&[line.one, line.two, line.tape]);
    assert_eq!(but_racks(&line.desk.song), before);
    assert_eq!(line.inside(rack), [line.tape, line.one, line.two]);
    let records = line.desk.song.records();
    assert_eq!(records.name(rack), Some("Growl"));
    assert_eq!(records.track_of(rack), Some(line.track));
    assert_eq!(line.title(), "grouped 3 devices into Growl");
    // Its name is one of the track's.
    assert_eq!(records.free_name(line.one, "growl"), "growl 2");
    line.desk.does(|draft| draft.ungroup(rack));
    assert_eq!(but_racks(&line.desk.song), before);
    assert_eq!(line.desk.song.records().of(Kind::Rack).count(), 0);
    assert_eq!(line.title(), "ungrouped Growl");
}

#[test]
fn only_neighbours_are_grouped_and_it_says_what_is_between() {
    let mut line = line();
    let (tape, one, two, three) = (line.tape, line.one, line.two, line.three);
    for (nodes, between) in [
        (vec![one, three], two),
        (vec![tape, three], one),
        (vec![tape, two, three], one),
    ] {
        let no = line.desk.refuses(|draft| draft.group(&nodes, "Growl"));
        let name = line.desk.song.records().name(between).unwrap();
        assert_eq!(no.id, Some(between), "{no}");
        assert!(no.wrong.contains(name), "{no}");
    }
    // Two sounds beside each other are neighbours: nothing goes from one through anything else into the other.
    let other = line.desk.adds(Place::In(line.track), "tape", "Other");
    let rack = line.group(&[tape, other]);
    assert_eq!(line.inside(rack), [tape, other]);
}

#[test]
fn controls_that_move_only_what_is_in_it_come_along() {
    let mut line = line();
    let (one, two, three) = (line.one, line.two, line.three);
    let inside = line.control("sway", "Inside", &[(one, "speed"), (two, "speed")]);
    let of_a_control = line.control("sway", "Of a control", &[(inside, "depth")]);
    let both = line.control("sway", "Both", &[(two, "depth"), (three, "speed")]);
    let of_both = line.control("sway", "Of both", &[(both, "depth")]);
    let idle = line.control("sway", "Idle", &[]);
    let knob = line.control("hand", "Knob", &[(one, "depth")]);
    let rack = line.group(&[one, two]);
    assert_eq!(line.inside(rack), [one, two, inside, of_a_control, knob]);
    line.desk.does(|draft| draft.ungroup(rack));

    // Any control that's named goes in, and keeps what it moves elsewhere. A macro moves only what's inside.
    let before = but_racks(&line.desk.song);
    let rack = line.group(&[one, two, both, idle]);
    let all = [one, two, inside, of_a_control, both, of_both, idle, knob];
    assert_eq!(line.inside(rack), all);
    assert_eq!(but_racks(&line.desk.song), before);
    line.desk.does(|draft| draft.ungroup(rack));
    let no = line
        .desk
        .refuses(|draft| draft.group(&[two, knob], "Growl"));
    assert_eq!((no.id, no.why), (Some(knob), Why::NotAllowed));
    assert!(no.wrong.contains("Knob also moves One"), "{no}");
}

#[test]
fn what_cannot_be_in_a_rack_is_refused_with_the_reason() {
    let mut line = line();
    let (track, one, two) = (line.track, line.one, line.two);
    let other = line.desk.track("Hats");
    let elsewhere = line.desk.adds(Place::In(other), "wobbler", "Elsewhere");
    let around = line.desk.adds(Place::In(track), "case", "Notes");
    let boxed = line.desk.adds(Place::In(around), "wobbler", "Boxed");
    let of_the_song = line.desk.adds(Place::In(Id::SONG), "hand", "Energy");
    let send = AddSend {
        from: track,
        to: other,
        level: Some(-6.0),
        tap: None,
        name: "Send".into(),
    };
    let feed = line.desk.does(|draft| draft.send(send)).0.unwrap();
    let level = line.desk.song.records().own_node(track, Part::Level);
    let level = level.unwrap();
    let missing = Id::new(Kind::Node, 999);
    for (id, words) in [
        (elsewhere, "on another"),
        (boxed, "inside a Notes box"),
        (of_the_song, "on a track"),
        (feed, "sends sound on"),
        (level, "every track has"),
        (missing, "there's no device"),
        (track, "there's no device"),
    ] {
        let no = line.desk.refuses(|draft| draft.group(&[one, id], "Growl"));
        assert_eq!(no.id, Some(id), "{no}");
        assert!(no.wrong.contains(words), "{no}");
        // And by plain steps, for those that are there and are nodes.
        if id != missing && id != track {
            let no = line.edit_refused(|draft| {
                let rack = draft.group(&[one], "Growl")?;
                draft.step(Step::set(id, "rack", rack))
            });
            assert_eq!((no.id, no.field.as_deref()), (Some(id), Some("rack")));
        }
    }
    line.desk.refuses(|draft| draft.group(&[], "Growl"));
    let rack = line.group(&[one]);
    let no = line.desk.refuses(|draft| draft.group(&[one, two], "Twice"));
    assert!(no.wrong.contains("in a rack already"), "{no}");
    for id in [one, two] {
        let no = line.edit_refused(|draft| draft.step(Step::set(id, "pinned", true)));
        assert_eq!(no.field.as_deref(), Some("pinned"), "{no}");
    }
    line.desk.refuses(|draft| draft.ungroup(one));
    line.desk.does(|draft| draft.ungroup(rack));
    line.desk.refuses(|draft| draft.ungroup(rack));

    // Master has racks as well.
    let on_master = line.desk.adds(Place::In(Id::MAIN), "wobbler", "Glue");
    let rack = line.group(&[on_master]);
    assert_eq!(line.desk.song.records().track_of(rack), Some(Id::MAIN));
}

#[test]
fn a_racks_macro_is_connected_only_to_what_is_in_there() {
    let mut line = line();
    let (track, one, two, three) = (line.track, line.one, line.two, line.three);
    let around = line.desk.adds(Place::In(track), "case", "Notes");
    let boxed = line.desk.adds(Place::In(around), "wobbler", "Boxed");
    let rack = line.group(&[one]);
    let knob = line.desk.does(|draft| draft.add_macro(rack, "Dirt")).0;
    assert_eq!(line.inside(rack), [one, knob]);
    let pin = |draft: &mut SongDraft| draft.step(Step::set(knob, "pinned", true));
    line.desk.does(pin);
    assert_eq!(line.title(), "pinned Bass Dirt");
    let first = line.desk.does(|draft| cable(draft, knob, one, "speed")).0;

    let refused = |no: Refusal| {
        let kind = no.id.unwrap().kind();
        assert_eq!((no.why, kind), (Why::NotAllowed, Kind::Cable));
        assert!(no.wrong.contains("isn't in that rack"), "{no}");
    };
    refused(line.edit_refused(|draft| cable(draft, knob, two, "speed").map(drop)));
    refused(line.edit_refused(|draft| cable(draft, knob, boxed, "speed").map(drop)));
    refused(line.edit_refused(|draft| draft.step(Step::set(first, "to", two))));
    // Into the rack with something it moves outside.
    let other = line.control("hand", "Other", &[(two, "speed")]);
    refused(line.edit_refused(|draft| draft.step(Step::set(other, "rack", rack))));
    let no = line.edit_refused(|draft| draft.step(Step::set(knob, "tempo", 20.0)));
    assert!(no.wrong.contains("the tempo"), "{no}");

    // Only the end of the edit counts, whichever way round it was put together. And a box is in there with all it holds.
    line.desk.does(|draft| {
        cable(draft, knob, two, "speed")?;
        cable(draft, knob, boxed, "speed")?;
        draft.step(Step::set(two, "rack", rack))?;
        draft.step(Step::set(around, "rack", rack))
    });
    // Another control in there may move what's outside.
    let sway = line.control("sway", "Sway", &[]);
    line.desk
        .does(|draft| draft.step(Step::set(sway, "rack", rack)));
    line.desk.does(|draft| cable(draft, sway, three, "speed"));
}

#[test]
fn ungroup_leaves_a_macro_that_moves_something_and_no_other() {
    let mut line = line();
    let (track, one, two) = (line.track, line.one, line.two);
    let rack = line.group(&[one, two]);
    let mut add = |name| line.desk.does(|draft| draft.add_macro(rack, name)).0;
    let [moves, idle, of_idle] = ["Moves", "Idle", "Of idle"].map(&mut add);
    line.desk.does(|draft| {
        cable(draft, moves, one, "speed")?;
        cable(draft, of_idle, idle, "value")?;
        draft.step(Step::set(moves, "pinned", true))
    });
    let mut left = but_racks(&line.desk.song);
    left.retain(|id, fields| {
        let names_idle = fields.iter().any(|(_, value)| *value == idle.into());
        ![idle, of_idle].contains(id) && !names_idle
    });
    line.desk.does(|draft| draft.ungroup(rack));
    assert_eq!(but_racks(&line.desk.song), left);
    let records = line.desk.song.records();
    assert_eq!(records.get(moves).unwrap().owner(), Some(track));
    let is_in_none = |node: &Record| node.get("rack").is_none() && node.get("pinned").is_none();
    assert!(records.iter().all(|(_, record)| is_in_none(record)));
    assert_eq!(line.title(), "ungrouped Growl");
}

#[test]
fn a_rack_that_is_taken_out_joins_the_sound_on_either_side() {
    let mut line = line();
    let (one, two) = (line.one, line.two);
    let sway = line.control("sway", "Sway", &[(one, "speed")]);
    let before = line.desk.ways(line.tape);
    let expected = before.iter().map(|way| way.replace("One > Two > ", ""));
    let expected: Vec<String> = expected.collect();
    assert_ne!(expected, before);
    let rack = line.group(&[one, two]);
    line.desk.does(|draft| draft.take_out_rack(rack));
    assert_eq!(line.desk.ways(line.tape), expected);
    let records = line.desk.song.records();
    let all = [one, two, sway, rack];
    assert!(all.iter().all(|id| records.get(*id).is_none()));
    assert_eq!(line.title(), "removed the rack Growl from Bass");
}

#[test]
fn undoing_a_group_never_takes_what_someone_else_put_in() {
    let mut line = line();
    let (one, two) = (line.one, line.two);
    let rack = line.group(&[one]);
    let grouped = line.desk.song.since(0).next_back().unwrap().number;
    let put = vec![Step::set(two, "rack", rack)];
    let put = line.desk.song.edit(put, by("bob")).unwrap().unwrap();
    assert_eq!(line.title(), "put Bass Two in the rack Growl");
    let before = line.desk.song.records().clone();
    let no = line.desk.song.undo(grouped, by("anna")).unwrap_err();
    assert_eq!(no.why, Why::AddedToSince, "{no}");
    let causes = no.causes.iter().map(|c| (c.change, c.who.clone()));
    let causes: Vec<_> = causes.collect();
    assert_eq!(causes, [(Some(put), Some(Who::new("bob")))]);
    assert!(before == *line.desk.song.records());
    // Once that's out again, it can.
    let out = vec![Step::clear(two, "rack")];
    line.desk.song.edit(out, by("bob")).unwrap();
    assert_eq!(line.title(), "took Bass Two out of the rack Growl");
    line.desk.song.undo(grouped, by("anna")).unwrap();
    assert!(line.desk.song.records().get(rack).is_none());
}

#[test]
fn an_undone_ungroup_brings_the_rack_back_whole() {
    let mut line = line();
    let rack = line.group(&[line.one, line.two]);
    line.desk.does(|draft| {
        let knob = draft.add_macro(rack, "Idle")?;
        draft.step(Step::set(knob, "pinned", true))
    });
    let whole = line.desk.song.records().clone();
    line.desk.does(|draft| draft.ungroup(rack));
    let ungrouped = line.desk.song.since(0).next_back().unwrap().number;
    line.desk.song.undo(ungrouped, by("anna")).unwrap();
    assert!(whole == *line.desk.song.records());
}

#[test]
fn a_racks_knob_is_not_counted_as_a_device() {
    let mut line = line();
    let rack = line.group(&[line.tape, line.one, line.two]);
    // It moves something, so it stays on the track when the rack goes.
    let knob = line.knob(rack, "Open", &[line.one]);
    line.desk.does(|draft| draft.ungroup(rack));
    assert!(line.desk.song.records().get(knob).is_some());
    let ungrouped = line.desk.song.since(0).next_back().unwrap().number;
    let back = line.desk.song.undo(ungrouped, by("anna")).unwrap();
    let lines = &line.desk.song.change(back).unwrap().lines;
    assert_eq!(lines[0], "grouped 3 devices into Growl");
}

#[test]
fn a_swap_keeps_the_rack_and_only_a_macro_stays_pinned() {
    let mut line = line();
    let one = line.one;
    let rack = line.group(&[one]);
    let knob = line.desk.does(|draft| draft.add_macro(rack, "Dirt")).0;
    let pin = |draft: &mut SongDraft| draft.step(Step::set(knob, "pinned", true));
    line.desk.does(pin);
    for (node, is) in [(knob, "sway"), (one, "pause")] {
        let swap = Swap {
            node,
            is: is.into(),
            name: None,
            box_name: "Box".into(),
            set: vec![],
        };
        line.desk.does(|draft| draft.swap(swap));
    }
    assert_eq!(line.inside(rack), [one, knob]);
    assert_eq!(line.desk.song.records().value(knob, "pinned"), None);
}

fn copy_of(rack: Id, place: Place) -> CopyRack {
    let name = "Growl 2".into();
    CopyRack { rack, place, name }
}

fn gone(ids: &[Id]) -> Vec<Cleared> {
    let all = ids.iter().map(|id| Cleared {
        id: *id,
        setting: None,
    });
    all.collect()
}

#[test]
fn a_device_between_two_of_a_racks_own_joins_it_and_no_other() {
    let mut line = line();
    let (track, tape, one, two, three) = (line.track, line.tape, line.one, line.two, line.three);
    let rack = line.group(&[one, two]);
    let mut adds = |place, is, name| line.desk.adds(place, is, name);
    let new = adds(Place::After(one), "wobbler", "New");
    let past = adds(Place::After(two), "wobbler", "Past");
    let early = adds(Place::After(tape), "wobbler", "Early");
    let last = adds(Place::In(rack), "wobbler", "Last");
    let after = adds(Place::After(rack), "wobbler", "After");
    let sway = adds(Place::In(rack), "sway", "Sway");
    assert_eq!(
        line.sound(tape),
        ["Tape Early One New Two Last After Past Three"]
    );
    assert_eq!(line.inside(rack), [one, two, new, last, sway]);
    assert!(
        [past, early, after]
            .iter()
            .all(|id| line.rack_of(*id).is_none())
    );

    // The same when it's moved there. One that was there already is still pinned.
    line.desk
        .does(|draft| draft.move_node(three, Place::After(one)));
    assert_eq!(line.rack_of(three), Some(rack));
    line.desk
        .does(|draft| draft.move_node(three, Place::In(rack)));
    line.desk
        .does(|draft| draft.move_node(past, Place::After(tape)));
    assert_eq!(
        line.sound(tape),
        ["Tape Past Early One New Two Last Three After"]
    );
    line.desk
        .does(|draft| draft.move_node(three, Place::In(track)));
    line.desk
        .does(|draft| draft.move_node(sway, Place::In(track)));
    assert_eq!(line.inside(rack), [one, two, new, last]);
    // A control has no other place to go to.
    line.desk
        .refuses(|draft| draft.move_node(sway, Place::In(track)));

    let copy = CopyNode {
        node: past,
        place: Place::After(new),
        name: "Again".into(),
        box_name: "Box".into(),
    };
    let copy = line.desk.does(|draft| draft.copy_node(copy)).0.node;
    assert_eq!(line.rack_of(copy), Some(rack));
}

#[test]
fn in_an_empty_rack_it_goes_last_on_the_track() {
    let mut line = line();
    let (track, tape, one) = (line.track, line.tape, line.one);
    let rack = line.group(&[one]);
    line.desk
        .does(|draft| draft.move_node(one, Place::In(track)));
    // Only a removal takes an empty one away.
    assert_eq!(line.inside(rack), []);
    let new = line.desk.adds(Place::In(rack), "wobbler", "New");
    assert_eq!(line.sound(tape), ["Tape Two Three One New"]);
    assert_eq!(line.inside(rack), [new]);
}

/// Beside a rack's own sources, and never so that something outside comes between.
#[test]
fn a_source_in_a_rack_goes_through_what_is_in_there() {
    let mut line = line();
    let (tape, one, two, three) = (line.tape, line.one, line.two, line.three);
    let effects = line.group(&[two, three]);
    let first = line.desk.adds(Place::In(effects), "tape", "First");
    assert_eq!(line.sound(first), ["First Two Three"]);
    let sounds = line.group(&[tape, one]);
    let second = line.desk.adds(Place::In(sounds), "tape", "Second");
    assert_eq!(line.sound(second), ["Second One Two Three"]);
    assert_eq!(line.rack_of(first), Some(effects));
    assert_eq!(line.rack_of(second), Some(sounds));
    // The first instrument is still heard once.
    assert_eq!(line.sound(tape), ["Tape One Two Three"]);
}

#[test]
fn what_leaves_a_rack_loses_the_cables_of_its_macros_and_no_others() {
    let mut line = line();
    let (track, one, two, three) = (line.track, line.one, line.two, line.three);
    let around = line.desk.adds(Place::In(track), "case", "Notes");
    let rack = line.group(&[one, two, three]);
    let knob = line.knob(rack, "Dirt", &[one, two, three]);
    let sway = line.control("sway", "Sway", &[(one, "depth")]);
    // On its own track, into a box, and on another track.
    let hats = line.desk.track("Hats");
    for (node, place) in [
        (one, Place::In(track)),
        (two, Place::In(around)),
        (three, Place::In(hats)),
    ] {
        // By a plain step, it's refused.
        let no = line.edit_refused(|draft| draft.step(Step::clear(node, "rack")));
        let its = line.cables(knob, node)[0];
        assert_eq!((no.id, no.why), (Some(its), Why::NotAllowed), "{no}");
        let (_, outcome) = line.desk.does(|draft| draft.move_node(node, place));
        assert_eq!(outcome.cleared, gone(&[its]));
        assert_eq!(line.rack_of(node), None);
    }
    assert_eq!(line.between(sway, one), 1);
    assert_eq!(line.inside(rack), [knob]);

    // Into a box that's in the same rack, or out of it, the macro still moves it. Until the box goes.
    line.desk
        .does(|draft| draft.move_node(around, Place::In(rack)));
    line.desk.does(|draft| cable(draft, knob, two, "speed"));
    line.desk
        .does(|draft| draft.move_node(two, Place::In(rack)));
    line.desk
        .does(|draft| draft.move_node(two, Place::In(around)));
    assert_eq!((line.between(knob, two), line.rack_of(two)), (1, None));
    let its = line.cables(knob, two)[0];
    let (_, outcome) = line
        .desk
        .does(|draft| draft.move_node(around, Place::In(track)));
    assert_eq!(outcome.cleared, gone(&[its]));
}

#[test]
fn a_copied_rack_has_all_that_is_in_it_and_nothing_pinned() {
    let mut line = line();
    let (track, tape, one, two) = (line.track, line.tape, line.one, line.two);
    let rack = line.group(&[one, two]);
    let knob = line.knob(rack, "Dirt", &[two]);
    line.control("sway", "Sway", &[(one, "depth")]);
    line.desk.does(|draft| {
        draft.step(Step::set(knob, "pinned", true))?;
        draft.step(Step::set(one, "set.speed", 440.0))
    });
    let copied = |line: &Line, copy: Id, on: Id| {
        assert_eq!(line.value(copy, "in"), Some(on.into()));
        assert_eq!(line.value(copy, "name"), Some("Growl 2".into()));
        let [first, second, dirt] = line.inside(copy)[..] else {
            panic!("it has three")
        };
        assert_eq!(line.value(first, "set.speed"), Some(440.0.into()));
        assert_eq!(line.value(dirt, "pinned"), None);
        assert_eq!(
            (line.between(dirt, second), line.between(dirt, two)),
            (1, 0)
        );
        let records = line.desk.song.records();
        let mut cables = records.naming_of(first, Kind::Cable);
        let moves = |id| records.value(id, "amount").is_some();
        assert!(!cables.any(moves), "what moves the first one stays with it");
    };
    let copy = copy_of(rack, Place::After(rack));
    let (copy, outcome) = line.desk.does(|draft| draft.copy_rack(copy));
    assert_eq!(outcome.copied, [(rack, copy)]);
    copied(&line, copy, track);
    assert_eq!(line.sound(tape), ["Tape One Two One Two Three"]);
    assert_eq!(line.title(), "added the rack Growl 2 to Bass");

    let hats = line.desk.track("Hats");
    let hat = line.desk.adds(Place::In(hats), "tape", "Hat");
    let copy = copy_of(rack, Place::In(hats));
    let copy = line.desk.does(|draft| draft.copy_rack(copy)).0;
    copied(&line, copy, hats);
    assert_eq!(line.sound(hat), ["Hat One Two"]);
    assert_eq!(line.value(knob, "pinned"), Some(true.into()));
}

#[test]
fn a_rack_with_an_instrument_is_copied_beside_it() {
    let mut line = line();
    let (tape, one) = (line.tape, line.one);
    let rack = line.group(&[tape, one]);
    let copy = copy_of(rack, Place::After(rack));
    let copy = line.desk.does(|draft| draft.copy_rack(copy)).0;
    let again = line.inside(copy)[0];
    for tape in [tape, again] {
        assert_eq!(line.sound(tape), ["Tape One Two Three"]);
    }
    let onto_master = copy_of(rack, Place::In(Id::MAIN));
    let no = line.desk.refuses(|draft| draft.copy_rack(onto_master));
    assert!(no.wrong.contains("the final mix"), "{no}");
}

#[test]
fn a_moved_rack_takes_all_of_it_along() {
    let mut line = line();
    let (track, tape, one, two) = (line.track, line.tape, line.one, line.two);
    let hats = line.desk.track("Hats");
    let hat = line.desk.adds(Place::In(hats), "tape", "Hat");
    let rack = line.group(&[one, two]);
    let knob = line.knob(rack, "Dirt", &[two]);
    line.desk
        .does(|draft| draft.step(Step::set(knob, "pinned", true)));
    let sway = line.control("sway", "Sway", &[(one, "depth")]);
    let energy = line.desk.adds(Place::In(Id::SONG), "hand", "Energy");
    line.desk.does(|draft| cable(draft, energy, one, "speed"));
    let stays = line.cables(sway, one)[0];

    // On its own track nothing is lost.
    let (_, outcome) = line
        .desk
        .does(|draft| draft.move_rack(rack, Place::In(track)));
    assert_eq!(outcome.cleared, []);
    assert_eq!(line.sound(tape), ["Tape Three One Two"]);
    let (_, outcome) = line
        .desk
        .does(|draft| draft.move_rack(rack, Place::After(hat)));
    assert_eq!(outcome.cleared, gone(&[stays]));
    let told = &line.desk.song.since(0).next_back().unwrap().lines;
    let moved: Vec<_> = told.iter().filter(|told| told.contains("moved")).collect();
    assert_eq!(
        moved,
        ["moved the rack Growl from Bass to Hats"],
        "{told:#?}"
    );
    assert_eq!(line.sound(tape), ["Tape Three"]);
    assert_eq!(line.sound(hat), ["Hat One Two"]);
    assert_eq!(line.inside(rack), [one, two, knob]);
    let on = |id| line.value(id, "in").and_then(|on| on.id());
    assert!(
        [rack, one, two, knob]
            .iter()
            .all(|id| on(*id) == Some(hats))
    );
    assert_eq!((line.between(knob, two), line.between(energy, one)), (1, 1));
    assert_eq!(line.value(knob, "pinned"), Some(true.into()));

    let around = line.desk.adds(Place::In(track), "case", "Notes");
    let boxed = line.desk.adds(Place::In(around), "tape", "Boxed");
    let other = line.group(&[tape, line.three]);
    for (place, words) in [
        (Place::In(other), "no rack is in a rack"),
        (Place::After(tape), "inside another rack"),
        (Place::In(around), "directly on a track"),
        (Place::After(boxed), "directly on a track"),
    ] {
        let no = line.desk.refuses(|draft| draft.move_rack(rack, place));
        assert!(no.wrong.contains(words), "{no}");
    }
}

/// Two sounds that each go through an effect of their own in one rack. Anywhere else each effect would get both.
#[test]
fn nothing_goes_twice_through_a_rack_that_takes_two_sounds() {
    let mut line = line();
    let (track, tape, one, two, three) = (line.track, line.tape, line.one, line.two, line.three);
    let other = line.desk.adds(Place::After(three), "tape", "Other");
    let its = line.desk.adds(Place::After(other), "wobbler", "Its");
    // They go to different places. Together at both, each would be heard twice.
    let rack = line.group(&[one, its]);
    let new = line.desk.adds(Place::In(rack), "wobbler", "New");
    assert_eq!(line.sound(other), ["Other Its New"]);
    assert_eq!(line.sound(tape), ["Tape One Two Three"]);
    line.desk.does(|draft| draft.take_out(new));
    line.desk.does(|draft| draft.ungroup(rack));

    let rack = line.group(&[three, its]);
    let copy = copy_of(rack, Place::After(rack));
    for no in [
        line.desk
            .refuses(|draft| draft.move_rack(rack, Place::After(tape))),
        line.desk.refuses(|draft| draft.copy_rack(copy)),
    ] {
        assert_eq!((no.id, no.why), (Some(rack), Why::NotAllowed));
        assert!(no.wrong.contains("louder"), "{no}");
    }
    // One that goes last in there gets each once.
    line.desk.adds(Place::In(rack), "wobbler", "Last");
    assert_eq!(line.sound(other), ["Other Its Last"]);
    assert_eq!(line.sound(tape), ["Tape One Two Three Last"]);
    line.desk.does(|draft| draft.ungroup(rack));

    // One that comes in halfway is no reason to refuse it.
    let halfway = line.desk.adds(Place::After(one), "tape", "Halfway");
    assert_eq!(line.sound(halfway), ["Halfway Two Three Last"]);
    let rack = line.group(&[one, two]);
    line.desk
        .does(|draft| draft.move_rack(rack, Place::In(track)));
    assert_eq!(line.sound(halfway), ["Halfway Three Last One Two"]);
    assert_eq!(line.sound(tape), ["Tape Three Last One Two"]);
}

#[test]
fn a_copied_track_has_its_racks() {
    let mut line = line();
    let (track, one, two) = (line.track, line.one, line.two);
    let rack = line.group(&[one, two]);
    let knob = line.knob(rack, "Dirt", &[two]);
    line.desk
        .does(|draft| draft.step(Step::set(knob, "pinned", true)));
    let copy = CopyTrack {
        track,
        name: "Copy".into(),
        colour: None,
    };
    let copy = line.desk.does(|draft| draft.copy_track(copy)).0;
    let records = line.desk.song.records();
    let mut racks = records.of(Kind::Rack).map(|(id, _)| id);
    let new = racks.find(|id| *id != rack).unwrap();
    assert_eq!(
        (records.name(new), records.track_of(new)),
        (Some("Growl"), Some(copy))
    );
    let [_, second, dirt] = line.inside(new)[..] else {
        panic!("it has three")
    };
    assert_eq!(line.between(dirt, second), 1);
    assert_eq!(line.value(dirt, "pinned"), None);
    assert_eq!(line.value(knob, "pinned"), Some(true.into()));
    assert_eq!(line.inside(rack), [one, two, knob]);
}

#[test]
fn a_new_instrument_is_in_the_rack_the_old_one_was_in() {
    let swap = |line: &mut Line, name: &str| {
        let swap = SwapInstrument {
            track: line.track,
            is: "tape".into(),
            name: name.into(),
            box_name: "Box".into(),
            set: vec![],
        };
        line.desk
            .does(|draft| draft.swap_instrument(swap))
            .0
            .added
            .node
    };
    let mut line = line();
    let (tape, one) = (line.tape, line.one);
    let rack = line.group(&[tape, one]);
    let new = swap(&mut line, "New");
    assert_eq!(line.inside(rack), [one, new]);
    assert_eq!(line.sound(new), ["New One Two Three"]);
    line.desk.does(|draft| draft.ungroup(rack));
    // Even if it was all there was.
    let rack = line.group(&[new]);
    let newer = swap(&mut line, "Newer");
    assert_eq!(line.inside(rack), [newer]);
    // One of two sources wasn't in it, so the new one isn't. Nothing is left in there then.
    line.desk.adds(Place::After(newer), "tape", "Beside");
    let newest = swap(&mut line, "Newest");
    assert_eq!(line.rack_of(newest), None);
    assert!(line.desk.song.records().get(rack).is_none());
}

#[test]
fn an_instrument_in_a_rack_that_is_off_is_not_heard_beside_another() {
    let mut line = line();
    let (track, tape) = (line.track, line.tape);
    let heard = |line: &Line| heard_sources(line.desk.song.records(), track);
    let beside = line.desk.adds(Place::In(track), "tape", "Beside");
    assert_eq!(heard(&line), [tape, beside]);
    let rack = line.group(&[tape]);
    line.switch(rack, false);
    assert_eq!(heard(&line), [beside]);
    line.switch(rack, true);
    assert_eq!(heard(&line), [tape, beside]);
    // Once it's all there is, what comes in its place is in that rack too, so it counts as if the rack were on.
    line.switch(rack, false);
    line.desk.does(|draft| draft.take_out(beside));
    assert_eq!(heard(&line), [tape]);
    line.desk
        .does(|draft| draft.step(Step::set(tape, "on", false)));
    assert_eq!(heard(&line), []);
}

#[test]
fn a_rack_goes_with_the_last_that_is_removed() {
    let mut line = line();
    let (one, two) = (line.one, line.two);
    let rack = line.group(&[one, two]);
    line.desk.does(|draft| draft.take_out(one));
    assert_eq!(line.inside(rack), [two]);
    let (_, outcome) = line.desk.does(|draft| draft.take_out(two));
    assert!(outcome.gone.contains(&rack));
    // A macro keeps it.
    let rack = line.group(&[line.three]);
    let knob = line.knob(rack, "Dirt", &[line.three]);
    line.desk.does(|draft| draft.take_out(line.three));
    assert_eq!(line.inside(rack), [knob]);
    line.desk.does(|draft| draft.take_out(knob));
    assert!(line.desk.song.records().get(rack).is_none());
}

/// Sound from one to the other, as well as by the way it goes already.
fn sound(draft: &mut SongDraft, from: Id, to: Id) -> Result<Id, Refusal> {
    let id = draft.new_id(Kind::Cable);
    let fields = [
        ("from", Value::Id(from)),
        ("to", to.into()),
        ("into", "sound".into()),
    ];
    draft.step(Step::make(id, fields))?;
    Ok(id)
}

impl Line {
    fn wire(&mut self, from: Id, to: Id) -> Id {
        self.desk.does(|draft| sound(draft, from, to)).0
    }

    fn switch(&mut self, rack: Id, on: bool) {
        self.desk.does(|draft| draft.switch_rack(rack, on));
    }

    fn cant_be_off(&mut self, rack: Id) -> Refusal {
        let no = self.edit_refused(|draft| draft.switch_rack(rack, false));
        assert_eq!((no.id, no.field.as_deref()), (Some(rack), Some("on")));
        assert!(no.wrong.starts_with("with the rack Growl off"), "{no}");
        no
    }
}

#[test]
fn a_rack_that_is_off_says_so_and_leaves_each_switch_as_it_is() {
    let mut line = line();
    let (one, two) = (line.one, line.two);
    let off = |draft: &mut SongDraft| draft.step(Step::set(two, "on", false));
    line.desk.does(off);
    let rack = line.group(&[one, two]);
    let before = line.desk.song.records().clone();
    line.switch(rack, false);
    assert_eq!(line.title(), "switched off the rack Growl on Bass");
    let records = line.desk.song.records();
    assert_eq!(records.value(rack, "on"), Some(false.into()));
    let own = [one, two].map(|id| records.value(id, "on"));
    assert_eq!(own, [Some(true.into()), Some(false.into())]);
    // It can't say that it's on.
    let no = line.edit_refused(|draft| draft.step(Step::set(rack, "on", true)));
    assert!(no.fix.contains("only be off, or left out"), "{no}");
    line.switch(rack, true);
    assert_eq!(line.title(), "switched on the rack Growl on Bass");
    assert!(before == *line.desk.song.records());
}

#[test]
fn a_rack_cannot_be_off_where_sound_would_come_out_twice() {
    // A way round all of it, and round only a part.
    for inside in [1, 2, 3] {
        let mut line = line();
        let nodes = [line.one, line.two, line.three];
        let past = line.wire(line.tape, line.two);
        let rack = line.group(&nodes[..inside]);
        let no = line.cant_be_off(rack);
        let says = "the sound of Tape would get to Two twice, and be too loud: through One, and also Tape > Two";
        assert!(no.wrong.ends_with(says), "{no}");
        line.desk.does(|draft| draft.step(Step::Remove(past)));
        line.switch(rack, false);
        // Nor can such a cable come while it's off, or come back.
        let (tape, two) = (line.tape, line.two);
        let no = line.edit_refused(|draft| sound(draft, tape, two).map(drop));
        assert_eq!(no.id, Some(rack), "{no}");
        let removed = line.desk.song.since(0).nth_back(1).unwrap().number;
        let no = line.desk.song.undo(removed, by("anna")).unwrap_err();
        let last = line.desk.song.since(0).next_back().unwrap().number;
        assert!(no.wrong.contains("twice"), "{no}");
        assert!(no.causes.iter().any(|cause| cause.change == Some(last)));
        line.switch(rack, true);
        line.desk.song.undo(removed, by("anna")).unwrap();
    }
    // It splits and joins inside, or it leaves by two ways that join behind it.
    let mut line = line();
    line.wire(line.one, line.three);
    let rack = line.group(&[line.one, line.two, line.three]);
    line.cant_be_off(rack);
    line.desk.does(|draft| draft.ungroup(rack));
    let rack = line.group(&[line.one, line.two]);
    line.cant_be_off(rack);
    line.desk.does(|draft| draft.ungroup(rack));
}

#[test]
fn a_rack_can_be_off_where_only_others_split_and_join() {
    // Before it, and in a rack with the instrument, which is silent then.
    let mut line = line();
    line.wire(line.tape, line.two);
    let rack = line.group(&[line.three]);
    line.switch(rack, false);
    let rack = line.group(&[line.tape, line.one]);
    line.switch(rack, false);

    // On a track that others send to, while they're also heard without it.
    let space = line.desk.track("Space");
    let room = line.desk.adds(Place::In(space), "wobbler", "Room");
    let send = AddSend {
        from: line.track,
        to: space,
        level: Some(-6.0),
        tap: None,
        name: "Send".into(),
    };
    line.desk.does(|draft| draft.send(send));
    let rack = line.group(&[room]);
    line.switch(rack, false);
    let hats = line.desk.track("Hats");
    let send = AddSend {
        from: hats,
        to: space,
        level: None,
        tap: Some("before"),
        name: "Send".into(),
    };
    line.desk.does(|draft| draft.send(send));
}

/// It would be the first track that's refused otherwise, and not the rack.
#[test]
fn a_rack_cannot_be_off_on_a_final_mix_that_splits_before_any_track_comes_in() {
    let mut desk = Desk::new(nodes_with_a_macro());
    let one = desk.adds(Place::In(Id::MAIN), "wobbler", "One");
    let own = |desk: &Desk, part| desk.song.records().own_node(Id::MAIN, part).unwrap();
    let (first, mute) = (own(&desk, Part::In), own(&desk, Part::Mute));
    let rack = desk.does(|draft| draft.group(&[one], "Growl")).0;
    desk.does(|draft| draft.switch_rack(rack, false));
    let mut draft = desk.song.draft();
    sound(&mut draft, first, mute).unwrap();
    let steps = draft.done().0;
    let no = desk.song.edit(steps, by("anna")).unwrap_err();
    assert!(
        no.wrong.contains("the sound of In would get to Mute twice"),
        "{no}"
    );
    // And with the way past it, it stays on, and a track can come.
    desk.does(|draft| draft.switch_rack(rack, true));
    desk.does(|draft| sound(draft, first, mute));
    desk.track("Bass");
    // An instrument in the rack is something that sounds, though not while it's off. So this one can be.
    let mut line = line();
    line.wire(line.one, line.three);
    let rack = line.group(&[line.tape, line.one, line.two, line.three]);
    line.switch(rack, false);
}

/// A loop is never refused for being loud. But a way past one is a way like any other.
#[test]
fn sound_that_goes_round_through_a_delay_is_not_a_way_round_a_rack() {
    let mut line = line();
    let (one, two, three) = (line.one, line.two, line.three);
    let echo = line.desk.adds(Place::In(line.track), "pause", "Echo");
    line.wire(echo, two);
    for inside in [&[two, three, echo][..], &[one, two, three, echo]] {
        let rack = line.group(inside);
        line.switch(rack, false);
        line.desk.does(|draft| draft.ungroup(rack));
        for id in inside {
            line.desk
                .does(|draft| draft.step(Step::set(*id, "on", true)));
        }
    }
    // With the Delay outside, it still goes round, as with the device itself off.
    let rack = line.desk.does(|draft| {
        let rack = draft.new_id(Kind::Rack);
        let fields = [("in", Value::Id(line.track)), ("name", "Growl".into())];
        draft.step(Step::make(rack, fields))?;
        draft.step(Step::set(three, "rack", rack))?;
        Ok(rack)
    });
    line.switch(rack.0, false);
    line.desk.does(|draft| draft.ungroup(rack.0));
    line.desk
        .does(|draft| draft.step(Step::set(three, "on", true)));
    // The dry sound beside all of it.
    let mute = line.desk.song.records().own_node(line.track, Part::Mute);
    let dry = line.wire(one, mute.unwrap());
    let rack = line.group(&[two, three, echo]);
    let no = line.cant_be_off(rack);
    assert!(no.wrong.contains("the sound of One would get to"), "{no}");
    // Without the dry sound, the same loop may.
    line.desk.does(|draft| draft.step(Step::Remove(dry)));
    line.switch(rack, false);
}

#[test]
fn a_way_past_a_rack_through_a_delay_counts_if_it_does_not_go_back() {
    let mut line = line();
    let (one, two) = (line.one, line.two);
    let echo = line.desk.adds(Place::After(two), "pause", "Echo");
    line.wire(one, echo);
    let rack = line.group(&[two]);
    let no = line.cant_be_off(rack);
    let says = "the sound of One would get to Echo twice, and be too loud: through Two, and also One > Echo";
    assert!(no.wrong.ends_with(says), "{no}");
    // And one that's all the way through it.
    line.desk.does(|draft| draft.ungroup(rack));
    let mute = line.desk.song.records().own_node(line.track, Part::Mute);
    line.wire(echo, mute.unwrap());
    let rack = line.group(&[line.three]);
    let no = line.cant_be_off(rack);
    assert!(no.wrong.contains("through Three, and also Echo > "), "{no}");
}

#[test]
fn ungrouping_a_rack_that_is_off_switches_each_of_its_devices_off() {
    let mut line = line();
    let (one, two) = (line.one, line.two);
    line.desk
        .does(|draft| draft.step(Step::set(two, "on", false)));
    let rack = line.group(&[one, two]);
    line.switch(rack, false);
    let whole = line.desk.song.records().clone();
    line.desk.does(|draft| draft.ungroup(rack));
    assert_eq!(line.title(), "ungrouped Growl");
    let records = line.desk.song.records();
    let own = [one, two, line.three].map(|id| records.value(id, "on").unwrap());
    assert_eq!(own, [false.into(), false.into(), true.into()]);
    let ungrouped = line.desk.song.since(0).next_back().unwrap().number;
    line.desk.song.undo(ungrouped, by("anna")).unwrap();
    assert!(whole == *line.desk.song.records());
}

/// A copy that gets changes in another order is told what's in the way. What's only gone over again isn't asked.
#[test]
fn landing_is_asked_whether_sound_comes_out_twice_and_going_over_it_again_is_not() {
    let mut line = line();
    let rack = line.group(&[line.one]);
    let mut sounding = line.desk.song.records().clone();
    line.switch(rack, false);
    let facts = |line: &Line| {
        let last = line.desk.song.since(0).next_back().unwrap();
        last.facts.clone()
    };
    let off = facts(&line);
    line.switch(rack, true);
    let cable = line.wire(line.tape, line.two);
    let wired = facts(&line);
    sounding.would_apply(&wired).unwrap();
    sounding.apply(off).unwrap();
    let no = sounding.would_apply(&wired).unwrap_err();
    assert!(no.causes.iter().any(|cause| cause.id == Some(rack)), "{no}");
    assert_eq!(sounding.apply(wired.clone()), Err(no));
    assert!(sounding.get(cable).is_none());
    sounding.apply_again(wired).unwrap();
    // Then it's no reason to refuse anything else.
    let other = line.wire(line.tape, line.three);
    sounding.apply(facts(&line)).unwrap();
    assert!(sounding.get(other).is_some());
}

/// Without the other sound, another cable is the one that goes back, and then there are two ways. They were there before too.
#[test]
fn a_cable_can_always_be_taken_away_beside_a_rack_that_is_off() {
    let mut desk = Desk::new(nodes_with_a_macro());
    let track = desk.track("Bass");
    let mut adds = |is, name| desk.adds(Place::In(track), is, name);
    let [tape, other] = ["Tape", "Other"].map(|name| adds("tape", name));
    let one = adds("wobbler", "One");
    let echo = adds("pause", "Echo");
    let two = adds("wobbler", "Two");
    let mute = desk.song.records().own_node(track, Part::Mute).unwrap();
    let all = desk.song.records().of(Kind::Cable);
    let there = |id: &Id| [tape, other, one, echo, two].contains(id);
    let old = all.filter(|(_, cable)| there(&cable.get("from").unwrap().id().unwrap()));
    let old: Vec<Id> = old.map(|(id, _)| id).collect();
    let built = desk.does(|draft| {
        for id in &old {
            draft.step(Step::Remove(*id))?;
        }
        for (from, to) in [
            (tape, two),
            (two, one),
            (one, echo),
            (two, echo),
            (echo, two),
        ] {
            sound(draft, from, to)?;
        }
        sound(draft, two, mute)?;
        let last = sound(draft, other, echo)?;
        let rack = draft.new_id(Kind::Rack);
        let fields = [("in", Value::Id(track)), ("name", "Growl".into())];
        draft.step(Step::make(rack, fields))?;
        draft.step(Step::set(one, "rack", rack))?;
        draft.switch_rack(rack, false)?;
        Ok((rack, last))
    });
    let (rack, last) = built.0;
    desk.does(|draft| draft.step(Step::Remove(last)));
    // Nor is anything else refused from then on. But once it's on, it can't go off.
    desk.does(|draft| draft.add_node(common::desk::node(Place::In(track), "wobbler", "Three")));
    let on = vec![Step::clear(rack, "on")];
    let on = desk.song.edit(on, by("anna")).unwrap().unwrap();
    let steps = vec![Step::set(rack, "on", false)];
    let no = desk.song.edit(steps, by("anna")).unwrap_err();
    assert!(no.wrong.contains("twice"), "{no}");
    let no = desk.song.undo(on, by("anna")).unwrap_err();
    assert!(no.wrong.contains("twice"), "{no}");
}

/// What only the rack kept silent isn't suddenly heard, wherever it goes.
#[test]
fn what_leaves_a_rack_that_is_off_is_switched_off_by_itself() {
    let mut line = line();
    let (track, one, two, three) = (line.track, line.one, line.two, line.three);
    let around = line.desk.adds(Place::In(track), "case", "Notes");
    let inner = line.desk.adds(Place::In(around), "wobbler", "Inner");
    let hats = line.desk.track("Hats");
    let rack = line.group(&[one, two]);
    line.desk
        .does(|draft| draft.move_node(around, Place::In(rack)));
    line.switch(rack, false);
    let whole = line.desk.song.records().clone();
    let is_on = |line: &Line, id: Id| line.desk.song.records().value(id, "on").unwrap();
    for (node, place) in [
        (one, Place::After(three)),
        (one, Place::In(hats)),
        (around, Place::In(hats)),
        (inner, Place::In(track)),
    ] {
        line.desk.does(|draft| draft.move_node(node, place));
        assert_eq!(line.rack_of(node), None);
        assert_eq!(is_on(&line, node), false.into());
        let moved = line.desk.song.since(0).next_back().unwrap().number;
        line.desk.song.undo(moved, by("anna")).unwrap();
        assert!(whole == *line.desk.song.records());
    }
    // In there it's silent with the rest, so its own switch stays.
    let other = line.group(&[three]);
    line.switch(other, false);
    line.desk
        .does(|draft| draft.move_node(one, Place::In(other)));
    assert_eq!(line.rack_of(one), Some(other));
    assert_eq!(is_on(&line, one), true.into());
    line.desk
        .does(|draft| draft.move_node(three, Place::In(rack)));
    assert_eq!(line.rack_of(three), Some(rack));
    assert_eq!(is_on(&line, three), true.into());

    let copy = |line: &mut Line, node, place| {
        let copy = CopyNode {
            node,
            place,
            name: "Again".into(),
            box_name: "Box".into(),
        };
        line.desk.does(|draft| draft.copy_node(copy)).0.node
    };
    let inside = copy(&mut line, two, Place::In(rack));
    assert_eq!(is_on(&line, inside), true.into());
    for place in [Place::In(track), Place::In(hats)] {
        let outside = copy(&mut line, two, place);
        assert_eq!(line.rack_of(outside), None);
        assert_eq!(is_on(&line, outside), false.into());
    }
    assert_eq!(is_on(&line, two), true.into());
    // From one that's on, it's as it was.
    line.switch(rack, true);
    line.desk
        .does(|draft| draft.move_node(two, Place::In(hats)));
    assert_eq!(is_on(&line, two), true.into());
}

#[test]
fn a_copied_rack_is_off_if_the_first_is_and_so_is_a_moved_one() {
    let mut line = line();
    let (track, one, two) = (line.track, line.one, line.two);
    let hats = line.desk.track("Hats");
    let rack = line.group(&[one, two]);
    line.switch(rack, false);
    line.desk
        .does(|draft| draft.copy_rack(copy_of(rack, Place::After(rack))));
    line.desk
        .does(|draft| draft.copy_rack(copy_of(rack, Place::In(hats))));
    let copy = CopyTrack {
        track,
        name: "Bass 2".into(),
        colour: None,
    };
    line.desk.does(|draft| draft.copy_track(copy));
    line.desk
        .does(|draft| draft.move_rack(rack, Place::In(hats)));
    let records = line.desk.song.records();
    let racks: Vec<_> = records.of(Kind::Rack).collect();
    assert_eq!(racks.len(), 5);
    for (id, rack) in racks {
        assert_eq!(rack.get("on"), Some(&false.into()));
        // Each keeps its own switch.
        let mut inside = records.naming_of(id, Kind::Node);
        assert!(inside.all(|node| records.value(node, "on") == Some(true.into())));
    }
}

#[test]
fn a_rack_that_is_off_cannot_go_where_sound_would_come_out_twice() {
    let mut line = line();
    let (tape, one, two, three) = (line.tape, line.one, line.two, line.three);
    line.wire(tape, two);
    let rack = line.group(&[three]);
    line.switch(rack, false);
    let place = Place::After(one);
    let moved = line.edit_refused(|draft| draft.move_rack(rack, place));
    let copied = line.edit_refused(|draft| draft.copy_rack(copy_of(rack, place)).map(drop));
    for no in [moved, copied] {
        assert!(
            no.wrong
                .contains("the sound of Tape would get to Two twice"),
            "{no}"
        );
    }
    line.switch(rack, true);
    line.desk.does(|draft| draft.move_rack(rack, place));
}

/// If One also goes somewhere else than Two, the rest of the rack isn't passed by where both would go to the same place.
#[test]
fn only_the_end_of_a_rack_goes_on_from_its_new_place() {
    for (is_dry, ways) in [(false, vec!["One Two"]), (true, vec!["One", "One Two"])] {
        for with_source in [false, true] {
            let mut line = line();
            let (tape, one, two, three) = (line.tape, line.one, line.two, line.three);
            let hats = line.desk.track("Hats");
            let mute = line.desk.song.records().own_node(line.track, Part::Mute);
            // Beside Two into Three, or past Three.
            let to = if is_dry { three } else { mute.unwrap() };
            line.desk.does(|draft| {
                let id = draft.new_id(Kind::Cable);
                let ends = [("from", Value::Id(one)), ("to", to.into())];
                let into = [("into", "sound".into())];
                draft.step(Step::make(id, ends.into_iter().chain(into)))
            });
            let inside = [tape, one, two];
            let rack = line.group(&inside[usize::from(!with_source)..]);
            let place = Place::In(hats);
            let copy = line
                .desk
                .does(|draft| draft.copy_rack(copy_of(rack, place)));
            let copy = line.inside(copy.0)[usize::from(with_source)];
            let mut its = line.sound(copy);
            its.sort();
            assert_eq!(its, ways, "copied, with a source: {with_source}");
            let copied = line.desk.song.since(0).next_back().unwrap().number;
            line.desk.song.undo(copied, by("anna")).unwrap();
            line.desk.does(|draft| draft.move_rack(rack, place));
            let mut its = line.sound(one);
            its.sort();
            assert_eq!(its, ways, "moved, with a source: {with_source}");
        }
    }
}

#[test]
fn the_only_device_of_a_rack_stays_where_it_is_in_there_and_after_it() {
    let mut line = line();
    let two = line.two;
    let rack = line.group(&[two]);
    let knob = line.knob(rack, "Dirt", &[two]);
    let mut draft = line.desk.song.draft();
    draft.move_node(two, Place::In(rack)).unwrap();
    assert_eq!(draft.done().0, []);

    let its = line.cables(knob, two);
    line.switch(rack, false);
    let (_, outcome) = line
        .desk
        .does(|draft| draft.move_node(two, Place::After(rack)));
    assert_eq!(outcome.cleared, gone(&its));
    assert_eq!(line.inside(rack), [knob]);
    assert_eq!(line.sound(line.tape), ["Tape One Two Three"]);
    assert_eq!(line.value(two, "on"), Some(false.into()));
}

/// Only an edit is asked where a rack's macro goes. Two changes can each be right and give this together, and a file with it opens.
#[test]
fn a_macro_that_reaches_outside_its_rack_still_lands() {
    let mut line = line();
    let (track, one, two) = (line.track, line.one, line.two);
    let rack = line.group(&[one, two]);
    let knob = line.knob(rack, "Dirt", &[]);
    let mut landed = line.desk.song.records().clone();
    let newest = |line: &Line| {
        let change = line.desk.song.since(0).next_back().unwrap();
        (change.number, change.facts.clone())
    };
    line.desk
        .does(|draft| draft.move_node(two, Place::In(track)));
    let (moved, facts) = newest(&line);
    landed.apply(facts).unwrap();
    line.desk.song.undo(moved, by("anna")).unwrap();
    let its = line.desk.does(|draft| cable(draft, knob, two, "speed")).0;
    landed.apply(newest(&line).1).unwrap();
    assert!(landed.get(its).is_some() && landed.value(two, "rack").is_none());
    landed.check().unwrap();
}

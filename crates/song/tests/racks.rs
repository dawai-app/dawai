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
fn copies_and_what_goes_elsewhere_leave_the_rack_behind() {
    let mut line = line();
    let (track, one, two) = (line.track, line.one, line.two);
    let hats = line.desk.track("Hats");
    let around = line.desk.adds(Place::In(track), "case", "Notes");
    let rack = line.group(&[one, two]);
    line.desk.does(|draft| {
        let knob = draft.add_macro(rack, "Dirt")?;
        draft.step(Step::set(knob, "pinned", true))?;
        cable(draft, knob, two, "speed")
    });
    let in_racks = |line: &Line| {
        let records = line.desk.song.records();
        assert_eq!(records.of(Kind::Rack).count(), 1);
        let nodes = records.of(Kind::Node);
        let has = |node: &Record| node.get("rack").is_some() || node.get("pinned").is_some();
        nodes.filter(|(_, node)| has(node)).count()
    };
    assert_eq!(in_racks(&line), 3);
    let copy = CopyTrack {
        track,
        name: "Copy".into(),
        colour: None,
    };
    line.desk.does(|draft| draft.copy_track(copy));
    let copy = CopyNode {
        node: one,
        place: Place::After(one),
        name: "Again".into(),
        box_name: "Box".into(),
    };
    line.desk.does(|draft| draft.copy_node(copy));
    assert_eq!(in_racks(&line), 3);
    let there = Place::In(hats);
    line.desk.does(|draft| draft.move_node(one, there));
    assert_eq!(in_racks(&line), 2);
    let there = Place::In(around);
    line.desk.does(|draft| draft.move_node(two, there));
    assert_eq!(in_racks(&line), 1);
    // The rack's macro still moves that one. Only an edit that connects it is asked where to: landing isn't, nor is a file.
    let mut landed = Records::new(nodes_with_a_macro());
    for change in line.desk.song.since(0) {
        landed.apply(change.facts.clone()).unwrap();
    }
    assert!(landed == *line.desk.song.records());
    landed.check().unwrap();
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

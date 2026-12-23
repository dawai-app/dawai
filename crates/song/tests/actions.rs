//! Actions, seen by what the sound goes through afterwards. "How nodes are joined" in plan/tools.md has the rules.
use common::{by, with_tracks};
use song::random::{Dice, allowed};
use song::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod common;

/// Beside the usual ones: a source, one that plays notes, and a control that follows them.
fn nodes() -> Arc<Nodes> {
    let hum = NodeInfo {
        id: "hum",
        gives_sound: true,
        ..NodeInfo::default()
    };
    let horn = NodeInfo {
        id: "horn",
        plays_notes: true,
        ..hum.clone()
    };
    let swell = NodeInfo {
        id: "swell",
        plays_notes: true,
        ..NodeInfo::default()
    };
    Arc::new(with_tracks(vec![hum, horn, swell]))
}

fn node(place: Place, is: &str, name: &str) -> AddNode {
    AddNode {
        place,
        is: is.into(),
        name: name.into(),
        box_name: "Box".into(),
        set: vec![],
    }
}

/// What an outcome says of what's lost, by looking at all of the song before and after.
fn lost(before: &Records, after: &Records) -> [Vec<Id>; 3] {
    let tracks = |records: &Records| {
        let all = records.of(Kind::Track).map(|(id, _)| id);
        all.filter(|id| records.goes_nowhere(*id))
            .collect::<BTreeSet<_>>()
    };
    // The nodes with a cable of this kind: at which end they are, and whether it's one that counts.
    let nodes = |records: &Records, end: &str, counts: &dyn Fn(&NodeInfo, &Record) -> bool| {
        let all = records.of(Kind::Cable).filter_map(|(_, cable)| {
            let id = cable.get(end)?.id()?;
            let is = records.get(id)?.get("is")?.text()?;
            counts(records.nodes().get(is)?, cable).then_some(id)
        });
        all.filter(|id| id.kind() == Kind::Node)
            .collect::<BTreeSet<_>>()
    };
    let triggered = |records: &Records| {
        nodes(records, "to", &|info, cable| {
            let into = cable.get("into").and_then(Value::text);
            into.is_some() && into == info.inputs.get(1).copied()
        })
    };
    let moving = |records: &Records| nodes(records, "from", &|info, _| !info.gives_sound);
    let there = |id: &Id| before.get(*id).is_some() && after.get(*id).is_some();
    let gone = |was: BTreeSet<Id>, is: BTreeSet<Id>| {
        let gone = was.difference(&is).copied();
        gone.filter(there).collect()
    };
    [
        gone(tracks(after), tracks(before)),
        gone(triggered(before), triggered(after)),
        gone(moving(before), moving(after)),
    ]
}

/// The outcome is worked out from what the edit touched. This compares it with looking at everything.
#[track_caller]
fn is_the_whole_outcome(outcome: &Outcome, before: &Records, after: &Records) {
    let new = |of: &Records, than: &Records| {
        let ids = of.iter().map(|(id, _)| id);
        ids.filter(|id| than.get(*id).is_none()).collect::<Vec<_>>()
    };
    assert_eq!(outcome.made, new(after, before));
    assert_eq!(outcome.gone, new(before, after));
    let says = [
        &outcome.go_nowhere,
        &outcome.lost_trigger,
        &outcome.move_nothing,
    ];
    assert_eq!(says.map(Vec::clone), lost(before, after));
}

/// An edit that's put together step by step, and then done.
struct Desk {
    song: Song,
}

impl Desk {
    fn new() -> Desk {
        Desk {
            song: Song::new(nodes()),
        }
    }

    #[track_caller]
    fn does<T>(&mut self, act: impl FnOnce(&mut SongDraft) -> Result<T, Refusal>) -> (T, Outcome) {
        let before = self.song.records().clone();
        let mut draft = self.song.draft();
        let given = act(&mut draft).unwrap_or_else(|no| panic!("{no}"));
        let expected = draft.records().clone();
        let (steps, outcome) = draft.done();
        assert!(before == *self.song.records(), "a draft changes nothing");
        assert!(self.song.records().lookups_are_right());
        let change = self
            .song
            .edit(steps, by("anna"))
            .unwrap_or_else(|no| panic!("{no}"));
        assert!(
            expected == *self.song.records(),
            "the steps do what the draft showed"
        );
        is_the_whole_outcome(&outcome, &before, self.song.records());
        // It's one undo.
        let mut other = self.song.clone();
        other
            .undo(change.expect("it did something"), by("anna"))
            .unwrap();
        assert!(before == *other.records());
        (given, outcome)
    }

    fn track(&mut self, name: &str) -> Id {
        self.does(|draft| {
            draft.add_track(AddTrack {
                name: name.into(),
                ..AddTrack::default()
            })
        })
        .0
    }

    #[track_caller]
    fn adds(&mut self, place: Place, is: &str, name: &str) -> Id {
        self.does(|draft| draft.add_node(node(place, is, name)))
            .0
            .node
    }

    #[track_caller]
    fn refuses<T>(&mut self, act: impl FnOnce(&mut SongDraft) -> Result<T, Refusal>) -> Refusal {
        let before = self.song.records().clone();
        let mut draft = self.song.draft();
        let refusal = act(&mut draft).err().expect("it's refused");
        assert!(before == *draft.records(), "nothing of it is left");
        assert_eq!(draft.done(), (vec![], Outcome::default()));
        refusal
    }

    /// Every way the sound of a node takes through what holds it, by name.
    fn ways(&self, from: Id) -> Vec<String> {
        ways(self.song.records(), from)
    }
}

fn ways(records: &Records, from: Id) -> Vec<String> {
    let name = records.name(from).unwrap().to_string();
    let holder = records.get(from).unwrap().owner();
    let next = records.of(Kind::Cable).filter_map(|(_, cable)| {
        let end = |field| cable.get(field).and_then(Value::id);
        let into = cable.get("into").and_then(Value::text);
        let to = end("to").filter(|_| end("from") == Some(from) && into != Some("trigger"))?;
        if Some(to) == holder {
            return Some(vec!["the way out".to_string()]);
        }
        (records.get(to)?.owner() == holder).then(|| ways(records, to))
    });
    let mut all: Vec<String> = next
        .flatten()
        .map(|way| format!("{name} > {way}"))
        .collect();
    if all.is_empty() {
        all.push(name);
    }
    all.sort();
    all
}

#[test]
fn a_new_track_goes_to_the_final_mix() {
    let mut desk = Desk::new();
    let bass = desk.track("Bass");
    let (keys, outcome) = desk.does(|draft| {
        draft.add_track(AddTrack {
            name: "Keys".into(),
            ..AddTrack::default()
        })
    });
    assert_eq!(outcome.silent, [keys]);
    let (drums, _) = desk.does(|draft| {
        draft.add_track(AddTrack {
            name: "Drums".into(),
            after: Some(bass),
            ..AddTrack::default()
        })
    });
    let records = desk.song.records();
    assert!(
        [bass, keys, drums]
            .iter()
            .all(|id| !records.goes_nowhere(*id))
    );
    let colour = |id| records.value(id, "colour").unwrap().whole().unwrap();
    assert_eq!([bass, keys, drums].map(colour), [1, 2, 3]);
    let order = |id| records.value(id, "order").unwrap().number().unwrap();
    assert!(order(bass) < order(drums) && order(drums) < order(keys));

    let refusal = desk.refuses(|draft| {
        draft.add_track(AddTrack {
            after: Some(Id::new(Kind::Track, 999)),
            ..AddTrack::default()
        })
    });
    assert_eq!(refusal.why, Why::NotThere);
}

/// After about fifty between the same two there's no number left, and then they all get new ones.
#[test]
fn there_is_always_room_for_another_track() {
    let mut desk = Desk::new();
    let first = desk.track("First");
    let mut expected = vec![desk.track("Last")];
    for n in 0..120 {
        let add = AddTrack {
            name: format!("Track {n}"),
            after: Some(first),
            ..AddTrack::default()
        };
        expected.push(desk.does(|draft| draft.add_track(add)).0);
    }
    expected.push(first);
    expected.reverse();
    let records = desk.song.records();
    let tracks = records.of(Kind::Track).map(|(id, _)| id);
    let mut tracks: Vec<Id> = tracks.filter(|id| *id != Id::MAIN).collect();
    let order = |id: &Id| records.value(*id, "order").unwrap().number().unwrap();
    tracks.sort_by(|a, b| order(a).total_cmp(&order(b)));
    assert_eq!(tracks, expected);
}

#[test]
fn a_source_goes_through_what_everything_goes_through() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let low = desk.adds(Place::In(track), "hum", "Low");
    assert_eq!(desk.ways(low), ["Low > Mute > Level > Out"]);
    desk.adds(Place::In(track), "wobbler", "Filter");
    assert_eq!(desk.ways(low), ["Low > Filter > Mute > Level > Out"]);
    let high = desk.adds(Place::In(track), "hum", "High");
    assert_eq!(desk.ways(high), ["High > Filter > Mute > Level > Out"]);
    // One layer's own effect isn't for the third.
    desk.adds(Place::After(low), "wobbler", "Dirt");
    assert_eq!(desk.ways(low), ["Low > Dirt > Filter > Mute > Level > Out"]);
    let third = desk.adds(Place::In(track), "hum", "Third");
    assert_eq!(desk.ways(third), ["Third > Filter > Mute > Level > Out"]);
    assert_eq!(desk.ways(high), ["High > Filter > Mute > Level > Out"]);
    // An effect goes last: everything goes through it.
    desk.adds(Place::In(track), "wobbler", "Echo");
    assert_eq!(
        desk.ways(third),
        ["Third > Filter > Echo > Mute > Level > Out"]
    );
    // A source after another meets it once, where all of that one's sound comes together.
    let beside = desk.adds(Place::After(low), "hum", "Beside");
    assert_eq!(
        desk.ways(beside),
        ["Beside > Dirt > Filter > Echo > Mute > Level > Out"]
    );
}

#[test]
fn the_same_in_a_box() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let (added, outcome) = desk.does(|draft| draft.add_node(node(Place::In(track), "horn", "Low")));
    let around = added.around.expect("it plays notes, so it's in a box");
    assert_eq!(outcome.boxes, [(around, added.node)]);
    assert_eq!(desk.ways(around), ["Box > Mute > Level > Out"]);
    assert_eq!(desk.ways(added.node), ["Low > the way out"]);
    desk.adds(Place::In(around), "wobbler", "Filter");
    let high = desk.adds(Place::In(around), "horn", "High");
    assert_eq!(desk.ways(high), ["High > Filter > the way out"]);
    desk.adds(Place::After(added.node), "wobbler", "Dirt");
    let third = desk.adds(Place::In(around), "horn", "Third");
    assert_eq!(desk.ways(third), ["Third > Filter > the way out"]);
    assert_eq!(desk.ways(added.node), ["Low > Dirt > Filter > the way out"]);
    let swell = desk.adds(Place::In(around), "swell", "Swell");
    assert_eq!(
        desk.ways(swell),
        ["Swell"],
        "a control is joined to nothing"
    );
}

#[test]
fn without_a_source_effects_count_as_if_they_had_one() {
    // The only source goes, and the next one goes through the same.
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let first = desk
        .does(|draft| draft.add_node(node(Place::In(track), "horn", "Saw")))
        .0;
    let around = first.around.unwrap();
    desk.adds(Place::After(around), "wobbler", "Squeeze");
    desk.does(|draft| draft.take_out(around));
    let next = desk.adds(Place::In(track), "hum", "Next");
    assert_eq!(desk.ways(next), ["Next > Squeeze > Mute > Level > Out"]);

    // Two that meet: where they meet.
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let [one, two] = ["One", "Two"].map(|name| desk.adds(Place::In(track), "hum", name));
    desk.adds(Place::After(one), "wobbler", "Left");
    desk.adds(Place::After(two), "wobbler", "Right");
    desk.adds(Place::In(track), "wobbler", "Drive");
    desk.does(|draft| draft.take_out(one));
    desk.does(|draft| draft.take_out(two));
    let next = desk.adds(Place::In(track), "hum", "Next");
    assert_eq!(desk.ways(next), ["Next > Drive > Mute > Level > Out"]);

    // The effects first and then the box, all in one edit.
    let mut desk = Desk::new();
    let (around, _) = desk.does(|draft| {
        let track = draft.add_track(AddTrack::default())?;
        draft.add_node(node(Place::In(track), "wobbler", "Filter"))?;
        draft.add_node(node(Place::In(track), "wobbler", "Squeeze"))?;
        let added = draft.add_node(node(Place::In(track), "horn", "Saw"))?;
        Ok(added.around.unwrap())
    });
    assert_eq!(
        desk.ways(around),
        ["Box > Filter > Squeeze > Mute > Level > Out"]
    );
}

#[test]
fn a_track_that_another_goes_into_has_a_source() {
    let mut desk = Desk::new();
    let [keys, hall] = ["Keys", "Hall"].map(|name| desk.track(name));
    desk.adds(Place::In(hall), "wobbler", "Echo");
    let arrives = desk.song.records().own_node(hall, Part::In).unwrap();
    desk.adds(Place::After(arrives), "wobbler", "Dark");
    assert_eq!(
        desk.ways(arrives),
        ["In > Dark > Echo > Mute > Level > Out"]
    );
    let send = AddSend {
        from: keys,
        to: hall,
        level: Some(-12.0),
        tap: None,
        name: "Hall".into(),
    };
    desk.does(|draft| draft.send(send));
    // Everything that's there, which is what comes in, goes through the first of them already.
    let hum = desk.adds(Place::In(hall), "hum", "Hum");
    assert_eq!(desk.ways(hum), ["Hum > Dark > Echo > Mute > Level > Out"]);
}

#[test]
fn taking_one_out_joins_the_ends_and_never_twice() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    let [one, two] = ["One", "Two"].map(|name| desk.adds(Place::In(track), "wobbler", name));
    desk.does(|draft| draft.take_out(one));
    assert_eq!(desk.ways(hum), ["Hum > Two > Mute > Level > Out"]);
    // Two ways that meet again. Without either there's one way less, and never the same twice.
    let sound = |from: Id, to: Id, song: &mut Song| {
        let ends = [
            ("from", from.into()),
            ("to", to.into()),
            ("into", "sound".into()),
        ];
        Step::make(song.new_id(Kind::Cable), ends)
    };
    let around = desk.song.new_id(Kind::Node);
    let fields = [
        ("in", Value::Id(track)),
        ("is", "wobbler".into()),
        ("name", "Side".into()),
        ("on", true.into()),
    ];
    let mut steps = vec![Step::make(around, fields)];
    steps.push(sound(hum, around, &mut desk.song));
    steps.push(sound(around, two, &mut desk.song));
    desk.song.edit(steps, by("anna")).unwrap();
    let both = [
        "Hum > Side > Two > Mute > Level > Out",
        "Hum > Two > Mute > Level > Out",
    ];
    assert_eq!(desk.ways(hum), both);
    let (_, outcome) = desk.does(|draft| draft.take_out(around));
    assert_eq!(desk.ways(hum), ["Hum > Two > Mute > Level > Out"]);
    assert!(outcome.made.is_empty(), "that cable was there already");
    assert!(outcome.gone.contains(&around));
    // A track's own can't be taken out.
    let level = desk.song.records().own_node(track, Part::Level).unwrap();
    let steps = {
        let mut draft = desk.song.draft();
        draft.take_out(level).unwrap();
        draft.done().0
    };
    assert!(desk.song.edit(steps, by("anna")).is_err());
}

/// The final mix with its limiter, as in a new song. Simply removing that would leave the song silent.
#[test]
fn around_the_final_mixs_own_limiter() {
    let mut desk = Desk {
        song: Song::new(common::nodes_with_a_final_mix()),
    };
    let records = desk.song.records();
    let level = records.own_node(Id::MAIN, Part::Level).unwrap();
    let is = |id: &Id| records.name(*id) == Some("Squash");
    let limiter = records.of(Kind::Node).map(|(id, _)| id).find(is).unwrap();
    assert_eq!(desk.ways(level), ["Level > Squash > Out"]);
    desk.adds(Place::After(level), "wobbler", "Before");
    assert_eq!(desk.ways(level), ["Level > Before > Squash > Out"]);
    desk.adds(Place::After(limiter), "wobbler", "Last");
    assert_eq!(desk.ways(level), ["Level > Before > Squash > Last > Out"]);
    desk.does(|draft| draft.take_out(limiter));
    assert_eq!(desk.ways(level), ["Level > Before > Last > Out"]);
}

fn send(from: Id, to: Id, level: Option<f64>) -> AddSend {
    AddSend {
        from,
        to,
        level,
        tap: None,
        name: "Send".into(),
    }
}

#[test]
fn a_track_goes_to_another_once() {
    let mut desk = Desk::new();
    let [keys, hall] = ["Keys", "Hall"].map(|name| desk.track(name));
    let (feed, _) = desk.does(|draft| draft.send(send(keys, hall, Some(-12.0))));
    let feed = feed.expect("it goes through a feed");
    let value = |desk: &Desk, id, field| desk.song.records().value(id, field).unwrap();
    assert_eq!(value(&desk, feed, "set.level"), (-12.0).into());
    let arrives = |desk: &Desk| {
        let cables = desk.song.records().of(Kind::Cable);
        let mut into = cables.filter(|(_, cable)| cable.get("to") == Some(&feed.into()));
        into.next().unwrap().0
    };
    assert_eq!(value(&desk, arrives(&desk), "tap"), "after".into());
    // The same send again: another level, and then only another place to leave from.
    let again = desk
        .does(|draft| draft.send(send(keys, hall, Some(-6.0))))
        .0;
    assert_eq!(again, Some(feed));
    let before = AddSend {
        tap: Some("before"),
        ..send(keys, hall, None)
    };
    desk.does(|draft| draft.send(before));
    assert_eq!(value(&desk, feed, "set.level"), (-6.0).into());
    assert_eq!(value(&desk, arrives(&desk), "tap"), "before".into());

    // It goes to the final mix by a plain cable already, so a send beside that is refused.
    let refusal = desk.refuses(|draft| draft.send(send(keys, Id::MAIN, Some(-6.0))));
    assert_eq!(
        (refusal.why, refusal.id.unwrap().kind()),
        (Why::InTheWay, Kind::Cable)
    );
    // Without the cable, it's made again by the same action.
    let records = desk.song.records();
    let main = records.of(Kind::Cable).find(|(_, cable)| {
        cable.get("from") == Some(&keys.into()) && cable.get("to") == Some(&Id::MAIN.into())
    });
    let main = main.unwrap().0;
    let (_, outcome) = desk.does(|draft| draft.step(Step::Remove(main)));
    assert_eq!(outcome.go_nowhere, [], "it still goes to the hall");
    assert_eq!(
        desk.does(|draft| draft.send(send(keys, Id::MAIN, None))).0,
        None
    );
    // A send goes with the track it goes to, and the outcome says so, though nobody asked for that.
    let mut draft = desk.song.draft();
    draft.step(Step::Remove(hall)).unwrap();
    let outcome = draft.done().1;
    assert!(
        outcome.gone.contains(&hall) && outcome.gone.contains(&feed),
        "{outcome:?}"
    );
    // And with both gone it goes nowhere.
    let (_, outcome) = desk.does(|draft| {
        draft.step(Step::Remove(feed))?;
        let cables = draft.records().of(Kind::Cable);
        let mut cables = cables.filter(|(_, c)| c.get("from") == Some(&keys.into()));
        let cable = cables.next().unwrap().0;
        drop(cables);
        draft.step(Step::Remove(cable))
    });
    assert_eq!(outcome.go_nowhere, [keys]);
    // A track into itself is a loop, which the song refuses in the end.
    let mut draft = desk.song.draft();
    draft.send(send(keys, keys, Some(0.0))).unwrap();
    let steps = draft.done().0;
    assert_eq!(
        desk.song.edit(steps, by("anna")).unwrap_err().why,
        Why::Loop
    );
}

#[test]
fn a_control_that_moved_the_node_moves_nothing_then() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    desk.adds(Place::In(track), "hum", "Hum");
    let filter = desk.adds(Place::In(track), "wobbler", "Filter");
    let sway = desk.adds(Place::In(track), "sway", "Sway");
    let ends = [
        ("from", Value::Id(sway)),
        ("to", filter.into()),
        ("into", "speed".into()),
        ("amount", 12.0.into()),
    ];
    let cable = Step::make(desk.song.new_id(Kind::Cable), ends);
    desk.does(|draft| draft.step(cable));
    let (_, outcome) = desk.does(|draft| draft.take_out(filter));
    assert_eq!(outcome.move_nothing, [sway]);
    // One in the song itself.
    desk.adds(Place::In(Id::SONG), "hand", "Energy");
}

#[test]
fn what_cannot_be_is_refused_with_the_reason() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    let sway = desk.adds(Place::In(track), "sway", "Sway");
    let own = |part| desk.song.records().own_node(track, part).unwrap();
    let [out, level] = [Part::Out, Part::Level].map(own);
    let hall = desk.track("Hall");
    let feed = desk
        .does(|draft| draft.send(send(track, hall, Some(0.0))))
        .0;
    let feed = feed.unwrap();
    for (place, is, on, says) in [
        (Place::After(hum), "sway", hum, "gives no sound"),
        (Place::After(sway), "wobbler", sway, "gives no sound"),
        (Place::After(out), "wobbler", out, "nothing comes after it"),
        (Place::After(track), "wobbler", track, "isn't a node"),
        (Place::After(feed), "wobbler", feed, "to another track"),
        (Place::In(hum), "wobbler", hum, "no node can be in"),
        (Place::In(Id::SONG), "hum", Id::SONG, "no node can be in"),
        (Place::In(track), "swell", track, "has to be in the box"),
        (Place::In(track), "sender", track, "silent until it goes"),
        (Place::In(track), "sofa", track, "called \"sofa\""),
        (
            Place::In(Id::new(Kind::Track, 999)),
            "hum",
            Id::new(Kind::Track, 999),
            "there's no t999",
        ),
    ] {
        let refusal = desk.refuses(|draft| draft.add_node(node(place, is, "New")));
        assert_eq!(refusal.id, Some(on), "{refusal}");
        assert!(refusal.wrong.contains(says), "{refusal}");
    }
    desk.adds(Place::After(level), "wobbler", "Fine");
    // A setting it doesn't have: the node isn't left behind either.
    let mut odd = node(Place::In(track), "horn", "Odd");
    odd.set = vec![("size".into(), 1.0.into())];
    desk.refuses(|draft| draft.add_node(odd));
}

/// On the way a draft can be what no song may be. Whoever asks something of it still gets an answer.
#[test]
fn a_draft_can_be_half_done() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let around = |desk: &mut Desk| {
        let add = node(Place::In(track), "horn", "Saw");
        desk.does(|draft| draft.add_node(add)).0.around.unwrap()
    };
    let [one, two] = [around(&mut desk), around(&mut desk)];
    let signature = desk.song.records().of(Kind::Signature).next().unwrap().0;
    let mut draft = desk.song.draft();
    draft.step(Step::set(one, "in", two)).unwrap();
    draft.step(Step::set(two, "in", one)).unwrap();
    draft.step(Step::set(signature, "bottom", 0i64)).unwrap();
    assert_eq!(draft.records().track_of(one), None);
    assert_eq!(draft.records().free_name(one, "Filter"), "Filter");
    let odd = draft.step(Step::set(one, "size", 1.0)).unwrap_err();
    assert_eq!((odd.id, odd.name), (Some(one), None));
    draft
        .add_node(node(Place::In(one), "wobbler", "New"))
        .unwrap();
    let steps = draft.steps().len();
    assert_eq!(draft.done().0.len(), steps);
}

/// The same for records that are only looked ahead in: `edit` in tools puts its steps on them one after another.
#[test]
fn looking_ahead_works_nothing_out_from_a_half_done_edit() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let clip = desk.song.new_id(Kind::Clip);
    let note = desk.song.new_id(Kind::Note);
    let steps = vec![
        common::make(
            clip,
            &format!("in={track} name=Part loop=4q from=0q at=0q for=4q"),
        ),
        common::make(note, &format!("in={clip} at=1q pitch=44 len=1q vel=96")),
    ];
    desk.song.edit(steps, by("anna")).unwrap();
    let signature = desk.song.records().of(Kind::Signature).next().unwrap().0;
    let odd = vec![Step::set(signature, "bottom", 0i64)];
    let ahead = desk.song.records().clone().with(odd).unwrap();
    let refusal = ahead.with(vec![Step::set(note, "bogus", 1.0)]).unwrap_err();
    assert_eq!((refusal.id, refusal.name), (Some(note), None));
}

/// The real Notes box takes notes itself, as what goes in it does.
#[test]
fn a_box_gets_no_box_round_it() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let added = desk
        .does(|draft| draft.add_node(node(Place::In(track), "case", "Kit")))
        .0;
    assert_eq!(added.around, None);
    assert_eq!(desk.ways(added.node), ["Kit > Mute > Level > Out"]);
}

#[test]
fn an_empty_box_makes_no_sound() {
    let mut desk = Desk::new();
    let (track, outcome) = desk.does(|draft| {
        let track = draft.add_track(AddTrack::default())?;
        draft.add_node(node(Place::In(track), "crate", "Kit"))?;
        Ok(track)
    });
    assert_eq!(outcome.silent, [track]);
}

#[test]
fn names_are_free_among_all_that_share_them() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let added = desk
        .does(|draft| draft.add_node(node(Place::In(track), "horn", "Saw")))
        .0;
    let around = added.around.unwrap();
    let [clip, row, macro_] =
        [Kind::Clip, Kind::Row, Kind::Node].map(|kind| desk.song.new_id(kind));
    let steps = vec![
        common::make(
            clip,
            &format!("in={track} name=Riff loop=4q from=0q at=0q for=4q"),
        ),
        common::make(row, "name=Drop order=1.0"),
        common::make(macro_, "in=song is=hand name=Energy on=yes"),
    ];
    desk.song.edit(steps, by("anna")).unwrap();
    let records = desk.song.records();
    assert_eq!(records.free_name(track, "Filter"), "Filter");
    // A track's clips, and what's in a box there, whichever way it's asked.
    for on in [track, around, clip] {
        assert_eq!(records.free_name(on, " saw"), " saw 2");
        assert_eq!(records.free_name(on, "Box"), "Box 2");
        assert_eq!(records.free_name(on, "riff"), "riff 2");
        assert_eq!(records.free_name(on, "Drop"), "Drop", "that's the song's");
    }
    for taken in ["Bass", "Drop", "energy"] {
        assert_eq!(records.free_name(Id::SONG, taken), format!("{taken} 2"));
    }
    assert_eq!(records.free_name(Id::SONG, "Riff"), "Riff");
}

/// Whatever is added after whatever: what was there still goes through the same, but for the effect that was put in.
#[test]
fn nothing_that_was_there_is_heard_differently() {
    for seed in 1..=40 {
        let mut dice = Dice::new(seed);
        let mut desk = Desk::new();
        let track = desk.track("Bass");
        for n in 0..14 {
            let records = desk.song.records();
            let all = records
                .of(Kind::Node)
                .filter(|(_, node)| node.get("in") == Some(&track.into()));
            let sound = |id: &Id| {
                ["hum", "wobbler", "loud", "crate"]
                    .contains(&records.get(*id).unwrap().get("is").unwrap().text().unwrap())
            };
            let there: Vec<Id> = all.map(|(id, _)| id).filter(sound).collect();
            let before: BTreeMap<Id, Vec<String>> =
                there.iter().map(|id| (*id, desk.ways(*id))).collect();
            if n > 6 && dice.one_in(3) {
                let own = |id: &Id| records.get(*id).unwrap().get("own").is_some();
                let out = dice.pick(there.iter().copied().filter(|id| !own(id)));
                let Some(out) = out else { continue };
                let gone = format!("{} > ", records.name(out).unwrap());
                desk.does(|draft| draft.take_out(out));
                for (id, ways) in before.iter().filter(|(id, _)| **id != out) {
                    let mut expected: Vec<_> =
                        ways.iter().map(|way| way.replace(&gone, "")).collect();
                    expected.sort();
                    expected.dedup();
                    assert_eq!(desk.ways(*id), expected, "seed {seed}");
                }
                continue;
            }
            let place = match dice.pick(there.iter().copied()).filter(|_| dice.one_in(2)) {
                Some(after) => Place::After(after),
                None => Place::In(track),
            };
            let is = dice.pick(["hum", "wobbler", "horn"]).unwrap();
            let name = format!("N{n}.");
            let (added, _) = desk.does(|draft| {
                draft.add_node(AddNode {
                    box_name: name.clone(),
                    ..node(place, is, &name)
                })
            });
            let new = added.around.unwrap_or(added.node);
            assert!(
                desk.ways(new).iter().all(|way| way.ends_with("Out")),
                "seed {seed}: {:?}",
                desk.ways(new)
            );
            for (id, ways) in &before {
                let now: Vec<_> = desk
                    .ways(*id)
                    .iter()
                    .map(|way| way.replace(&format!("{name} > "), ""))
                    .collect();
                assert_eq!(now, *ways, "seed {seed}, {is} {place:?}");
                if (is, place) == ("wobbler", Place::In(track)) && ways[0].contains("Mute") {
                    assert!(
                        desk.ways(*id).iter().all(|way| way.contains(&name)),
                        "all goes through it"
                    );
                }
            }
        }
    }
}

/// A track and a send to it, in one edit and one undo.
#[test]
fn a_new_track_and_a_send_to_it_are_one_edit() {
    let mut desk = Desk::new();
    let keys = desk.track("Keys");
    let (hall, outcome) = desk.does(|draft| {
        let add = AddTrack {
            name: "Hall".into(),
            ..AddTrack::default()
        };
        let hall = draft.add_track(add)?;
        draft.send(send(keys, hall, Some(-12.0)))?;
        Ok(hall)
    });
    // `does` has seen that one undo takes both. And something goes into the new track, so it isn't silent.
    assert!(outcome.made.contains(&hall) && outcome.silent.is_empty());
}

/// A node that takes sound from one place on its track and gives it to another, by plain steps.
fn between(desk: &mut Desk, name: &str, from: Option<Id>, to: Id) -> Id {
    let holder = desk.song.records().get(to).unwrap().owner().unwrap();
    let node = desk.song.new_id(Kind::Node);
    let mut steps = vec![common::make(
        node,
        &format!("in={holder} is=wobbler name={name} on=yes"),
    )];
    for (from, to) in from
        .map(|from| (from, node))
        .into_iter()
        .chain([(node, to)])
    {
        let cable = desk.song.new_id(Kind::Cable);
        steps.push(common::make(
            cable,
            &format!("from={from} to={to} into=sound"),
        ));
    }
    desk.song.edit(steps, by("anna")).unwrap();
    node
}

#[test]
fn a_source_after_one_whose_sound_goes_two_ways_is_added_once() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    let [_, two] = ["One", "Two"].map(|name| desk.adds(Place::In(track), "wobbler", name));
    between(&mut desk, "Side", Some(hum), two);
    let beside = desk.adds(Place::After(hum), "hum", "Beside");
    assert_eq!(desk.ways(beside), ["Beside > Two > Mute > Level > Out"]);
    // After the level only the way out is left.
    let level = desk.song.records().own_node(track, Part::Level).unwrap();
    let late = desk.adds(Place::After(level), "hum", "Late");
    assert_eq!(desk.ways(late), ["Late > Out"]);
}

#[test]
fn what_comes_in_counts_and_an_effect_without_a_source_doesnt_then() {
    let mut desk = Desk::new();
    let [keys, hall] = ["Keys", "Hall"].map(|name| desk.track(name));
    desk.adds(Place::In(hall), "wobbler", "Echo");
    let own = |part| desk.song.records().own_node(hall, part).unwrap();
    let mute = own(Part::Mute);
    // Nothing goes into this one. Without anything coming in it would count as well, and they only meet at the mute.
    between(&mut desk, "Spare", None, mute);
    desk.does(|draft| draft.send(send(keys, hall, Some(0.0))));
    let hum = desk.adds(Place::In(hall), "hum", "Hum");
    assert_eq!(desk.ways(hum), ["Hum > Echo > Mute > Level > Out"]);
}

#[test]
fn the_outcome_is_before_against_after() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    // What's made and taken away again on the way was never there, nor was its box.
    let horn = || node(Place::In(track), "horn", "Saw");
    let (_, outcome) = desk.does(|draft| {
        let added = draft.add_node(horn())?;
        draft.take_out(added.around.unwrap())?;
        let added = draft.add_node(horn())?;
        draft.take_out(added.node)
    });
    assert!(
        outcome.boxes.is_empty() && outcome.gone.is_empty(),
        "{outcome:?}"
    );
    assert_eq!(
        outcome
            .made
            .iter()
            .filter(|id| id.kind() == Kind::Node)
            .count(),
        1
    );

    // A new one that nothing takes the sound of.
    let spare = desk.song.new_id(Kind::Node);
    let step = common::make(spare, &format!("in={track} is=hum name=Spare on=yes"));
    assert_eq!(desk.does(|draft| draft.step(step)).1.unheard, [spare]);

    // A trigger that goes with where it came from.
    let kick = desk.adds(Place::In(track), "hum", "Kick");
    let duck = desk.adds(Place::In(track), "wobbler", "Duck");
    let cable = desk.song.new_id(Kind::Cable);
    let step = common::make(cable, &format!("from={kick} to={duck} into=trigger"));
    assert!(
        desk.does(|draft| draft.step(step))
            .1
            .lost_trigger
            .is_empty()
    );
    let (_, outcome) = desk.does(|draft| draft.take_out(kick));
    assert_eq!(outcome.lost_trigger, [duck]);
}

#[test]
fn a_draft_that_is_given_up_leaves_nothing() {
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let before = desk.song.records().clone();
    let mut draft = desk.song.draft();
    draft
        .add_node(node(Place::In(track), "horn", "Saw"))
        .unwrap();
    draft.step(Step::set(track, "name", "Other")).unwrap();
    assert!(before != *draft.records());
    drop(draft);
    assert!(before == *desk.song.records() && desk.song.records().lookups_are_right());
}

/// A sample of 1,000 frames, made and cut in one edit, and a node that plays a slice of it in a setting and one in a list.
#[test]
fn a_sample_made_in_the_same_edit_can_be_cut_and_a_cut_takes_what_plays_the_slice() {
    let mut desk = Desk::new();
    let track = desk.track("Kit");
    let tape = desk.adds(Place::In(track), "tape", "Tape");
    let slices = |draft: &SongDraft, sample| {
        let records = draft.records();
        let at = |id| records.value(id, "set.at")?.whole();
        let all = records.naming_of(sample, Kind::Entry);
        let mut all: Vec<(i64, Id)> = all.filter_map(|id| Some((at(id)?, id))).collect();
        all.sort();
        all
    };
    let ((sample, cut, lines), _) = desk.does(|draft| {
        let sample = draft.new_id(Kind::Sample);
        let fields = [
            ("name", Value::from("Break")),
            ("file", "ab12.wav".into()),
            ("rate", 1000i64.into()),
            ("frames", 1000i64.into()),
            ("channels", 1i64.into()),
        ];
        draft.step(Step::make(sample, fields))?;
        draft.cut(sample, &[0, 400, 900])?;
        let cut = slices(draft, sample);
        draft.step(Step::set(tape, "set.reel", cut[1].1))?;
        let mut lines = vec![];
        for (order, (_, slice)) in [(1.0, cut[1]), (2.0, cut[2])] {
            let line = draft.new_id(Kind::Entry);
            let fields = [
                ("in", Value::from(tape)),
                ("list", "reels".into()),
                ("order", order.into()),
                ("set.reel", slice.into()),
            ];
            draft.step(Step::make(line, fields))?;
            lines.push(line);
        }
        Ok((sample, cut, lines))
    });
    let (now, outcome) = desk.does(|draft| {
        draft.cut(sample, &[900, 0, 250])?;
        Ok(slices(draft, sample))
    });
    assert_eq!((now[0], now[2]), (cut[0], cut[2]));
    assert_eq!((now[1].0, now.len()), (250, 3));
    let mut gone = outcome.gone;
    gone.sort();
    let mut expected = vec![cut[1].1, lines[0]];
    expected.sort();
    assert_eq!(gone, expected);
    let records = desk.song.records();
    assert!(records.get(lines[1]).is_some());
    assert_eq!(records.value(tape, "set.reel"), None);
}

#[test]
fn a_cut_of_a_sample_that_is_not_there_is_refused_with_its_edit() {
    let mut desk = Desk::new();
    let before = desk.song.records().clone();
    let mut draft = desk.song.draft();
    // A draft looks at each step by itself. What a slice is in is looked at once the edit is whole.
    draft.cut("a999".parse().unwrap(), &[0]).unwrap();
    let (steps, _) = draft.done();
    assert!(desk.song.edit(steps, by("anna")).is_err());
    assert!(before == *desk.song.records());
}

#[test]
fn an_outcome_misses_nothing_the_edit_did_further_on() {
    outcomes(40);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn an_outcome_misses_nothing_the_edit_did_further_on_in_full() {
    outcomes(1_000);
}

fn outcomes(songs: u64) {
    let mut found = [0; 3];
    for seed in 0..songs {
        let mut dice = Dice::new(seed);
        let mut song = Song::new(nodes());
        for n in 0..60 {
            let mut ahead = song.clone();
            let mut steps = vec![];
            for _ in 0..dice.whole(1, 3) {
                let more = allowed(&mut ahead, &mut dice);
                ahead.edit(more.clone(), by("anna")).unwrap();
                steps.extend(more);
            }
            let before = song.records().clone();
            let mut draft = song.draft();
            for step in &steps {
                draft.step(step.clone()).unwrap();
            }
            let (steps, outcome) = draft.done();
            // Each was allowed by itself. One change can't always do all of it, and then the next goes on from the first.
            if song.edit(steps, by("anna")).is_err() {
                song = ahead;
                continue;
            }
            let which = format!("seed {seed}, edit {n}");
            let all = lost(&before, song.records());
            for (found, some) in found.iter_mut().zip(&all) {
                *found += usize::from(!some.is_empty());
            }
            let says = [
                &outcome.go_nowhere,
                &outcome.lost_trigger,
                &outcome.move_nothing,
            ];
            assert_eq!(says.map(Vec::clone), all, "{which}");
            is_the_whole_outcome(&outcome, &before, song.records());
        }
    }
    // Or it would have compared next to nothing. A lost trigger comes about once in a hundred songs, and has a plain example
    // above.
    let [nowhere, trigger, nothing] = found;
    let is_long = songs >= 1_000;
    assert!(
        nowhere > 0 && nothing > 0 && (trigger > 0 || !is_long),
        "{found:?}"
    );
}

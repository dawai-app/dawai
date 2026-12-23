//! Actions, seen by what the sound goes through afterwards. "How nodes are joined" in plan/tools.md has the rules.
use common::{by, with_tracks};
use song::random::Dice;
use song::*;
use std::collections::BTreeMap;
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
        let change = self.song.edit(steps, by("anna")).unwrap_or_else(|no| panic!("{no}"));
        assert!(expected == *self.song.records(), "the steps do what the draft showed");
        // It's one undo.
        let mut other = self.song.clone();
        other.undo(change.expect("it did something"), by("anna")).unwrap();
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
        self.does(|draft| draft.add_node(node(place, is, name))).0.node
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
    let mut all: Vec<String> = next.flatten().map(|way| format!("{name} > {way}")).collect();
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
    assert!([bass, keys, drums].iter().all(|id| !records.goes_nowhere(*id)));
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
    assert_eq!(desk.ways(third), ["Third > Filter > Echo > Mute > Level > Out"]);
    // A source after another meets it once, where all of that one's sound comes together.
    let beside = desk.adds(Place::After(low), "hum", "Beside");
    assert_eq!(desk.ways(beside), ["Beside > Dirt > Filter > Echo > Mute > Level > Out"]);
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
    assert_eq!(desk.ways(swell), ["Swell"], "a control is joined to nothing");
}

#[test]
fn without_a_source_effects_count_as_if_they_had_one() {
    // The only source goes, and the next one goes through the same.
    let mut desk = Desk::new();
    let track = desk.track("Bass");
    let first = desk.does(|draft| draft.add_node(node(Place::In(track), "horn", "Saw"))).0;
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
    assert_eq!(desk.ways(around), ["Box > Filter > Squeeze > Mute > Level > Out"]);
}

#[test]
fn a_track_that_another_goes_into_has_a_source() {
    let mut desk = Desk::new();
    let [keys, hall] = ["Keys", "Hall"].map(|name| desk.track(name));
    desk.adds(Place::In(hall), "wobbler", "Echo");
    let arrives = desk.song.records().own_node(hall, Part::In).unwrap();
    desk.adds(Place::After(arrives), "wobbler", "Dark");
    assert_eq!(desk.ways(arrives), ["In > Dark > Echo > Mute > Level > Out"]);
    let send = Send {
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

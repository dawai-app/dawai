//! Actions, seen by what the sound goes through afterwards. "How nodes are joined" in plan/tools.md has the rules.
use common::desk::{Desk, is_the_whole_outcome, lost, node};
use common::{by, with_tracks};
use song::random::{Dice, allowed};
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

#[test]
fn a_new_track_goes_to_the_final_mix() {
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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

/// Where sound goes round through a Delay, everything on the way leads to everything else on it.
#[test]
fn a_source_goes_in_where_sound_first_gets_to_a_way_round() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let low = desk.adds(Place::In(track), "hum", "Low");
    // The Delay is the newer one, so its id comes after.
    let tone = desk.adds(Place::In(track), "wobbler", "Tone");
    let echo = desk.adds(Place::In(track), "pause", "Echo");
    desk.does(|draft| draft.move_node(tone, Place::In(track)));
    assert_eq!(desk.ways(low), ["Low > Echo > Tone > Mute > Level > Out"]);
    let back = desk.song.new_id(Kind::Cable);
    let ends = [
        ("from", Value::Id(tone)),
        ("to", echo.into()),
        ("into", "sound".into()),
    ];
    desk.song
        .edit(vec![Step::make(back, ends)], by("anna"))
        .unwrap();
    let goes_to = |desk: &Desk, from: Id| -> Vec<Id> {
        let cables = desk.song.records().of(Kind::Cable);
        let leave = cables.filter(|(_, cable)| cable.get("from") == Some(&from.into()));
        leave
            .filter_map(|(_, cable)| cable.get("to")?.id())
            .collect()
    };
    let high = desk.adds(Place::In(track), "hum", "High");
    assert_eq!(goes_to(&desk, high), [echo]);
    // Also when there's no source any more.
    desk.does(|draft| draft.take_out(low));
    desk.does(|draft| draft.take_out(high));
    let next = desk.adds(Place::In(track), "hum", "Next");
    assert_eq!(goes_to(&desk, next), [echo]);
}

#[test]
fn a_track_that_another_goes_into_has_a_source() {
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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

#[test]
fn a_limiter_goes_last_on_the_final_mix_and_other_effects_before_its_level() {
    let mut desk = Desk {
        song: Song::new(common::nodes_with_a_final_mix()),
    };
    let own = |part| desk.song.records().own_node(Id::MAIN, part).unwrap();
    let [arrives, level, out] = [Part::In, Part::Level, Part::Out].map(own);
    let last = |desk: &Desk| desk.song.records().final_mix_louder().map(|(id, _)| id);
    // Taken out and added again, it's where a new song has it.
    let new = desk.ways(arrives);
    let first = last(&desk).unwrap();
    desk.does(|draft| draft.take_out(first));
    assert_eq!(last(&desk), None);
    let again = desk.adds(Place::In(Id::MAIN), "squash", "Squash");
    assert_eq!(desk.ways(arrives), new);
    assert_eq!(last(&desk), Some(again));
    desk.adds(Place::In(Id::MAIN), "wobbler", "Tone");
    let ways = ["In > Tone > Mute > Level > Squash > Out"];
    assert_eq!(desk.ways(arrives), ways);
    // A place that's given counts, and moving it to the end is the same as adding it.
    desk.does(|draft| draft.move_node(again, Place::After(arrives)));
    let moved = ["In > Squash > Tone > Mute > Level > Out"];
    assert_eq!(desk.ways(arrives), moved);
    desk.does(|draft| draft.move_node(again, Place::In(Id::MAIN)));
    assert_eq!(desk.ways(arrives), ways);
    // After one that was put after the level.
    desk.does(|draft| draft.take_out(again));
    desk.adds(Place::After(level), "wobbler", "Late");
    desk.adds(Place::In(Id::MAIN), "squash", "Squash");
    assert_eq!(desk.ways(level), ["Level > Late > Squash > Out"]);
    // And a second one after the first, also when something else goes to the way out beside that.
    let beside = desk.song.new_id(Kind::Cable);
    let ends = [
        ("from", Value::Id(level)),
        ("to", out.into()),
        ("into", "sound".into()),
    ];
    let steps = vec![Step::make(beside, ends)];
    desk.song.edit(steps, by("anna")).unwrap();
    assert_eq!(last(&desk), None);
    let second = desk.adds(Place::In(Id::MAIN), "squash", "Second");
    assert_eq!(
        desk.ways(level),
        [
            "Level > Late > Squash > Second > Out",
            "Level > Second > Out"
        ]
    );
    assert_eq!(last(&desk), Some(second));
    // On any other track it's an effect like the rest.
    let bass = desk.track("Bass");
    let lid = desk.adds(Place::In(bass), "squash", "Lid");
    assert_eq!(desk.ways(lid), ["Lid > Mute > Level > Out"]);
}

fn swaps(node: Id, is: &str) -> Swap {
    Swap {
        node,
        is: is.into(),
        name: None,
        box_name: "Box".into(),
        set: vec![],
    }
}

/// Anything else there would have nothing after it to hold it back.
#[test]
fn only_a_limiter_takes_a_place_after_the_final_mixs_level() {
    let mut desk = Desk {
        song: Song::new(common::nodes_with_a_final_mix()),
    };
    let own = |part| desk.song.records().own_node(Id::MAIN, part).unwrap();
    let [arrives, level] = [Part::In, Part::Level].map(own);
    let (limiter, _) = desk.song.records().final_mix_louder().unwrap();
    let is_refused = |desk: &mut Desk, node: Id| {
        let no = desk.refuses(|draft| draft.swap(swaps(node, "wobbler")));
        assert_eq!((no.why, no.id), (Why::NotAllowed, Some(node)), "{no}");
        let wrong = "only a squash can take the place of what comes after the final mix's level";
        assert_eq!(no.wrong, wrong);
        let fix = "Add the new one to the final mix instead: it goes before this one";
        assert_eq!(no.fix, fix);
    };
    is_refused(&mut desk, limiter);
    // What it says to do puts the new one before the level, and the limiter stays last.
    desk.adds(Place::In(Id::MAIN), "wobbler", "Tone");
    let ways = ["In > Tone > Mute > Level > Squash > Out"];
    assert_eq!(desk.ways(arrives), ways);
    desk.does(|draft| draft.take_out(limiter));
    assert_eq!(desk.ways(arrives), ["In > Tone > Mute > Level > Out"]);
    // Also with something between them, and where the sound goes two ways.
    let late = desk.adds(Place::After(level), "hush", "Late");
    let last = desk.adds(Place::In(Id::MAIN), "squash", "Last");
    let out = desk.song.records().own_node(Id::MAIN, Part::Out).unwrap();
    let beside = desk.song.new_id(Kind::Cable);
    let ends = [
        ("from", Value::Id(late)),
        ("to", out.into()),
        ("into", "sound".into()),
    ];
    let steps = vec![Step::make(beside, ends)];
    desk.song.edit(steps, by("anna")).unwrap();
    is_refused(&mut desk, late);
    is_refused(&mut desk, last);
    // Before the level, and on any other track, it's an effect like the rest.
    desk.does(|draft| draft.move_node(last, Place::After(arrives)));
    desk.does(|draft| draft.swap(swaps(last, "wobbler")));
    let bass = desk.track("Bass");
    let lid = desk.adds(Place::In(bass), "squash", "Lid");
    desk.does(|draft| draft.swap(swaps(lid, "wobbler")));
}

#[test]
fn nothing_that_makes_sound_and_no_box_is_put_on_the_final_mix() {
    let mut desk = Desk {
        song: Song::new(common::nodes_with_a_final_mix()),
    };
    let keys = desk.track("Keys");
    let tape = desk.adds(Place::In(keys), "tape", "Tape");
    let tone = desk.adds(Place::In(Id::MAIN), "wobbler", "Tone");
    let is_refused = |no: Refusal| {
        assert_eq!((no.why, no.id), (Why::NotAllowed, Some(Id::MAIN)), "{no}");
        assert!(no.name.is_some(), "{no}");
        assert_eq!(no.wrong, "the final mix plays what the tracks send to it");
        assert_eq!(no.fix, "Add a new track instead");
    };
    for is in ["tape", "case"] {
        for place in [Place::In(Id::MAIN), Place::After(tone)] {
            is_refused(desk.refuses(|draft| draft.add_node(node(place, is, "New"))));
        }
        let swap = Swap {
            node: tone,
            is: is.into(),
            name: None,
            box_name: "Box".into(),
            set: vec![],
        };
        is_refused(desk.refuses(|draft| draft.swap(swap)));
        let swap = SwapInstrument {
            track: Id::MAIN,
            is: is.into(),
            name: "New".into(),
            box_name: "Box".into(),
            set: vec![],
        };
        is_refused(desk.refuses(|draft| draft.swap_instrument(swap)));
    }
    let copy = CopyNode {
        node: tape,
        place: Place::In(Id::MAIN),
        name: "Copy".into(),
        box_name: "Box".into(),
    };
    is_refused(desk.refuses(|draft| draft.copy_node(copy)));
    // What makes no sound can be there, to move what does something to it.
    desk.adds(Place::In(Id::MAIN), "sway", "Sway");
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
        (Place::After(track), "wobbler", track, "isn't a device"),
        (Place::After(feed), "wobbler", feed, "to another track"),
        (Place::In(hum), "wobbler", hum, "no device can be in"),
        (Place::In(Id::SONG), "hum", Id::SONG, "no device can be in"),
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let added = desk
        .does(|draft| draft.add_node(node(Place::In(track), "case", "Kit")))
        .0;
    assert_eq!(added.around, None);
    assert_eq!(desk.ways(added.node), ["Kit > Mute > Level > Out"]);
}

#[test]
fn an_empty_box_makes_no_sound() {
    let mut desk = Desk::new(nodes());
    let (track, outcome) = desk.does(|draft| {
        let track = draft.add_track(AddTrack::default())?;
        draft.add_node(node(Place::In(track), "crate", "Kit"))?;
        Ok(track)
    });
    assert_eq!(outcome.silent, [track]);
}

#[test]
fn names_are_free_among_all_that_share_them() {
    let mut desk = Desk::new(nodes());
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

/// A name that ends in a number is counted on from there.
#[test]
fn the_next_name_after_one_with_a_number() {
    let mut desk = Desk::new(nodes());
    for name in ["Bass", "Bass 2", "Bass 3", "TR-808", "Year 1999", "7"] {
        desk.track(name);
    }
    for (name, next) in [
        ("Bass", "Bass 4"),
        ("bass 2", "bass 4"),
        ("Bass 7", "Bass 7"),
        ("TR-808", "TR-808 2"),
        ("Year 1999", "Year 1999 2"),
        ("7", "7 2"),
    ] {
        assert_eq!(desk.song.records().free_name(Id::SONG, name), next);
    }
}

/// Whatever is added after whatever: what was there still goes through the same, but for the effect that was put in.
#[test]
fn nothing_that_was_there_is_heard_differently() {
    for seed in 1..=40 {
        let mut dice = Dice::new(seed);
        let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    let mut desk = Desk::new(nodes());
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
    outcomes(200);
}

/// checks/deep/song-random-sessions asks for more. `OUTCOME_SEED=12 OUTCOME_SONGS=1` tries one that failed again.
fn outcomes(usual: u64) {
    let from_outside = |name, usual| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse::<u64>().expect("a number"))
    };
    let first = from_outside("OUTCOME_SEED", 0);
    let songs = from_outside("OUTCOME_SONGS", usual);
    let mut found = [0; 3];
    for seed in first..first + songs {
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
    // Or it would have compared next to nothing. Something that moves nothing any more is too rare for the short run, and a lost
    // trigger for both: not once in a thousand songs. Each has plain examples, above and in swaps.rs.
    let [nowhere, _, nothing] = found;
    assert!(
        songs == 1 || nowhere > 0 && (nothing > 0 || songs < 1_000),
        "{found:?}"
    );
}

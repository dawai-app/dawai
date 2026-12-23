//! What a new song's final mix starts with, besides the nodes every track has.
use song::*;
use std::collections::BTreeSet;
use std::sync::Arc;

mod common;
use common::by;

fn song() -> Song {
    Song::new(common::nodes_with_a_final_mix())
}

fn main_has(song: &Song, part: Part) -> Id {
    song.records().own_node(Id::MAIN, part).unwrap()
}

/// The only node on the final mix that isn't its own.
fn added(records: &Records, track: Id) -> Option<Id> {
    let nodes = records.naming_of(track, Kind::Node);
    let mut added = nodes.filter(|id| records.get(*id).unwrap().get("own").is_none());
    let first = added.next();
    assert_eq!(added.next(), None);
    first
}

/// Where the sound goes from a track's way in, as what each node is. It never splits.
fn path(records: &Records, track: Id) -> Vec<String> {
    let mut at = records.own_node(track, Part::In);
    let mut path = vec![];
    while let Some(id) = at {
        let is = records.get(id).unwrap().get("is").and_then(Value::text);
        path.push(is.unwrap().to_string());
        let cables = records.naming_of(id, Kind::Cable);
        let cables = cables.map(|cable| records.get(cable).unwrap());
        let mut next = cables.filter(|c| c.get("from") == Some(&id.into()));
        at = next.next().and_then(|cable| cable.get("to")?.id());
        assert_eq!(next.next(), None, "{id} goes to two places");
    }
    path
}

const WITH: [&str; 5] = ["arrive", "hush", "loud", "squash", "leave"];
const WITHOUT: [&str; 4] = ["arrive", "hush", "loud", "leave"];

#[test]
fn a_new_songs_final_mix_has_it_between_its_level_and_its_way_out() {
    let song = song();
    let records = song.records();
    records.check().unwrap();
    assert!(records.lookups_are_right());
    assert_eq!(path(records, Id::MAIN), WITH);
    let id = added(records, Id::MAIN).unwrap();
    let fields = records.get(id).unwrap().fields();
    let fields: Vec<_> = fields.map(|(field, _)| field.to_string()).collect();
    // It isn't one of the track's own, and nothing is set, so its settings are where they start.
    assert_eq!(
        BTreeSet::from_iter(fields),
        ["in", "is", "name", "on"].map(String::from).into()
    );
    assert_eq!(records.name(id), Some("Squash"));
    assert_eq!(records.value(id, "on"), Some(true.into()));
    assert_eq!(records.value(id, "set.push"), Some(0.0.into()));
    assert_eq!(records.value(id, "set.ceiling"), Some((-1.0).into()));
    // Nobody did it, so there's nothing to undo.
    assert_eq!(song.since(0).count(), 0);
}

/// The other first records are the same with it and without it, but for where one cable goes.
#[test]
fn it_changes_no_other_number() {
    let (with, without) = (song(), Song::new(common::all_nodes()));
    let (with, without) = (with.records(), without.records());
    assert_eq!(with.len(), without.len() + 2);
    let differ = without.iter().filter(|(id, r)| with.get(*id) != Some(*r));
    let differ: Vec<Id> = differ.map(|(id, _)| id).collect();
    assert_eq!(differ.len(), 1);
    assert_eq!(differ[0].kind(), Kind::Cable);
}

#[test]
fn taking_it_out_can_be_undone() {
    let mut song = song();
    let before = song.records().clone();
    let id = added(&before, Id::MAIN).unwrap();
    // On its own, and with the ends joined up again.
    let join = Step::make(
        song.new_id(Kind::Cable),
        [
            ("from", main_has(&song, Part::Level).into()),
            ("to", main_has(&song, Part::Out).into()),
            ("into", "sound".into()),
        ],
    );
    let remove = Step::Remove(id);
    for (steps, left) in [
        (vec![remove.clone()], &WITHOUT[..3]),
        (vec![remove, join], &WITHOUT[..]),
    ] {
        let change = song.edit(steps, by("anna")).unwrap().unwrap();
        song.records().check().unwrap();
        assert_eq!(added(song.records(), Id::MAIN), None);
        assert_eq!(path(song.records(), Id::MAIN), left);
        song.undo(change, by("anna")).unwrap();
        assert!(before == *song.records());
    }
}

#[test]
fn an_added_track_doesnt_get_one() {
    let mut song = song();
    let (track, steps) = song.new_track("Bass", 4, 1.0);
    song.edit(steps, by("anna")).unwrap();
    assert_eq!(added(song.records(), track), None);
    let own = Part::ALL.map(|part| song.records().own_node(track, part));
    assert!(own.iter().all(Option::is_some));
    assert_eq!(path(song.records(), Id::MAIN), WITH);
}

/// A song without it is as valid as any: only making a new song puts it there.
#[test]
fn no_rule_asks_for_it() {
    let mut song = song();
    let id = added(song.records(), Id::MAIN).unwrap();
    song.edit(vec![Step::Remove(id)], by("anna")).unwrap();
    song.records().check().unwrap();
    // Nor does a later edit bring it back.
    let step = Step::set(Id::MAIN, "name", "Mix");
    song.edit(vec![step], by("anna")).unwrap();
    assert_eq!(added(song.records(), Id::MAIN), None);
}

#[test]
#[should_panic(expected = "there's no node called nonsense")]
fn it_has_to_be_a_node_there_is() {
    let nodes = Arc::into_inner(common::all_nodes()).unwrap();
    nodes.with_final_mix("nonsense", "Nonsense", "push");
}

#[test]
#[should_panic(expected = "sway can't go on the final mix")]
fn sound_has_to_go_through_it() {
    let nodes = Arc::into_inner(common::all_nodes()).unwrap();
    nodes.with_final_mix("sway", "Sway", "push");
}

#[test]
#[should_panic(expected = "squash has no number called nonsense")]
fn what_makes_it_louder_has_to_be_a_number_of_it() {
    let nodes = Arc::into_inner(common::nodes_with_a_final_mix()).unwrap();
    nodes.with_final_mix("squash", "Squash", "nonsense");
}

#[test]
#[should_panic(expected = "say what every track has first")]
fn tracks_need_nodes_of_their_own_for_it() {
    let nodes = Arc::into_inner(common::nodes()).unwrap();
    nodes.with_final_mix("wobbler", "Wobble", "push");
}

/// The cable that goes on from it. If `made` it's a new one, made by zoe in place of the first.
fn its_cable(song: &mut Song, id: Id, made: bool) -> Id {
    let records = song.records();
    let from_it = |c: &Id| records.get(*c).unwrap().get("from") == Some(&id.into());
    let first = records.naming_of(id, Kind::Cable).find(from_it).unwrap();
    if !made {
        return first;
    }
    let out = main_has(song, Part::Out);
    let cable = song.new_id(Kind::Cable);
    let ends = [("from", id.into()), ("to", out.into())];
    let fields = ends.into_iter().chain([("into", "sound".into())]);
    let steps = vec![Step::Remove(first), Step::make(cable, fields)];
    song.edit(steps, by("zoe")).unwrap();
    cable
}

/// Anna takes its cable away, takes it out, and brings it back. Ben brings the cable back. Undoing what
/// brought it back would now leave the cable with nothing to name. Ben's change is the one to name for
/// that: not zoe's, who made the cable before any of this, and not dora's, who only undid what carl
/// did to it since. If nobody made the cable, because a new song has it, it's still ben's.
#[test]
fn who_brought_its_cable_back_is_told() {
    let ways = ["turned", "removed"];
    for (made, annas) in [true, false].into_iter().flat_map(|m| ways.map(|w| (m, w))) {
        for carls in [None, Some("turned"), Some("removed")] {
            let mut song = song();
            let id = added(song.records(), Id::MAIN).unwrap();
            let cable = its_cable(&mut song, id, made);
            let level = main_has(&song, Part::Level);
            let does = |song: &mut Song, way, who| {
                let step = match way {
                    "turned" => Step::set(cable, "from", level),
                    _ => Step::Remove(cable),
                };
                song.edit(vec![step], by(who)).unwrap().unwrap()
            };
            let away = does(&mut song, annas, "anna");
            let out = song.edit(vec![Step::Remove(id)], by("anna"));
            let back = song.undo(out.unwrap().unwrap(), by("anna")).unwrap();
            let bens = song.undo(away, by("ben")).unwrap();
            if let Some(way) = carls {
                let carls = does(&mut song, way, "carl");
                song.undo(carls, by("dora")).unwrap();
            }
            let case = format!("made: {made}, anna {annas} it, carl {carls:?} it");
            let refusal = song.undo(back, by("anna")).unwrap_err();
            assert_eq!(refusal.why, Why::AddedToSince, "{case}: {refusal}");
            let cause = &refusal.causes[0];
            assert_eq!(
                (cause.id, cause.change),
                (Some(cable), Some(bens)),
                "{case}"
            );
            assert_eq!(cause.who, Some(Who::new("ben")), "{case}");
            assert_eq!(refusal.fix, format!("Undo change {bens} first"), "{case}");
            // And that works.
            song.undo(bens, by("ben")).unwrap();
            song.undo(back, by("anna")).unwrap();
            assert_eq!(added(song.records(), Id::MAIN), None, "{case}");
        }
    }
}

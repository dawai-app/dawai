//! Another node in a node's place, and another instrument on a track. "Swapping" in plan/song-format.md has the rules.
use common::desk::{Desk, node};
use common::{in_unit, setting, with_tracks};
use song::*;
use std::sync::Arc;

mod common;

/// Made so that each thing about a setting can fit or not: its name, its unit, its range and whether a cable can move it.
fn nodes() -> Arc<Nodes> {
    let number = |low, high| Hold::Number { low, high };
    let moved = Some(number(-100.0, 100.0));
    let set = |id, unit, [low, high]: [f64; 2], start: f64, amount| {
        in_unit(unit, unit, setting(id, number(low, high), start, amount))
    };
    let effect = |id, inputs, settings| NodeInfo {
        id,
        gives_sound: true,
        inputs,
        settings,
        ..NodeInfo::default()
    };
    let source = |id, plays_notes, tune, list| NodeInfo {
        id,
        gives_sound: true,
        plays_notes,
        settings: vec![tune],
        lists: vec![List {
            id: list,
            values: vec![set("gain", "dB", [-60.0, 6.0], 0.0, None)],
        }],
        ..NodeInfo::default()
    };
    let control = |id, plays_notes| NodeInfo {
        id,
        plays_notes,
        settings: vec![set("depth", "%", [0.0, 100.0], 100.0, moved)],
        ..NodeInfo::default()
    };
    let semitones = || set("tune", "st", [-48.0, 48.0], 0.0, moved);
    let all = vec![
        effect(
            "wide",
            vec!["sound", "trigger"],
            vec![
                set("cut", "Hz", [20.0, 20_000.0], 1_000.0, moved),
                set("push", "dB", [-24.0, 24.0], 0.0, moved),
                set("hold", "ms", [1.0, 500.0], 10.0, moved),
            ],
        ),
        // The same names: `cut` goes less far, `push` can't be moved, and `hold` is something else.
        effect(
            "narrow",
            vec!["sound"],
            vec![
                set("cut", "Hz", [20.0, 2_000.0], 1_000.0, moved),
                set("push", "dB", [-24.0, 24.0], 0.0, None),
                set("hold", "beats", [1.0, 500.0], 1.0, moved),
            ],
        ),
        NodeInfo {
            runs_once: true,
            ..effect("whole", vec!["sound"], vec![])
        },
        source("hum", false, semitones(), "parts"),
        source("horn", true, semitones(), "parts"),
        source(
            "drum",
            true,
            set("tune", "Hz", [20.0, 400.0], 50.0, moved),
            "hits",
        ),
        control("turn", false),
        control("swell", true),
        NodeInfo {
            inputs: vec!["trigger"],
            ..control("ear", false)
        },
        NodeInfo {
            only_sends_on: true,
            ..effect(
                "feed",
                vec!["sound"],
                vec![set("level", "dB", [-60.0, 6.0], 0.0, moved)],
            )
        },
    ];
    Arc::new(with_tracks(all))
}

fn swap(node: Id, is: &str) -> Swap {
    Swap {
        node,
        is: is.into(),
        name: None,
        box_name: "Box".into(),
        set: vec![],
    }
}

fn instrument(track: Id, is: &str) -> SwapInstrument {
    SwapInstrument {
        track,
        is: is.into(),
        name: "New".into(),
        box_name: "Box".into(),
        set: vec![],
    }
}

fn made(desk: &mut Desk, kind: Kind, fields: Vec<(&'static str, Value)>) -> Id {
    desk.does(|draft| {
        let id = draft.new_id(kind);
        draft.step(Step::make(id, fields)).map(|()| id)
    })
    .0
}

fn moves(desk: &mut Desk, from: Id, to: Id, setting: &str) -> Id {
    let ends = vec![
        ("from", from.into()),
        ("to", to.into()),
        ("into", setting.into()),
        ("amount", 5.0.into()),
    ];
    made(desk, Kind::Cable, ends)
}

/// Sound from a node into another, or into its trigger.
fn sound(desk: &mut Desk, from: Id, to: Id, into: &str) -> Id {
    let mut ends = vec![
        ("from", from.into()),
        ("to", to.into()),
        ("into", into.into()),
    ];
    if from.kind() == Kind::Track {
        ends.push(("tap", "raw".into()));
    }
    made(desk, Kind::Cable, ends)
}

/// A curve in the arrangement with one point at each of these values.
fn curve(desk: &mut Desk, node: Id, setting: &str, values: &[f64]) -> Id {
    let ends = vec![("node", node.into()), ("setting", setting.into())];
    let curve = made(desk, Kind::Curve, ends);
    for (n, value) in values.iter().enumerate() {
        let point = vec![
            ("in", curve.into()),
            ("at", time::Ticks(n as i64 * 960).into()),
            ("value", (*value).into()),
            ("then", "hold".into()),
        ];
        made(desk, Kind::Point, point);
    }
    curve
}

fn line(desk: &mut Desk, node: Id, list: &str) -> Id {
    let fields = vec![
        ("in", node.into()),
        ("list", list.into()),
        ("order", 1.0.into()),
        ("set.gain", (-6.0).into()),
    ];
    made(desk, Kind::Entry, fields)
}

fn sets(desk: &mut Desk, node: Id, to: &[(&str, f64)]) {
    let step = |(id, x): &(&str, f64)| Step::set(node, format!("set.{id}"), *x);
    desk.does(|draft| to.iter().try_for_each(|to| draft.step(step(to))));
}

fn send(desk: &mut Desk, from: Id, to: Id) -> Id {
    let send = AddSend {
        from,
        to,
        level: Some(-6.0),
        tap: None,
        name: "Send".into(),
    };
    desk.does(|draft| draft.send(send)).0.expect("a feed")
}

/// It's told in the order of the ids.
fn cleared(all: &[(Id, Option<&'static str>)]) -> Vec<Cleared> {
    let all = all.iter().map(|&(id, setting)| Cleared { id, setting });
    let mut all: Vec<_> = all.collect();
    all.sort();
    all
}

#[test]
fn what_fits_stays_and_the_rest_is_told() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let kick = desk.track("Kick");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    let effect = desk.adds(Place::In(track), "wide", "Tone");
    let turn = desk.adds(Place::In(track), "turn", "Turn");
    let ways = desk.ways(hum);
    let set = [("cut", 5_000.0), ("push", 6.0), ("hold", 50.0)];
    sets(&mut desk, effect, &set);
    let on_cut = moves(&mut desk, turn, effect, "cut");
    let on_push = moves(&mut desk, turn, effect, "push");
    let on_hold = moves(&mut desk, turn, effect, "hold");
    let trigger = sound(&mut desk, kick, effect, "trigger");
    let fits = curve(&mut desk, effect, "push", &[1.0, -20.0]);
    let too_high = curve(&mut desk, effect, "cut", &[100.0, 9_000.0]);

    let (_, outcome) = desk.does(|draft| draft.swap(swap(effect, "narrow")));
    let records = desk.song.records();
    let now = records.get(effect).unwrap();
    assert_eq!(now.get("is"), Some(&"narrow".into()));
    assert_eq!(records.name(effect), Some("Tone"));
    assert_eq!(now.get("set.push"), Some(&6.0.into()));
    assert_eq!((now.get("set.cut"), now.get("set.hold")), (None, None));
    assert!(records.get(on_cut).is_some());
    assert_eq!(records.naming_of(fits, Kind::Point).count(), 2);
    let gone = [
        (effect, Some("cut")),
        (effect, Some("hold")),
        (on_push, None),
        (on_hold, None),
        (trigger, None),
        (too_high, None),
    ];
    assert_eq!(outcome.cleared, cleared(&gone));
    // The sound goes the same way.
    assert_eq!(desk.ways(hum), ways);
}

#[test]
fn a_name_and_settings_can_come_with_it() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let effect = desk.adds(Place::In(track), "wide", "Tone");
    sets(&mut desk, effect, &[("cut", 5_000.0)]);
    let (_, outcome) = desk.does(|draft| {
        draft.swap(Swap {
            name: Some("Thin".into()),
            set: vec![("cut".into(), 300.0.into())],
            ..swap(effect, "narrow")
        })
    });
    let records = desk.song.records();
    assert_eq!(records.name(effect), Some("Thin"));
    assert_eq!(records.value(effect, "set.cut"), Some(300.0.into()));
    // It was set again, so nothing is missing.
    assert_eq!(outcome.cleared, []);
}

#[test]
fn a_trigger_goes_to_the_new_ones_trigger() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let kick = desk.track("Kick");
    let effect = desk.adds(Place::In(track), "wide", "Tone");
    let trigger = sound(&mut desk, kick, effect, "trigger");
    let (_, outcome) = desk.does(|draft| draft.swap(swap(effect, "wobbler")));
    assert_eq!(outcome.cleared, []);
    assert!(desk.song.records().get(trigger).is_some());
    // The same node again changes nothing at all.
    let before = desk.song.records().clone();
    let mut draft = desk.song.draft();
    draft.swap(swap(effect, "wobbler")).unwrap();
    assert!(before == *draft.records());
}

#[test]
fn lines_of_a_list_stay_if_the_new_one_has_that_list() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    let part = line(&mut desk, hum, "parts");
    let (_, outcome) = desk.does(|draft| draft.swap(swap(hum, "horn")));
    assert_eq!(outcome.cleared, []);
    let gain = desk.song.records().value(part, "set.gain");
    assert_eq!(gain, Some((-6.0).into()));
    let (_, outcome) = desk.does(|draft| draft.swap(swap(hum, "drum")));
    assert_eq!(outcome.cleared, cleared(&[(part, None)]));
    assert!(desk.song.records().get(part).is_none());
}

#[test]
fn fifty_hertz_never_become_fifty_semitones() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Drums");
    let drum = desk.adds(Place::In(track), "drum", "Drum");
    // 40 is allowed in both.
    sets(&mut desk, drum, &[("tune", 40.0)]);
    let moved = curve(&mut desk, drum, "tune", &[30.0, 40.0]);
    let (_, outcome) = desk.does(|draft| draft.swap(swap(drum, "horn")));
    let gone = [(drum, Some("tune")), (moved, None)];
    assert_eq!(outcome.cleared, cleared(&gone));
    let tune = desk.song.records().value(drum, "set.tune");
    assert_eq!(tune, Some(0.0.into()));
}

#[test]
fn one_that_plays_notes_gets_a_box_round_it() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    desk.adds(Place::In(track), "wide", "Tone");
    let turn = desk.adds(Place::In(track), "turn", "Turn");
    let moved = moves(&mut desk, turn, hum, "tune");
    let place = [("x", 40.0), ("y", 7.0)].map(|(field, at)| Step::set(hum, field, at));
    desk.does(|draft| place.into_iter().try_for_each(|step| draft.step(step)));
    let (added, outcome) = desk.does(|draft| draft.swap(swap(hum, "horn")));
    let around = added.around.expect("a box");
    assert_eq!(outcome.boxes, [(around, hum)]);
    assert_eq!((outcome.cleared, outcome.unheard), (vec![], vec![]));
    let records = desk.song.records();
    assert_eq!(records.get(hum).unwrap().owner(), Some(around));
    assert!(records.get(moved).is_some());
    // The box stands where the node stood.
    assert_eq!(records.value(around, "x"), Some(40.0.into()));
    assert_eq!(records.get(hum).unwrap().get("x"), None);
    assert_eq!(desk.ways(hum), ["Hum > the way out"]);
    let ways = desk.ways(around);
    assert!(
        ways.len() == 1 && ways[0].starts_with("Box > Tone > "),
        "{ways:?}"
    );
    // In a box already, there's no second one.
    let (added, _) = desk.does(|draft| draft.swap(swap(hum, "drum")));
    assert_eq!(added.around, None);
}

#[test]
fn what_cannot_take_its_place_is_refused() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let (horn, _) = desk.does(|draft| draft.add_node(node(Place::In(track), "horn", "Horn")));
    let around = horn.around.unwrap();
    let inside = desk.adds(Place::In(around), "wide", "Tone");
    let turn = desk.adds(Place::In(track), "turn", "Turn");
    let level = desk.song.records().own_node(track, Part::Level).unwrap();
    let echo = desk.track("Echo");
    let feed = send(&mut desk, track, echo);
    for (node, is, wrong) in [
        (horn.node, "wide", "makes sound"),
        (inside, "horn", "changes the sound"),
        (turn, "wide", "gives no sound"),
        (turn, "swell", "follows notes"),
        (inside, "whole", "can't be in a Notes box"),
        (around, "horn", "holds other devices"),
        (horn.node, "case", "holds other devices"),
        (level, "wide", "every track has"),
        (feed, "wide", "sends sound on"),
        (inside, "feed", "sends sound on"),
        (inside, "nothing", "no device called"),
        (track, "wide", "there's no device"),
    ] {
        let refusal = desk.refuses(|draft| draft.swap(swap(node, is)));
        assert!(refusal.wrong.contains(wrong), "{is}: {refusal}");
    }
    // In a box, one that follows notes is fine.
    let turn = desk.adds(Place::In(around), "turn", "Turn 2");
    desk.does(|draft| draft.swap(swap(turn, "swell")));
}

#[test]
fn a_tracks_effects_stay_with_another_instrument() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let kick = desk.track("Kick");
    let (horn, _) = desk.does(|draft| draft.add_node(node(Place::In(track), "horn", "Horn")));
    let around = horn.around.unwrap();
    let tone = desk.adds(Place::In(track), "wide", "Tone");
    let names = ["Own", "Behind", "Both", "Idle"];
    let [own, behind, both, idle] = names.map(|name| desk.adds(Place::In(track), "turn", name));
    moves(&mut desk, own, horn.node, "tune");
    // It moves only what moves the horn, so it goes as well.
    moves(&mut desk, behind, own, "depth");
    moves(&mut desk, both, horn.node, "tune");
    moves(&mut desk, both, tone, "cut");
    let duck = desk.adds(Place::In(kick), "wide", "Duck");
    sound(&mut desk, around, duck, "trigger");
    let first = desk.song.records().clone();
    let before = desk.ways(around);
    let (swapped, outcome) = desk.does(|draft| draft.swap_instrument(instrument(track, "drum")));
    assert_eq!((swapped.sources, swapped.effects), (vec![around], vec![]));
    assert_eq!(swapped.controls, [own, behind]);
    // On another track too, what heard the old one hears the new one.
    assert_eq!(outcome.lost_trigger, []);
    assert_eq!(heard_by(&desk, duck), ["Box"]);
    let records = desk.song.records();
    let there = [tone, both, idle, horn.node].map(|id| records.get(id).is_some());
    assert_eq!(there, [true, true, true, false]);
    // Both boxes are called Box.
    assert_eq!(desk.ways(swapped.added.around.unwrap()), before);
    let number = desk.song.since(0).next_back().unwrap().number;
    desk.song.undo(number, common::by("a1")).unwrap();
    assert!(*desk.song.records() == first);
}

/// What triggers it, by name.
fn heard_by(desk: &Desk, node: Id) -> Vec<String> {
    let records = desk.song.records();
    let cables = records.naming_of(node, Kind::Cable);
    let cables = cables.filter_map(|id| records.get(id));
    let into = cables.filter(|cable| {
        cable.get("to") == Some(&node.into())
            && cable.get("into").and_then(Value::text) == Some("trigger")
    });
    let from = into.filter_map(|cable| records.name(cable.get("from")?.id()?));
    let mut all: Vec<String> = from.map(String::from).collect();
    all.sort();
    all
}

/// What comes can be moved by the very thing that would hear it. That isn't joined, and only if nothing else is, it's told as lost.
#[test]
fn a_trigger_that_would_go_round_is_left_out() {
    for (new, by, lost) in [
        (vec!["Low"], vec![], true),
        (vec!["Low", "High"], vec!["High"], false),
    ] {
        let mut desk = Desk::new(nodes());
        let drums = desk.track("Drums");
        let old = desk.adds(Place::In(drums), "hum", "Kick");
        let pad = desk.track("Pad");
        let ear = desk.adds(Place::In(pad), "ear", "Ear");
        sound(&mut desk, old, ear, "trigger");
        let add = |draft: &mut SongDraft| {
            let mut made = vec![];
            for name in &new {
                made.push(draft.add_node(node(Place::In(drums), "hum", name))?.node);
            }
            let cable = draft.new_id(Kind::Cable);
            let ends = [("from", Value::Id(ear)), ("to", made[0].into())];
            let how = [("into", Value::from("tune")), ("amount", 1.0.into())];
            draft.step(Step::make(cable, ends.into_iter().chain(how)))
        };
        let (_, outcome) = desk.does(|draft| draft.replace_sound(drums, add));
        assert_eq!(heard_by(&desk, ear), by);
        assert_eq!(outcome.lost_trigger, if lost { vec![ear] } else { vec![] });
    }
}

/// One that heard only the Kick of a kit hears the next kit's Kick, and not its hats. Without one it hears all of the new sound,
/// and so does one that heard all of the old sound.
#[test]
fn what_heard_one_of_several_hears_its_namesake() {
    for (new, by_one) in [
        (["kick", "Clap"], vec!["kick"]),
        (["Boom", "Clap"], vec!["Boom", "Clap"]),
    ] {
        let mut desk = Desk::new(nodes());
        let drums = desk.track("Drums");
        let old = ["Kick", "Hats"].map(|name| desk.adds(Place::In(drums), "hum", name));
        let bass = desk.track("Bass");
        let one = desk.adds(Place::In(bass), "wide", "One");
        let all = desk.adds(Place::In(bass), "ear", "All");
        // The same goes for an effect on the track itself.
        let own = desk.adds(Place::In(drums), "wide", "Own");
        sound(&mut desk, old[0], one, "trigger");
        sound(&mut desk, old[0], own, "trigger");
        for from in old {
            sound(&mut desk, from, all, "trigger");
        }
        // Another of that name is heard by the same one, and the new Kick only once.
        let twin = desk.adds(Place::In(drums), "hum", "Kick");
        sound(&mut desk, twin, one, "trigger");
        sound(&mut desk, twin, all, "trigger");
        let add = |draft: &mut SongDraft| {
            new.iter().try_for_each(|name| {
                let add = draft.add_node(node(Place::In(drums), "hum", name));
                add.map(drop)
            })
        };
        let (_, outcome) = desk.does(|draft| draft.replace_sound(drums, add));
        assert_eq!(outcome.lost_trigger, []);
        let told = outcome.hears_all.iter().map(|now| (now.node, now.track));
        let changed = match by_one.len() {
            1 => vec![],
            _ => vec![(one, drums), (own, drums)],
        };
        assert_eq!(told.collect::<Vec<_>>(), changed);
        assert!(
            outcome
                .hears_all
                .iter()
                .all(|now| now.heard.iter().all(|name| name == "Kick"))
        );
        assert_eq!(heard_by(&desk, one), by_one);
        assert_eq!(heard_by(&desk, own), by_one);
        let mut new = new;
        new.sort_unstable();
        assert_eq!(heard_by(&desk, all), new);
    }
}

/// Two sources, one through an effect of its own: `Low > Dirt > Tone`, and `High > Tone`.
fn layers(desk: &mut Desk) -> (Id, [Id; 4]) {
    let track = desk.track("Bass");
    let low = desk.adds(Place::In(track), "hum", "Low");
    let tone = desk.adds(Place::In(track), "wide", "Tone");
    let high = desk.adds(Place::In(track), "hum", "High");
    let dirt = desk.adds(Place::After(low), "narrow", "Dirt");
    (track, [low, high, dirt, tone])
}

#[test]
fn an_effect_of_one_source_goes_with_it() {
    let mut desk = Desk::new(nodes());
    let (track, [low, high, dirt, tone]) = layers(&mut desk);
    let (swapped, outcome) = desk.does(|draft| draft.swap_instrument(instrument(track, "hum")));
    assert_eq!(
        (swapped.sources, swapped.effects),
        (vec![low, high], vec![dirt])
    );
    assert!(outcome.gone.contains(&dirt));
    assert!(desk.song.records().get(tone).is_some());
    let ways = desk.ways(swapped.added.node);
    assert!(
        ways.len() == 1 && ways[0].starts_with("New > Tone > "),
        "{ways:?}"
    );
}

#[test]
fn an_effect_that_other_tracks_come_through_stays() {
    let mut desk = Desk::new(nodes());
    let (track, [_, _, dirt, _]) = layers(&mut desk);
    let arrives = desk.song.records().own_node(track, Part::In).unwrap();
    sound(&mut desk, arrives, dirt, "sound");
    let pad = desk.track("Pad");
    send(&mut desk, pad, track);
    let (swapped, _) = desk.does(|draft| draft.swap_instrument(instrument(track, "hum")));
    assert_eq!(swapped.effects, []);
    // It goes into both, as the two before did.
    let ways = desk.ways(swapped.added.node);
    let starts = ["New > Dirt > Tone > ", "New > Tone > "];
    let count = starts.map(|start| ways.iter().filter(|way| way.starts_with(start)).count());
    assert_eq!((count, ways.len()), ([1, 1], 2), "{ways:?}");
}

#[test]
fn a_sound_that_went_two_ways_still_does() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "New");
    desk.adds(Place::In(track), "wide", "Tone");
    let mute = desk.song.records().own_node(track, Part::Mute).unwrap();
    // Beside the effect, the plain sound too.
    sound(&mut desk, hum, mute, "sound");
    let before = desk.ways(hum);
    assert_eq!(before.len(), 2);
    let (swapped, _) = desk.does(|draft| draft.swap_instrument(instrument(track, "hum")));
    assert_eq!(desk.ways(swapped.added.node), before);
}

#[test]
fn a_track_without_an_instrument_just_gets_one() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    desk.adds(Place::In(track), "wide", "Tone");
    let (swapped, outcome) = desk.does(|draft| draft.swap_instrument(instrument(track, "horn")));
    assert_eq!((swapped.sources, outcome.gone), (vec![], vec![]));
    let ways = desk.ways(swapped.added.around.unwrap());
    assert!(ways[0].starts_with("Box > Tone > "), "{ways:?}");
    for (on, is, wrong) in [
        (track, "wide", "by itself"),
        (swapped.added.node, "horn", "no track"),
        (track, "nothing", "no device called"),
    ] {
        let refusal = desk.refuses(|draft| draft.swap_instrument(instrument(on, is)));
        assert!(refusal.wrong.contains(wrong), "{refusal}");
    }
}

/// Two boxes with something in each, and a control, as a sound that has a file can be. The desk sees that one undo brings the
/// song back, record for record.
#[test]
fn a_sound_of_several_nodes_goes_where_the_old_one_went() {
    let several = |track| {
        move |draft: &mut SongDraft| {
            for name in ["Low", "High"] {
                draft.add_node(AddNode {
                    box_name: format!("{name} box"),
                    ..node(Place::In(track), "horn", name)
                })?;
            }
            let turn = draft.add_node(node(Place::In(track), "turn", "Turn"))?;
            Ok::<Id, Refusal>(turn.node)
        }
    };
    let new = |desk: &Desk, name: &str| {
        let mut all = desk.song.records().of(Kind::Node);
        let is_it = |(_, node): &(Id, &Record)| node.get("name") == Some(&name.into());
        all.find(is_it).unwrap().0
    };

    // In place of one with an effect.
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let (horn, _) = desk.does(|draft| draft.add_node(node(Place::In(track), "horn", "Horn")));
    let tone = desk.adds(Place::In(track), "wide", "Tone");
    let line = curve(&mut desk, tone, "cut", &[500.0]);
    let ((turn, went), outcome) = desk.does(|draft| draft.replace_sound(track, several(track)));
    assert_eq!(went.sources, [horn.around.unwrap()]);
    assert!(desk.song.records().get(line).is_some());
    assert!(desk.song.records().get(turn).is_some());
    assert_eq!((outcome.silent, outcome.unheard), (vec![], vec![]));
    for name in ["Low box", "High box"] {
        let ways = desk.ways(new(&desk, name));
        let start = format!("{name} > Tone > ");
        assert!(ways.len() == 1 && ways[0].starts_with(&start), "{ways:?}");
    }

    // In place of two layers.
    let mut desk = Desk::new(nodes());
    let (track, [low, high, dirt, _]) = layers(&mut desk);
    let ((_, went), _) = desk.does(|draft| draft.replace_sound(track, several(track)));
    assert_eq!((went.sources, went.effects), (vec![low, high], vec![dirt]));
    for name in ["Low box", "High box"] {
        let ways = desk.ways(new(&desk, name));
        let start = format!("{name} > Tone > ");
        assert!(ways.len() == 1 && ways[0].starts_with(&start), "{ways:?}");
    }

    // In place of one that went two ways: each of them still does.
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    desk.adds(Place::In(track), "wide", "Tone");
    let mute = desk.song.records().own_node(track, Part::Mute).unwrap();
    sound(&mut desk, hum, mute, "sound");
    let before = desk.ways(hum);
    assert_eq!(before.len(), 2);
    desk.does(|draft| draft.replace_sound(track, several(track)));
    for name in ["Low box", "High box"] {
        let was: Vec<String> = before.iter().map(|way| way.replace("Hum", name)).collect();
        assert_eq!(desk.ways(new(&desk, name)), was);
    }
}

/// A rack goes with the old sound, but what another track's sound goes through stays in it, with what moves that. Then it isn't
/// suddenly louder, such as without a limiter. The new sound goes past it, and a second one changes nothing more there.
#[test]
fn what_another_track_goes_through_stays_of_a_rack() {
    let racked = |sends: bool| {
        let mut desk = Desk::new(nodes());
        let track = desk.track("Bass");
        let hum = desk.adds(Place::In(track), "hum", "Hum");
        let dirt = desk.adds(Place::In(track), "wide", "Dirt");
        let own = desk.adds(Place::After(hum), "wide", "Own");
        let names = ["Turn", "Idle", "Far"];
        let [turn, idle, far] = names.map(|name| desk.adds(Place::In(track), "turn", name));
        moves(&mut desk, turn, dirt, "cut");
        moves(&mut desk, idle, own, "cut");
        let all = [hum, own, dirt, turn, idle, far];
        let (rack, _) = desk.does(|draft| draft.group(&all, "Old"));
        let last = desk.adds(Place::In(track), "wide", "Last");
        moves(&mut desk, far, last, "cut"); // from in the rack to what comes after it
        let pad = desk.track("Pad");
        if sends {
            send(&mut desk, pad, track);
        }
        (desk, track, rack, all)
    };
    let puts = |desk: &mut Desk, track, name: &str| {
        let add = |draft: &mut SongDraft| draft.add_node(node(Place::In(track), "hum", name));
        desk.does(|draft| draft.replace_sound_and_racks(track, add))
            .0
    };
    let (mut desk, track, rack, [hum, own, dirt, turn, idle, far]) = racked(true);
    let arrives = desk.song.records().own_node(track, Part::In).unwrap();
    let before = desk.ways(arrives);
    assert!(before[0].contains(" > Dirt > Last > "), "{before:?}");
    for name in ["New", "Newer"] {
        let (new, went) = puts(&mut desk, track, name);
        let stayed = if name == "New" { vec![dirt] } else { vec![] };
        assert_eq!(went.stayed, stayed, "{name}");
        let records = desk.song.records();
        for gone in [hum, own, idle] {
            assert!(records.get(gone).is_none(), "{gone}");
        }
        for stays in [dirt, turn, far] {
            assert_eq!(records.value(stays, "rack"), Some(rack.into()), "{stays}");
        }
        assert_eq!(desk.ways(arrives), before);
        let ways = desk.ways(new.node);
        let start = format!("{name} > Last > ");
        assert!(ways.len() == 1 && ways[0].starts_with(&start), "{ways:?}");
    }

    // With nobody sending in, all of it goes.
    let (mut desk, track, rack, all) = racked(false);
    let (_, went) = puts(&mut desk, track, "New");
    assert_eq!(went.stayed, []);
    let records = desk.song.records();
    assert!(all.iter().all(|id| records.get(*id).is_none()));
    assert!(records.get(rack).is_none());
}

/// A control in the old rack can hold something on another track down. It stays, also if it does that through a control outside the
/// rack. What moves only the track's own sound goes, as nobody sends into it.
#[test]
fn what_moves_another_track_stays_of_a_rack() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let hum = desk.adds(Place::In(track), "hum", "Hum");
    let own = desk.adds(Place::After(hum), "wide", "Own");
    let names = ["Straight", "Round", "Idle", "Between"];
    let [straight, round, idle, between] =
        names.map(|name| desk.adds(Place::In(track), "turn", name));
    let pad = desk.track("Pad");
    let far = desk.adds(Place::In(pad), "wide", "Far");
    moves(&mut desk, straight, far, "cut");
    moves(&mut desk, between, far, "cut");
    moves(&mut desk, round, between, "depth");
    moves(&mut desk, idle, own, "cut");
    let (rack, _) = desk.does(|draft| draft.group(&[hum, own], "Old"));
    // One that hears the old sound hears the new one. What it does to another track goes on.
    let ear = desk.adds(Place::In(track), "ear", "Ear");
    moves(&mut desk, ear, far, "cut");
    sound(&mut desk, hum, ear, "trigger");
    for id in [straight, round, ear] {
        desk.does(|draft| draft.step(Step::set(id, "rack", rack)));
    }
    let add = |draft: &mut SongDraft| draft.add_node(node(Place::In(track), "hum", "New"));
    let ((new, went), outcome) = desk.does(|draft| draft.replace_sound_and_racks(track, add));
    assert_eq!(went.stayed, [], "no effect stays");
    assert_eq!(outcome.lost_trigger, []);
    let records = desk.song.records();
    for gone in [hum, own, idle] {
        assert!(records.get(gone).is_none(), "{gone}");
    }
    let goes = |from: Id, to: Id, into: &str| {
        let cables = records.naming_of(from, Kind::Cable);
        let cables = cables.filter_map(|id| records.get(id));
        let same = cables.filter(|cable| {
            cable.get("from") == Some(&from.into())
                && cable.get("to") == Some(&to.into())
                && cable.get("into").and_then(Value::text) == Some(into)
        });
        same.count()
    };
    assert_eq!(goes(new.node, ear, "trigger"), 1);
    for (stays, to, into) in [
        (straight, far, "cut"),
        (round, between, "depth"),
        (ear, far, "cut"),
    ] {
        assert_eq!(records.value(stays, "rack"), Some(rack.into()), "{stays}");
        assert_eq!(goes(stays, to, into), 1, "{stays}");
    }
}

/// Whoever adds can have reasons of its own not to, once the old sound is gone already.
#[test]
fn a_sound_that_is_not_added_after_all_leaves_the_old_one() {
    let mut desk = Desk::new(nodes());
    let (track, _) = layers(&mut desk);
    let no = desk.refuses(|draft| {
        draft.replace_sound(track, |draft| {
            draft.add_node(node(Place::In(track), "hum", "New"))?;
            draft.add_node(node(Place::In(track), "nothing", "Nothing"))
        })
    });
    assert!(no.wrong.contains("no device called"), "{no}");
}

/// Its number would be read in the old one's unit: 5 beats as 5 ms. Two that have it in the same unit go back as ever.
#[test]
fn a_swap_stays_while_something_was_made_for_the_new_one_in_another_unit() {
    type Makes = fn(&mut Desk, Id, Id, &str);
    let cable: Makes = |desk, turn, tone, on| {
        moves(desk, turn, tone, on);
    };
    let setting: Makes = |desk, _, tone, on| sets(desk, tone, &[(on, 30.0)]);
    let automation: Makes = |desk, _, tone, on| {
        let ends = vec![("node", tone.into()), ("setting", on.into())];
        made(desk, Kind::Curve, ends);
    };
    let player: Makes = |desk, _, tone, on| {
        let fields = vec![
            ("name", "Mover".into()),
            ("on", tone.into()),
            ("setting", on.into()),
            ("code", "// 5".into()),
            ("seed", 7i64.into()),
            ("by", "Agent".into()),
        ];
        made(desk, Kind::Player, fields);
    };
    let last = |song: &Song| song.since(0).next_back().unwrap().number;
    let by = || common::by("anna");
    for (n, makes) in [cable, setting, automation, player].into_iter().enumerate() {
        for (on, goes_back) in [("hold", false), ("cut", true)] {
            let mut desk = Desk::new(nodes());
            let track = desk.track("Bass");
            let tone = desk.adds(Place::In(track), "wide", "Tone");
            let turn = desk.adds(Place::In(track), "turn", "Turn");
            let before = desk.song.records().clone();
            desk.does(|draft| draft.swap(swap(tone, "narrow")));
            let swapped = last(&desk.song);
            makes(&mut desk, turn, tone, on);
            let since = last(&desk.song);

            let mut song = desk.song;
            let all = song.cancel_all(&[swapped], by()).unwrap();
            assert_eq!(all.stay.is_empty(), goes_back, "{n} {on}");
            if goes_back {
                continue;
            }
            let no = song.undo(swapped, by()).unwrap_err();
            assert_eq!(no.fix, format!("{UNDO_CHANGE}{since} first"), "{n}");
            // One undo of both, and that undone again.
            let both = song.cancel_all(&[swapped, since], by()).unwrap();
            assert!(both.stay.is_empty() && *song.records() == before, "{n}");
            song.undo(both.undo.unwrap(), by()).unwrap();
            // One after the other.
            song.undo(since, by()).unwrap();
            let undo = song.undo(swapped, by()).unwrap();
            assert!(*song.records() == before, "{n}");
            // What's made for the old one keeps the new one from coming back in the same way.
            let mut desk = Desk { song };
            makes(&mut desk, turn, tone, on);
            assert!(desk.song.undo(undo, by()).is_err(), "{n}");
        }
    }
}

/// A box can only be in itself in a draft, but nothing may follow it for ever.
#[test]
fn a_half_done_draft_does_not_hang_it() {
    let mut desk = Desk::new(nodes());
    let track = desk.track("Bass");
    let (horn, _) = desk.does(|draft| draft.add_node(node(Place::In(track), "horn", "Horn")));
    let turn = desk.adds(Place::In(track), "turn", "Turn");
    moves(&mut desk, turn, horn.node, "tune");
    let around = horn.around.unwrap();
    let mut draft = desk.song.draft();
    draft.step(Step::set(around, "in", around)).unwrap();
    let _ = draft.swap(swap(horn.node, "drum"));
    let _ = draft.swap_instrument(instrument(track, "drum"));
    let steps = draft.done().0;
    assert!(desk.song.edit(steps, common::by("anna")).is_err());
}

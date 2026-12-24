//! Changing the notes of a clip, a drum's note, and what stands along the song. "Larger actions" in plan/song-format.md has the
//! rules.
use common::desk::Desk;
use common::{all_nodes, by, setting, with_tracks};
use song::*;
use std::sync::Arc;
use time::Ticks;

mod common;

fn clip(desk: &mut Desk, track: Id, at: i64) -> Id {
    let clip = desk.song.new_id(Kind::Clip);
    let time = |at| Value::Time(Ticks(at));
    let fields = [
        ("in", track.into()),
        ("name", format!("From {at}").as_str().into()),
        ("at", time(at)),
        ("for", time(960)),
        ("loop", time(960)),
        ("from", time(0)),
    ];
    let steps = vec![Step::make(clip, fields)];
    desk.song.edit(steps, by("anna")).unwrap();
    clip
}

fn note(at: i64, pitch: i64, vel: i64) -> NewNote {
    NewNote {
        at: Ticks(at),
        pitch,
        len: Ticks(5),
        vel,
    }
}

/// Start, pitch and velocity, and which note it is.
fn notes(desk: &Desk, clip: Id) -> Vec<((i64, i64, i64), Id)> {
    let records = desk.song.records();
    let all = records.naming_of(clip, Kind::Note).map(|id| {
        let whole = |field| records.value(id, field).unwrap().whole().unwrap();
        let at = records.value(id, "at").unwrap().time().unwrap().0;
        ((at, whole("pitch"), whole("vel")), id)
    });
    let mut all: Vec<_> = all.collect();
    all.sort();
    all
}

fn places(desk: &Desk, clip: Id) -> Vec<(i64, i64, i64)> {
    let all = notes(desk, clip).into_iter();
    all.map(|(note, _)| note).collect()
}

#[test]
fn a_note_that_stays_keeps_its_id() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let clip = clip(&mut desk, track, 0);
    let first = vec![note(0, 36, 90), note(10, 38, 80), note(20, 40, 70)];
    desk.does(|draft| draft.put_notes(clip, first));
    let was = notes(&desk, clip);

    let change = ReplaceNotes {
        clip,
        stretch: Some((Ticks(0), Ticks(20))),
        notes: vec![note(0, 36, 90), note(10, 39, 80)],
    };
    let (_, outcome) = desk.does(|draft| draft.replace_notes(change));
    assert_eq!((outcome.made.len(), outcome.gone.len()), (1, 1));
    let is = notes(&desk, clip);
    assert_eq!((is[0], is[2]), (was[0], was[2]), "they're the same notes");
    assert_eq!(is[1].0, (10, 39, 80));
    // Someone else can still change another note of the clip, and this can still be undone.
    let last = desk.song.since(0).next_back().unwrap().number;
    let other = vec![Step::set(was[2].1, "vel", 100i64)];
    desk.song.edit(other, by("ben")).unwrap();
    desk.song.undo(last, by("anna")).unwrap();
    assert_eq!(
        places(&desk, clip),
        [(0, 36, 90), (10, 38, 80), (20, 40, 100)]
    );

    // One where there's a note already only gives that its velocity.
    desk.does(|draft| draft.put_notes(clip, vec![note(0, 36, 50)]));
    assert_eq!(notes(&desk, clip)[0], ((0, 36, 50), was[0].1));
    let change = ReplaceNotes {
        clip,
        stretch: Some((Ticks(0), Ticks(20))),
        notes: vec![note(20, 36, 90)],
    };
    desk.refuses(|draft| draft.replace_notes(change));
    let nothing = ReplaceNotes {
        clip,
        stretch: None,
        notes: vec![],
    };
    desk.does(|draft| draft.replace_notes(nothing));
    assert_eq!(places(&desk, clip), []);
}

#[test]
fn notes_that_move_make_room_but_not_for_each_other() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Bass");
    let clip = clip(&mut desk, track, 0);
    let first = [36, 48, 60].map(|pitch| note(0, pitch, pitch)).into();
    desk.does(|draft| draft.put_notes(clip, first));
    let was = notes(&desk, clip);
    let up = |id, pitch| MoveNote {
        id,
        at: Ticks(0),
        pitch,
    };
    // Both go up an octave: the first into the second's place, and the second onto one that stays.
    let moves = [up(was[0].1, 48), up(was[1].1, 60)];
    desk.does(|draft| draft.move_notes(&moves));
    let is = notes(&desk, clip);
    assert_eq!(is, [((0, 48, 36), was[0].1), ((0, 60, 48), was[1].1)]);
    let steps = {
        let mut draft = desk.song.draft();
        draft.move_notes(&[up(was[0].1, 128)]).unwrap();
        draft.done().0
    };
    assert!(
        desk.song.edit(steps, by("anna")).is_err(),
        "no note is that high"
    );
    let gone = desk.refuses(|draft| draft.move_notes(&[up(was[2].1, 50)]));
    assert_eq!(gone.why, Why::NotThere);
}

#[test]
fn a_drum_takes_its_hits_in_every_clip_along() {
    let mut desk = Desk::new(all_nodes());
    let (track, other) = (desk.track("Drums"), desk.track("Bass"));
    let node = desk.adds(Place::In(track), "wobbler", "Wobble");
    let clips = [(track, 0), (track, 960), (other, 0)];
    let clips = clips.map(|(track, at)| clip(&mut desk, track, at));
    for clip in clips {
        let hits = vec![note(0, 3, 90), note(10, 3, 80), note(10, 5, 70)];
        desk.does(|draft| draft.put_notes(clip, hits));
    }
    // `count` stands in for the note of a row: it starts at 3.
    let row = |to| MoveRow {
        settings: vec![(node, "set.count".into())],
        to,
    };
    desk.does(|draft| draft.move_row(row(5)));
    assert_eq!(
        desk.song.records().value(node, "set.count"),
        Some(5i64.into())
    );
    let moved = [(0, 5, 90), (10, 5, 80)];
    let stays = [(0, 3, 90), (10, 3, 80), (10, 5, 70)];
    assert_eq!(places(&desk, clips[0]), moved);
    assert_eq!(places(&desk, clips[1]), moved);
    assert_eq!(places(&desk, clips[2]), stays, "another track");
    let wrong = MoveRow {
        settings: vec![(node, "set.count".into()), (node, "set.shape".into())],
        to: 4,
    };
    desk.refuses(|draft| draft.move_row(wrong));
}

/// Each drum can have a box of its own, so it isn't only the lines of one list that are drums.
#[test]
fn a_drum_never_takes_the_hits_of_another() {
    let mut desk = Desk::new(all_nodes());
    let track = desk.track("Drums");
    let drums = ["Kick", "Snare"].map(|name| desk.adds(Place::In(track), "wobbler", name));
    let clip = clip(&mut desk, track, 0);
    let row = |of: &[Id], to| MoveRow {
        settings: of.iter().map(|node| (*node, "set.count".into())).collect(),
        to,
    };
    let hits = vec![note(0, 3, 90), note(10, 5, 80)];
    desk.does(|draft| draft.put_notes(clip, hits));
    // Both start on 3, so one can't go without the other.
    let refusal = desk.refuses(|draft| draft.move_row(row(&drums[..1], 5)));
    assert_eq!(refusal.id, Some(drums[1]));
    desk.does(|draft| draft.step(Step::set(drums[1], "set.count", 5i64)));
    let refusal = desk.refuses(|draft| draft.move_row(row(&drums[..1], 5)));
    assert_eq!(refusal.id, Some(drums[1]));
    desk.does(|draft| draft.move_row(row(&drums[..1], 4)));
    assert_eq!(places(&desk, clip), [(0, 4, 90), (10, 5, 80)]);
    desk.does(|draft| draft.step(Step::set(drums[1], "set.count", 4i64)));
    desk.does(|draft| draft.move_row(row(&drums, 6)));
    assert_eq!(places(&desk, clip), [(0, 6, 90), (10, 5, 80)]);
}

/// A box says which notes it plays by its lowest and its highest one. One that plays more than the drum that's moved isn't
/// that drum's note.
#[test]
fn a_drum_in_a_box_of_its_own_is_only_in_the_way_of_its_own_note() {
    let whole = |id, start: i64| setting(id, Hold::Whole { low: 0, high: 127 }, start, None);
    let keys = NodeInfo {
        id: "keys",
        gives_sound: true,
        settings: vec![whole("low", 0), whole("high", 127)],
        ..NodeInfo::default()
    };
    let mut desk = Desk::new(Arc::new(with_tracks(vec![keys])));
    let track = desk.track("Drums");
    let boxes = [("Kick", 36i64, 36i64), ("Snare", 38, 38), ("All", 0, 127)];
    let [kick, snare, all] = boxes.map(|(name, low, high)| {
        let id = desk.adds(Place::In(track), "keys", name);
        desk.does(|draft| {
            // Something has to change, also for the one that's like that from the start.
            draft.step(Step::set(id, "x", 1.0))?;
            draft.step(Step::set(id, "set.low", low))?;
            draft.step(Step::set(id, "set.high", high))
        });
        id
    });
    let clip = clip(&mut desk, track, 0);
    let hits = vec![note(0, 36, 90), note(10, 38, 80), note(20, 60, 70)];
    desk.does(|draft| draft.put_notes(clip, hits));
    let kick_to = |to| MoveRow {
        settings: vec![(kick, "set.low".into()), (kick, "set.high".into())],
        to,
    };
    let refusal = desk.refuses(|draft| draft.move_row(kick_to(38)));
    assert_eq!((refusal.id, refusal.why), (Some(snare), Why::InTheWay));

    desk.does(|draft| draft.move_row(kick_to(40)));
    assert_eq!(
        places(&desk, clip),
        [(0, 40, 90), (10, 38, 80), (20, 60, 70)]
    );
    let plays = |desk: &Desk, node| {
        let note = |field| desk.song.records().value(node, field);
        [note("set.low"), note("set.high")].map(|note| note.unwrap().whole().unwrap())
    };
    assert_eq!(plays(&desk, kick), [40, 40]);
    assert_eq!(plays(&desk, all), [0, 127]);

    // One that plays only some notes would lose the hits. Naming it too would put all of its notes on one.
    desk.does(|draft| draft.step(Step::set(all, "set.high", 50i64)));
    let refusal = desk.refuses(|draft| draft.move_row(kick_to(60)));
    assert_eq!(refusal.id, Some(all));
    assert!(
        refusal.fix.contains("which notes that one plays"),
        "{refusal}"
    );
}

#[test]
fn a_tempo_a_signature_or_a_section_takes_the_place_of_another() {
    let mut desk = Desk::new(all_nodes());
    let bpm = |bpm: f64| vec![("bpm", bpm.into()), ("then", "hold".into())];
    let mut put =
        |kind, at, fields: Vec<_>| desk.does(|draft| draft.put_mark(kind, Ticks(at), fields)).0;
    let first = put(Kind::Tempo, 960, bpm(100.0));
    assert_eq!(put(Kind::Tempo, 960, bpm(110.0)), first);
    let second = put(Kind::Tempo, 1_920, bpm(90.0));
    let intro = put(Kind::Section, 0, vec![("name", "Intro".into())]);
    let verse = put(Kind::Section, 960, vec![("name", "Verse".into())]);

    // One goes where the other is, which goes on: nothing is lost.
    let moves = [(first, Ticks(1_920)), (second, Ticks(2_880))];
    desk.does(|draft| draft.move_marks(&moves));
    // Alone it takes the place of the other.
    desk.does(|draft| draft.move_marks(&[(first, Ticks(2_880)), (verse, Ticks(0))]));
    let records = desk.song.records();
    assert_eq!(records.get(second), None);
    assert_eq!(records.value(first, "bpm"), Some(110.0.into()));
    assert_eq!(
        records.get(intro),
        None,
        "a section at the start is like any other"
    );

    let start = records.of(Kind::Tempo).map(|(id, _)| id);
    let start = start.into_iter().find(|id| *id != first).unwrap();
    let fields = bpm(140.0);
    let refusal = desk.refuses(|draft| draft.put_mark(Kind::Tempo, Ticks(0), fields));
    assert!(refusal.fix.contains(&start.to_string()), "{refusal}");
    desk.refuses(|draft| draft.move_marks(&[(first, Ticks(0))]));
    desk.refuses(|draft| draft.move_marks(&[(start, Ticks(960))]));
}

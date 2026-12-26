//! What a song becomes: clips, curves, cables and tracks.
use common::*;
use engine::{Clock, EntryValue, Goes, Note, Plan, Ready, Then};
use song::{Id, Kind, Part, Step, Value};
use std::sync::Arc;
use time::Ticks;
use translator::{ByPlayer, Given, Plays, cable_id, node_id, song_id};

mod common;

/// Where the cables between two nodes go in.
fn joined(plan: &Plan, from: Id, to: Id) -> Vec<Goes> {
    let ends = (node_id(from), node_id(to));
    let cables = plan.cables.iter().filter(|c| (c.from, c.to) == ends);
    cables.map(|cable| cable.into).collect()
}

fn plays(plan: &Plan) -> &[engine::Pattern] {
    &plan.tracks.last().unwrap().plays
}

#[test]
fn a_new_songs_final_mix_goes_through_a_limiter() {
    let mut desk = Desk::default();
    let plan = desk.plan();
    let [level, out] = [Part::Level, Part::Out].map(|part| desk.own(Id::MAIN, part));
    let nodes = all_nodes(&plan);
    let limiter = nodes.iter().find(|node| node.is.id == "limiter").unwrap();
    let limiter = song_id(limiter.id).unwrap();
    assert_eq!(joined(&plan, level, limiter), [Goes::Sound]);
    assert_eq!(joined(&plan, limiter, out), [Goes::Sound]);
    assert_eq!(joined(&plan, level, out), []);
    assert_eq!(plan.heard, node_id(out));
}

#[test]
fn a_new_track_is_joined_up_and_goes_to_the_final_mix() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let plan = desk.plan();
    let own = Part::ALL.map(|part| desk.own(bass, part));
    for pair in own.windows(2) {
        assert_eq!(joined(&plan, pair[0], pair[1]), [Goes::Sound]);
    }
    let arrives = desk.own(Id::MAIN, Part::In);
    assert_eq!(joined(&plan, own[3], arrives), [Goes::Sound]);
    let nodes = plan.tracks.last().unwrap().nodes.iter();
    let is: Vec<_> = nodes.map(|node| node.is.id).collect();
    assert_eq!(is, ["in", "mute", "level", "out"]);
}

#[test]
fn a_clip_goes_round_from_where_it_begins() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let later = desk.clip(bass, 16.0, 8.0, 4.0, 1.0);
    let first = desk.clip(bass, 0.0, 16.0, 4.0, 0.0);
    // In no order, and the last one is past the end of the loop.
    let notes = [(2.0, 0.5, 43, 90), (0.0, 1.0, 36, 100), (4.0, 1.0, 50, 100)];
    desk.notes(first, &notes);
    let plan = desk.plan();
    let places = plays(&plan).iter().map(|p| (p.from, p.to, p.round, p.into));
    assert_eq!(
        places.collect::<Vec<_>>(),
        [
            (beats(0.0), Some(beats(16.0)), beats(4.0), beats(0.0)),
            (beats(16.0), Some(beats(24.0)), beats(4.0), beats(1.0)),
        ]
    );
    let notes = plays(&plan)[0].notes.iter();
    assert_eq!(
        notes
            .map(|n| (n.at, n.long, n.key, n.velocity))
            .collect::<Vec<_>>(),
        [
            (beats(0.0), beats(1.0), 36, 100),
            (beats(2.0), beats(0.5), 43, 90),
        ]
    );
    assert!(plays(&plan)[1].notes.is_empty());

    // With a longer loop, the note that was past its end is heard.
    desk.set(first, "loop", beats(8.0));
    assert_eq!(plays(&desk.plan())[0].notes.len(), 3);
    // Beginning past the end of the loop counts round.
    desk.set(later, "from", beats(9.5));
    assert_eq!(plays(&desk.plan())[1].into, beats(1.5));
}

#[test]
fn a_track_can_play_a_clip_of_the_grid_or_nothing() {
    let mut desk = Desk::default();
    let lead = desk.track("Lead");
    let bass = desk.track("Bass");
    let filter = desk.node(bass, "filter", &[]);
    let line = desk.clip(bass, 0.0, 8.0, 8.0, 0.0);
    desk.notes(line, &[(0.0, 1.0, 36, 100)]);
    desk.curve(Some(line), filter, "cutoff", &[(0.0, 500.0, "hold")]);
    let row = [("name", "Intro".into()), ("order", 1.0.into())];
    let row = desk.make(Kind::Row, &row);
    let grid = [
        ("in", bass.into()),
        ("name", "Loop".into()),
        ("row", row.into()),
        ("loop", beats(2.0).into()),
        ("from", beats(3.0).into()),
    ];
    let grid = desk.make(Kind::Clip, &grid);
    desk.notes(grid, &[(0.5, 0.5, 40, 80)]);
    desk.curve(Some(grid), filter, "cutoff", &[(0.0, 300.0, "hold")]);

    // The notes that are played, and what the filter does meanwhile.
    let of = |plan: &Plan| {
        let all = plan.tracks.iter().flat_map(|track| &track.plays);
        let notes = all.map(|p| (p.from, p.to, p.round, p.into, p.notes[0].key));
        let moved = setting(plan, filter, "cutoff").map(|_| {
            let patterns = &curve(plan, filter, "cutoff").patterns;
            assert_eq!(patterns.len(), 1);
            (
                patterns[0].from,
                patterns[0].round,
                patterns[0].points[0].value,
            )
        });
        (notes.collect::<Vec<_>>(), moved)
    };
    // The timeline knows nothing of the grid.
    let timeline = (
        vec![(Ticks(0), Some(beats(8.0)), beats(8.0), Ticks(0), 36)],
        Some((Ticks(0), beats(8.0), 500.0)),
    );
    assert_eq!(of(&desk.plan()), timeline);

    let began = beats(12.0);
    let launched = Plays::Clip {
        clip: grid,
        since: began,
    };
    desk.performed.tracks.insert(bass, launched);
    let round = (
        vec![(began, None, beats(2.0), beats(1.0), 40)],
        Some((began, beats(2.0), 300.0)),
    );
    assert_eq!(of(&desk.plan()), round);
    desk.performed.tracks.insert(bass, Plays::Nothing);
    assert_eq!(of(&desk.plan()), (vec![], None));
    desk.performed.tracks.insert(bass, Plays::Timeline);
    assert_eq!(of(&desk.plan()), timeline);

    // One that's on another track, or gone altogether, is silent.
    desk.performed.tracks.insert(lead, launched);
    assert_eq!(of(&desk.plan()), timeline);
    desk.performed.tracks.remove(&lead);
    desk.performed.tracks.insert(bass, launched);
    desk.edit(vec![Step::Remove(grid)]);
    assert_eq!(of(&desk.plan()), (vec![], None));
}

#[test]
fn a_clips_curve_goes_over_the_arrangements_and_that_over_what_is_stored() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let filter = desk.node(bass, "filter", &[("cutoff", 800.0.into())]);
    assert_eq!(still(&desk.plan(), filter, "cutoff"), 800.0);
    assert!(setting(&desk.plan(), filter, "resonance").is_none());

    // With nothing in the arrangement, what's stored is heard around the clip.
    let clip = desk.clip(bass, 4.0, 8.0, 4.0, 1.0);
    let points = [(0.0, 200.0, "line"), (4.0, 2000.0, "hold")];
    let inside = desk.curve(Some(clip), filter, "cutoff", &points);
    let plan = desk.plan();
    let both = curve(&plan, filter, "cutoff");
    let values = |points: &[engine::Point]| points.iter().map(|p| p.value).collect::<Vec<_>>();
    assert_eq!(values(&both.points), [800.0]);
    assert_eq!(both.patterns.len(), 1);
    let round = &both.patterns[0];
    assert_eq!(
        (round.from, round.to, round.round, round.into),
        (beats(4.0), Some(beats(12.0)), beats(4.0), beats(1.0))
    );
    let points = round.points.iter().map(|p| (p.at, p.value, p.then));
    assert_eq!(
        points.collect::<Vec<_>>(),
        [
            (Ticks(0), 200.0, Then::Line),
            (beats(4.0), 2000.0, Then::Hold)
        ]
    );

    let points = [(8.0, 5000.0, "hold"), (0.0, 100.0, "line")];
    let outside = desk.curve(None, filter, "cutoff", &points);
    let plan = desk.plan();
    let both = curve(&plan, filter, "cutoff");
    assert_eq!(values(&both.points), [100.0, 5000.0]);
    assert_eq!(both.patterns.len(), 1);

    // They're in the order of their clips, and not in the one they were made in.
    let before = desk.clip(bass, 0.0, 2.0, 2.0, 0.0);
    let first = desk.curve(Some(before), filter, "cutoff", &[(0.0, 90.0, "hold")]);
    let plan = desk.plan();
    let from = curve(&plan, filter, "cutoff")
        .patterns
        .iter()
        .map(|p| p.from);
    assert_eq!(from.collect::<Vec<_>>(), [beats(0.0), beats(4.0)]);
    desk.edit(vec![Step::Remove(first)]);

    // One without any points is no curve.
    for curve in [inside, outside] {
        let points = desk.song.records().naming_of(curve, Kind::Point);
        let steps = points.map(Step::Remove).collect();
        desk.edit(steps);
    }
    assert_eq!(still(&desk.plan(), filter, "cutoff"), 800.0);
}

#[test]
fn a_macro_moves_a_macro_an_lfo_and_a_filter() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let energy = desk.node(Id::SONG, "macro", &[("value", 50.0.into())]);
    let dirt = desk.node(Id::SONG, "macro", &[]);
    let lfo = desk.node(bass, "lfo", &[]);
    let filter = desk.node(bass, "filter", &[]);
    desk.moves(energy, dirt, "value", 80.0);
    desk.moves(dirt, lfo, "depth", -40.0);
    desk.moves(lfo, filter, "cutoff", 24.0);
    desk.moves(energy, filter, "cutoff", 7.0);
    let plan = desk.plan();
    for (from, to, into, by) in [
        (energy, dirt, "value", 80.0),
        (dirt, lfo, "depth", -40.0),
        (lfo, filter, "cutoff", 24.0),
        (energy, filter, "cutoff", 7.0),
    ] {
        assert_eq!(joined(&plan, from, to), [Goes::Setting(into, by)]);
    }
    let song = plan.tracks[0]
        .nodes
        .iter()
        .map(|node| song_id(node.id).unwrap());
    assert_eq!(song.collect::<Vec<_>>(), [energy, dirt]);
}

#[test]
fn a_cable_leaves_a_track_where_it_says() {
    let mut desk = Desk::default();
    let kick = desk.track("Kick");
    let bass = desk.track("Bass");
    let saw = desk.node(kick, "saw", &[]);
    let [mute, out] = [Part::Mute, Part::Out].map(|part| desk.own(kick, part));
    desk.cable(saw, mute);
    let duck = desk.node(bass, "compressor", &[]);
    let nodes = all_nodes(&desk.plan()).len();

    let cable = desk.join(kick, "after", duck, "trigger", None);
    assert_eq!(joined(&desk.plan(), out, duck), [Goes::Trigger]);
    desk.set(cable, "tap", "before");
    let plan = desk.plan();
    assert_eq!(joined(&plan, mute, duck), [Goes::Trigger]);
    assert_eq!(all_nodes(&plan).len(), nodes, "nothing is added");

    // From before the mute, it leaves from a node beside it that's given all the same sound.
    desk.set(cable, "tap", "raw");
    let plan = desk.plan();
    assert_eq!(all_nodes(&plan).len(), nodes + 1);
    let mine = plan
        .cables
        .iter()
        .find(|c| c.id == cable_id(cable))
        .unwrap();
    let beside = mine.from;
    assert_eq!(song_id(beside), Some(kick));
    assert_eq!((mine.to, mine.into), (node_id(duck), Goes::Trigger));
    let arrives = |to| {
        let into = plan.cables.iter().filter(move |c| c.to == to);
        let mut from: Vec<_> = into.map(|c| c.from).collect();
        from.sort();
        from
    };
    assert_eq!(arrives(beside), arrives(node_id(mute)));
    assert_eq!(
        arrives(beside).len(),
        2,
        "what the track is sent, and the saw"
    );
    let mut ids: Vec<_> = plan.cables.iter().map(|c| c.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), plan.cables.len(), "each has an id of its own");

    // It goes again with what needed it.
    desk.edit(vec![Step::Remove(cable)]);
    assert_eq!(all_nodes(&desk.plan()).len(), nodes);
}

#[test]
fn a_box_holds_its_nodes_and_its_rows_are_in_order() {
    let mut desk = Desk::default();
    let drums = desk.track("Drums");
    let kit = [("play", "Mono".into()), ("voices", 3i64.into())];
    let kit = desk.node(drums, "notes", &kit);
    let saw = desk.node(kit, "saw", &[]);
    let voices = desk.cable(saw, kit);
    let row = |name: &str, note: i64| {
        [
            ("name", Value::from(name)),
            ("note", note.into()),
            ("choke", 1i64.into()),
        ]
    };
    let shut = desk.entry(kit, "rows", Some(2.0), &row("Shut hat", 42));
    let open = desk.entry(kit, "rows", Some(1.0), &row("Open hat", 46));
    let plan = desk.plan();
    let track = plan.tracks.last().unwrap();
    assert!(track.nodes.iter().all(|node| node.id != node_id(saw)));
    let held: Vec<_> = node(&plan, kit).holds.iter().map(|node| node.id).collect();
    assert_eq!(held, [node_id(saw)]);
    let leaves = plan
        .cables
        .iter()
        .find(|c| c.id == cable_id(voices))
        .unwrap();
    assert_eq!((leaves.to, leaves.into), (node_id(kit), Goes::Sound));
    let set = ["play", "voices"].map(|name| still(&plan, kit, name));
    assert_eq!(set, [1.0, 3.0]);

    let rows = |plan: &Plan| {
        let values = |values: &[EntryValue]| match values {
            [
                EntryValue::Text(name),
                EntryValue::Number(note),
                EntryValue::Number(choke),
            ] => (name.clone(), *note, *choke),
            _ => panic!("a name and two numbers"),
        };
        let rows = node(plan, kit).list.iter();
        rows.map(|e| (e.id, values(&e.values))).collect::<Vec<_>>()
    };
    let shut = (shut.number() as u32, ("Shut hat".to_string(), 42.0, 1.0));
    let first = (open.number() as u32, ("Open hat".to_string(), 46.0, 1.0));
    assert_eq!(rows(&plan), [first.clone(), shut.clone()]);
    // Moved behind the other, it keeps its id.
    desk.set(open, "order", 3.0);
    assert_eq!(rows(&desk.plan()), [shut, first]);
}

#[test]
fn tempo_and_signatures_are_the_songs() {
    let mut desk = Desk::default();
    let slower = [
        ("at", beats(8.0).into()),
        ("bpm", 60.0.into()),
        ("then", "hold".into()),
    ];
    desk.make(Kind::Tempo, &slower);
    let three = [
        ("at", beats(8.0).into()),
        ("top", 3i64.into()),
        ("bottom", 4i64.into()),
    ];
    desk.make(Kind::Signature, &three);
    let time = desk.plan().time;
    assert_eq!(time.seconds(beats(9.0)).0, 5.0);
    assert_eq!(time.next(time::Line::Bar, beats(9.0)), beats(11.0));
    let start = desk.song.records().of(Kind::Tempo).next().unwrap().0;
    desk.set(start, "bpm", 240.0);
    assert_eq!(desk.plan().time.seconds(beats(9.0)).0, 3.0);
}

#[test]
fn only_what_an_edit_touches_is_worked_out_again() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let filter = desk.node(bass, "filter", &[]);
    let clip = desk.clip(bass, 0.0, 16.0, 4.0, 0.0);
    let other = desk.clip(bass, 16.0, 16.0, 4.0, 0.0);
    let notes = desk.notes(clip, &[(0.0, 1.0, 36, 100), (1.0, 1.0, 38, 100)]);
    let elsewhere = desk.notes(other, &[(0.0, 1.0, 36, 100)]);
    let points = [(0.0, 200.0, "line"), (4.0, 900.0, "hold")];
    let line = desk.curve(None, filter, "cutoff", &points);
    let point = desk.song.records().naming_of(line, Kind::Point).next();
    // Whether the notes and the points are the very same ones as before.
    let long = |plan: &Plan| {
        let notes = plays(plan)[0].notes.clone();
        (notes, curve(plan, filter, "cutoff").points.clone())
    };
    let mut was = long(&desk.plan());
    let mut same = |desk: &mut Desk| {
        let now = long(&desk.plan());
        let same = (Arc::ptr_eq(&now.0, &was.0), Arc::ptr_eq(&now.1, &was.1));
        was = now;
        same
    };
    assert_eq!(same(&mut desk), (true, true));
    desk.set(filter, "set.cutoff", 300.0);
    desk.set(elsewhere[0], "pitch", 40i64);
    desk.set(bass, "name", "Low");
    desk.node(bass, "saw", &[]);
    assert_eq!(same(&mut desk), (true, true));
    desk.set(point.unwrap(), "value", 250.0);
    assert_eq!(same(&mut desk), (true, false));
    desk.set(notes[0], "vel", 50i64);
    assert_eq!(same(&mut desk), (false, true));
}

#[test]
fn a_note_that_goes_to_another_clip_leaves_the_first() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let from = desk.clip(bass, 0.0, 4.0, 4.0, 0.0);
    let to = desk.clip(bass, 4.0, 4.0, 4.0, 0.0);
    let notes = desk.notes(from, &[(0.0, 1.0, 36, 100)]);
    let counts = |desk: &mut Desk| {
        let plan = desk.plan();
        plays(&plan)
            .iter()
            .map(|p| p.notes.len())
            .collect::<Vec<_>>()
    };
    assert_eq!(counts(&mut desk), [1, 0]);
    let moved = desk.set(notes[0], "in", to);
    assert_eq!(counts(&mut desk), [0, 1]);
    desk.undo(moved);
    assert_eq!(counts(&mut desk), [1, 0]);
    let gone = desk.edit(vec![Step::Remove(from)]);
    assert_eq!(counts(&mut desk), [0]);
    desk.undo(gone);
    assert_eq!(counts(&mut desk), [1, 0]);
}

#[test]
fn a_try_shares_what_is_long_and_leaves_the_song_alone() {
    let mut desk = Desk::default();
    let bass = desk.track("Bass");
    let clips = [0.0, 4.0].map(|at| desk.clip(bass, at, 4.0, 4.0, 0.0));
    let [notes, _] = clips.map(|clip| desk.notes(clip, &[(0.0, 1.0, 36, 100)]));
    let before = desk.plan();
    // The same change, made and taken back in the song.
    let higher = desk.set(notes[0], "pitch", 48i64);
    let facts = desk.song.change(higher).unwrap().facts.clone();
    desk.undo(higher);
    desk.plan();
    let mut trying = desk.translator.clone();
    let mut records = desk.song.records().clone();
    records.apply(facts.clone()).unwrap();
    trying.changed(&records, &facts);
    let tried = trying.plan(&records, &desk.performed, &desk.recordings);
    let tried = tried.unwrap();
    let key = |plan: &Plan| plays(plan)[0].notes[0].key;
    assert_eq!((key(&before), key(&tried), key(&desk.plan())), (36, 48, 36));
    assert!(Arc::ptr_eq(
        &plays(&before)[1].notes,
        &plays(&tried)[1].notes
    ));
}

/// Each stretch of a track: where it's from and to in beats, how far into its round it begins, and the keys in that.
fn stretches(plan: &Plan) -> Vec<(f64, Option<f64>, f64, Vec<u8>)> {
    let all = plays(plan).iter();
    let all = all.map(|one| {
        let keys = one.notes.iter().map(|note| note.key).collect();
        let to = one.to.map(Ticks::quarters);
        (one.from.quarters(), to, one.into.quarters(), keys)
    });
    all.collect()
}

/// The next plan, once the engine has taken it.
#[track_caller]
fn taken(desk: &mut Desk) -> Plan {
    let plan = desk.plan();
    Ready::new(desk.plan(), RATE).unwrap_or_else(|no| panic!("{no}"));
    plan
}

/// The clips go on around it, each from where it would be by then.
#[test]
fn what_a_player_gives_a_whole_track_is_heard_in_place_of_all_its_clips_also_where_none_is() {
    let mut desk = Desk::default();
    let track = desk.track("Bass");
    let first = desk.clip(track, 1.0, 5.0, 3.0, 0.0);
    desk.notes(first, &[(0.0, 1.0, 36, 100)]);
    let inside = desk.clip(track, 7.0, 1.0, 1.0, 0.0);
    desk.notes(inside, &[(0.0, 1.0, 37, 100)]);
    let last = desk.clip(track, 18.0, 6.0, 4.0, 0.0);
    desk.notes(last, &[(0.0, 1.0, 38, 100)]);
    let note = |key| Note {
        at: beats(1.0),
        long: beats(1.0),
        key,
        velocity: 90,
    };
    let gives = |desk: &mut Desk, clip| {
        let given = Given {
            clip,
            from: beats(4.0),
            begins: beats(4.0),
            long: beats(16.0),
            notes: [note(60)].into(),
        };
        let by = ByPlayer {
            over: beats(4.0),
            given: Some(given),
        };
        desk.performed.players.insert(track, by);
    };
    gives(&mut desk, None);
    let says = [
        (1.0, Some(4.0), 0.0, vec![36]),
        (4.0, Some(20.0), 0.0, vec![60]),
        (20.0, Some(24.0), 2.0, vec![38]),
    ];
    let all = taken(&mut desk);
    assert_eq!(stretches(&all), says);
    assert!(plays(&all).iter().all(|one| one.counts == Clock::Song));

    // In the place of a launched clip it goes by the running clock, as that does.
    let launched = Plays::Clip {
        clip: first,
        since: beats(2.0),
    };
    desk.performed.tracks.insert(track, launched);
    let says = [
        (2.0, Some(4.0), 0.0, vec![36]),
        (4.0, Some(20.0), 0.0, vec![60]),
        (20.0, None, 0.0, vec![36]),
    ];
    let all = taken(&mut desk);
    assert_eq!(stretches(&all), says);
    assert!(plays(&all).iter().all(|one| one.counts == Clock::Running));

    // A track that somebody stopped is silent.
    desk.performed.tracks.insert(track, Plays::Nothing);
    assert_eq!(stretches(&taken(&mut desk)), []);
}

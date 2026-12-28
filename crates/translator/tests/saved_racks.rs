//! A rack that's saved and put into another song sounds like a copy of it in its own song, sample for sample. The racks are
//! random ones, of all the nodes there are.
use common::{Desk, by};
use song::random::{Dice, allowed, racks};
use song::saving::SavedRack;
use song::{CopyRack, Fact, Id, Kind, Part, Place, Record, Records, Song, Step, Value};
use std::collections::BTreeMap;

mod common;

/// Both notes.
const LONG: usize = 24_000;

/// One or two instruments that go through a few effects, some of them side by side, and controls that move them. The rack has the
/// instruments, the effects or both.
fn a_song(dice: &mut Dice) -> Song {
    let mut desk = Desk::default();
    let track = desk.track("Bass");
    let sound = (0..6_000).map(|i| [(i as f32 / 20.0).sin() * 0.5; 2]);
    let sample = desk.sample("tone.wav", sound.collect(), &[]);
    let kit = desk.node(track, "notes", &[]);
    let [saw, sampler, filter] = ["saw", "sampler", "filter"].map(|is| desk.node(kit, is, &[]));
    desk.entry(sampler, "samples", Some(1.0), &[("sample", sample.into())]);
    desk.cable(saw, filter);
    desk.cable(filter, kit);
    desk.cable(sampler, kit);
    let effects = ["drive", "delay", "compressor", "chorus", "room", "filter"];
    let mut kits = vec![kit];
    if dice.one_in(2) {
        let other = desk.node(track, "notes", &[]);
        let tone = desk.node(other, "tone", &[]);
        desk.cable(tone, other);
        kits.push(other);
    }
    let (mut inside, mut last) = (vec![], kits.clone());
    for _ in 0..dice.whole(1, 2) {
        let beside = (0..dice.whole(1, 2)).map(|_| {
            let effect = desk.node(track, dice.pick(effects).unwrap(), &[]);
            last.iter().for_each(|from| {
                desk.cable(*from, effect);
            });
            effect
        });
        let beside: Vec<Id> = beside.collect();
        inside.extend(&beside);
        last = beside;
    }
    let mute = desk.own(track, Part::Mute);
    last.iter().for_each(|from| {
        desk.cable(*from, mute);
    });
    let knob = desk.node(track, "macro", &[("value", 30.0.into())]);
    let energy = desk.node(Id::SONG, "macro", &[("value", 60.0.into())]);
    match dice.whole(1, 3) {
        1 => {}
        2 => inside.extend(&kits),
        _ => inside = kits,
    }
    if inside.contains(&kit) {
        desk.moves(knob, filter, "cutoff", 24.0);
        desk.moves(energy, filter, "resonance", 40.0);
    }
    let mut draft = desk.song.draft();
    draft.group(&inside, "Growl").unwrap();
    let steps = draft.done().0;
    desk.edit(steps);
    desk.song
}

/// All that's on the final mix or goes there. It's heard with a rack and isn't saved with it.
fn final_mix(records: &Records) -> Vec<(Id, Record)> {
    let on_main = |id: Id| records.track_of(id) == Some(Id::MAIN);
    let is_its = |id: Id, record: &Record| {
        let mut ends = ["from", "to"].iter();
        let is_end = |end: &&str| record.get(end).and_then(Value::id).is_some_and(on_main);
        on_main(id) || ends.any(is_end)
    };
    let all = records.iter().filter(|(id, record)| is_its(*id, record));
    all.map(|(id, record)| (id, record.clone())).collect()
}

/// Whether it's only about what a rack can have, and not about the tempo, which a macro can move too.
fn is_about_devices(facts: &[Fact]) -> bool {
    let kinds = [
        Kind::Rack,
        Kind::Node,
        Kind::Entry,
        Kind::Cable,
        Kind::Sample,
    ];
    facts.iter().all(|fact| {
        let moves_the_tempo = match fact {
            Fact::Set { field, .. } => field.to_string() == "tempo",
            Fact::Made(_, record) | Fact::Gone(_, record) => record.get("tempo").is_some(),
        };
        kinds.contains(&fact.id().kind()) && !moves_the_tempo
    })
}

fn edited(mut song: Song, dice: &mut Dice) -> Song {
    let mut done = 0;
    for _ in 0..200 {
        if done == 6 {
            break;
        }
        let steps = match dice.one_in(3) {
            true => racks(&mut song, dice).map(|(_, steps)| steps),
            false => Some(allowed(&mut song, dice)),
        };
        let mut tried = song.clone();
        if let Ok(Some(change)) = tried.edit(steps.unwrap_or_default(), by())
            && is_about_devices(&tried.change(change).unwrap().facts)
            && final_mix(tried.records()) == final_mix(song.records())
        {
            (song, done) = (tried, done + 1);
        }
    }
    song
}

/// A track with a sound that an effect can be heard on, or with nothing on it. The rack goes last there.
fn a_place(desk: &mut Desk, has_a_source: bool) -> Place {
    let track = desk.track("New");
    if !has_a_source {
        let kit = desk.node(track, "notes", &[]);
        let saw = desk.node(kit, "saw", &[]);
        desk.cable(saw, kit);
        let mute = desk.own(track, Part::Mute);
        desk.cable(kit, mute);
    }
    let clip = desk.clip(track, 0.0, 8.0, 2.0, 0.0);
    desk.notes(clip, &[(0.0, 0.25, 48, 100), (0.5, 0.75, 60, 80)]);
    Place::In(track)
}

/// Uses up ids, so that the next one has at least this number. A node's luck comes from its id, and so does the noise it makes.
fn count_to(song: &mut Song, number: u64) {
    while song.new_id(Kind::Note).number() + 1 < number {}
}

fn next_number(song: &mut Song) -> u64 {
    song.new_id(Kind::Note).number() + 1
}

fn load(desk: &mut Desk) {
    let files = desk.song.records().of(Kind::Sample);
    let file = |(_, sample): (Id, &Record)| sample.get("file")?.text().map(String::from);
    let files: Vec<String> = files.filter_map(file).collect();
    for file in files {
        let sound = (0..6_000).map(|i| [(i as f32 / 20.0).sin() * 0.5; 2]);
        desk.recordings
            .add(&file, common::RATE, sound.collect::<Vec<_>>());
    }
}

/// The copy in its own song, with everything else there taken away, and the saved one in a new song. Nothing if this rack can't be
/// copied, and then it can't be saved either.
fn both(song: Song, rack: Id) -> Option<[Vec<[f32; 2]>; 2]> {
    let mut first = Desk {
        song,
        ..Desk::default()
    };
    let nodes = first.song.records().nodes().clone();
    let (saved, _) = match SavedRack::of(first.song.records(), rack, None) {
        Ok(saved) => saved,
        Err(no) => {
            let name = "Copy".into();
            let place = Place::After(rack);
            let copy = CopyRack { rack, place, name };
            assert_eq!(first.song.draft().copy_rack(copy), Err(no));
            return None;
        }
    };
    let read = SavedRack::read(&saved.written(), &nodes);
    let read = read.unwrap_or_else(|no| panic!("{no:?}\n{}", saved.written()));
    assert_eq!(read, saved);
    let has_a_source = !saved.written().contains(r#""from":"t1""#);
    let others: Vec<Id> = { first.song.records().of(Kind::Track) }
        .map(|(id, _)| id)
        .filter(|id| *id != Id::MAIN)
        .collect();

    let mut second = Desk::default();
    let starts = next_number(&mut first.song);
    count_to(&mut second.song, starts);
    let place = a_place(&mut first, has_a_source);
    let other_place = a_place(&mut second, has_a_source);
    // The saved one makes its samples between its rack and its nodes.
    let samples = saved
        .records()
        .iter()
        .filter(|(id, _)| id.kind() == Kind::Sample);
    for _ in samples {
        first.song.new_id(Kind::Sample);
    }
    let mut draft = first.song.draft();
    let name = "Copy".into();
    let copy = draft.copy_rack(CopyRack { rack, place, name }).unwrap();
    if draft.records().value(copy, "on").is_some() {
        draft.switch_rack(copy, true).unwrap();
    }
    let steps = draft.done().0;
    first.edit(steps);
    first.edit(others.into_iter().map(Step::Remove).collect());
    let mut draft = second.song.draft();
    let new = draft.put_rack(&read, other_place, "Copy").unwrap();
    let steps = draft.done().0;
    second.edit(steps);

    let inside = |desk: &Desk, rack| -> Vec<Id> {
        desk.song.records().naming_of(rack, Kind::Node).collect()
    };
    assert_eq!(
        inside(&first, copy),
        inside(&second, new),
        "or they'd have other luck"
    );
    Some([first, second].map(|mut desk| {
        load(&mut desk);
        desk.hear(0.0, LONG)
    }))
}

#[test]
fn a_saved_rack_sounds_as_a_copy_does() {
    let mut counts = BTreeMap::<&str, u32>::new();
    for seed in 1..=10 {
        let mut dice = Dice::new(seed);
        let made = a_song(&mut dice);
        // Edits soon take a rack apart, so it's tried as it was made too.
        let edited = edited(made.clone(), &mut dice);
        for song in [made, edited] {
            let racks: Vec<Id> = song.records().of(Kind::Rack).map(|(id, _)| id).collect();
            for rack in racks {
                let mut count = |what| *counts.entry(what).or_default() += 1;
                let Some([copied, saved]) = both(song.clone(), rack) else {
                    count("not copied");
                    continue;
                };
                let same = copied.iter().zip(&saved).position(|(a, b)| a != b);
                assert_eq!(
                    same, None,
                    "seed {seed}, {rack}: different from this sample on"
                );
                let (file, _) = SavedRack::of(song.records(), rack, None).unwrap();
                if file.written().matches(r#""to":"t1"}"#).count() > 1 {
                    count("with two ways out");
                }
                count(match copied.iter().any(|at| at[0].abs() > 0.001) {
                    true => "heard",
                    false => "silent",
                });
            }
        }
    }
    println!("{counts:?}");
    assert!(counts["heard"] >= 10, "{counts:?}");
    assert!(counts["with two ways out"] >= 3, "{counts:?}");
}

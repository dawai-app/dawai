//! How long a plan takes for a large song, all of it and after one small edit.
//! `cargo run --release -p translator --example translator_speed`
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use std::time::Instant;
use time::Ticks;
use translator::{Performed, Recordings, Translator};

use nodes as _;

const TRACKS: i64 = 200;
/// Besides the four that every track has.
const NODES: i64 = 6;
const CLIPS: i64 = 5;
const NOTES: i64 = 100;
const POINTS: i64 = 50;

fn main() -> Result<(), String> {
    let mut song = Song::new(translator::nodes());
    let by = || By::new(&Who::new("p1"), 0, 1);
    let mut last = (Id::MAIN, Id::MAIN);
    for n in 0..TRACKS {
        let (track, steps) = song.new_track(&format!("Track {n}"), 1, n as f64);
        song.edit(steps, by()).map_err(|no| no.to_string())?;
        let mute = song.records().own_node(track, Part::Mute);
        let mut to = mute.ok_or("a track has a mute")?;
        let mut steps = vec![];
        let mut make = |song: &mut Song, kind, fields: &[(&'static str, Value)]| {
            let id = song.new_id(kind);
            steps.push(Step::make(id, fields.iter().cloned()));
            id
        };
        for _ in 0..NODES {
            let node = [
                ("in", track.into()),
                ("is", "filter".into()),
                ("name", "Filter".into()),
                ("on", true.into()),
                ("set.cutoff", 500.0.into()),
            ];
            let node = make(&mut song, Kind::Node, &node);
            let joins = [
                ("from", node.into()),
                ("to", to.into()),
                ("into", "sound".into()),
            ];
            make(&mut song, Kind::Cable, &joins);
            to = node;
        }
        let curve = [("node", to.into()), ("setting", "cutoff".into())];
        let curve = make(&mut song, Kind::Curve, &curve);
        for i in 0..POINTS {
            let point = [
                ("in", curve.into()),
                ("at", Ticks(i * 960).into()),
                ("value", (200.0 + i as f64).into()),
                ("then", "line".into()),
            ];
            make(&mut song, Kind::Point, &point);
        }
        for i in 0..CLIPS {
            let long = Ticks(NOTES * 240);
            let clip = [
                ("in", track.into()),
                ("name", "Clip".into()),
                ("loop", long.into()),
                ("from", Ticks(0).into()),
                ("at", Ticks(i * long.0).into()),
                ("for", long.into()),
            ];
            let clip = make(&mut song, Kind::Clip, &clip);
            for j in 0..NOTES {
                let note = [
                    ("in", clip.into()),
                    ("at", Ticks(j * 240).into()),
                    ("len", Ticks(200).into()),
                    ("pitch", (40 + j % 30).into()),
                    ("vel", 100i64.into()),
                ];
                last.0 = make(&mut song, Kind::Note, &note);
            }
        }
        last.1 = to;
        song.edit(steps, by()).map_err(|no| no.to_string())?;
    }
    let nodes = song.records().of(Kind::Node).count();
    let notes = song.records().of(Kind::Note).count();
    println!(
        "{TRACKS} tracks, {nodes} nodes, {notes} notes, {} records",
        song.records().len()
    );

    let (performed, recordings) = (Performed::default(), Recordings::default());
    let time = |what: &str, song: &Song, translator: &mut Translator| {
        let start = Instant::now();
        let plan = translator.plan(song.records(), &performed, &recordings);
        println!("{what}: {:.2} ms", start.elapsed().as_secs_f64() * 1e3);
        plan.map(drop)
    };
    let mut translator = Translator::default();
    for _ in 0..5 {
        time("from nothing", &song, &mut Translator::default())?;
    }
    time("the first", &song, &mut translator)?;
    for i in 0..5 {
        for (what, id, field, to) in [
            ("after a note", last.0, "pitch", Value::Whole(50 + i)),
            (
                "after a knob",
                last.1,
                "set.cutoff",
                (600.0 + i as f64).into(),
            ),
        ] {
            let edit = song.edit(vec![Step::set(id, field, to)], by());
            let change = edit.map_err(|no| no.to_string())?.ok_or("a change")?;
            let facts = &song.change(change).ok_or("it's there")?.facts;
            translator.changed(song.records(), facts);
            time(what, &song, &mut translator)?;
        }
    }
    Ok(())
}

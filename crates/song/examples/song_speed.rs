//! What one edit costs as a song grows. `cargo run --release -p song --example song_speed`
use song::*;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;
use time::Ticks;

/// About as many settings as a large node has.
const SETTINGS: [&str; 12] = [
    "cutoff", "res", "drive", "mix", "attack", "decay", "sustain", "release", "tune", "width",
    "level", "pan",
];

fn nodes() -> Arc<Nodes> {
    let settings = SETTINGS.map(|id| Setting {
        id,
        shown: None,
        holds: Hold::Number {
            low: 0.0,
            high: 20_000.0,
        },
        scale: Scale::Evenly,
        start: Some(1.0.into()),
        unit: "hz",
        fast: false,
        amount: Some(Hold::Number {
            low: -120.0,
            high: 120.0,
        }),
        written: Written::new(|x| format!("{x} Hz")),
        amount_written: Written::new(|x| format!("{x} st")),
    });
    let node = |id, settings| NodeInfo {
        id,
        gives_sound: true,
        inputs: vec!["sound"],
        settings,
        ..NodeInfo::default()
    };
    let mut all = vec![node("made-up", settings.to_vec())];
    all.extend(["in", "mute", "level", "out"].map(|id| node(id, vec![])));
    Arc::new(Nodes::new(all).with_track(TrackNodes {
        arrives: "in",
        mute: "mute",
        level: "level",
        leaves: "out",
    }))
}

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

/// 30 tracks with 10 nodes each besides their own, all in one long line, clips of 50 notes, and 20 curves.
fn big(clips: i64, points: i64) -> Song {
    let mut song = Song::new(nodes());
    let mut steps = vec![];
    let whole = |n: i64| Value::Whole(n);
    let time = |n: i64| Value::Time(Ticks(n));
    let mut last_node = None;
    let mut all_nodes = vec![];
    for t in 0..30 {
        let (track, new) = song.new_track("Track", 1, t as f64);
        steps.extend(new);
        for _ in 0..10 {
            let node = song.new_id(Kind::Node);
            let own = [
                ("in".to_string(), track.into()),
                ("is".to_string(), "made-up".into()),
                ("name".to_string(), "Node".into()),
                ("on".to_string(), true.into()),
            ];
            let set = SETTINGS.map(|s| (format!("set.{s}"), Value::Number(500.0)));
            steps.push(Step::make(node, own.into_iter().chain(set)));
            if let Some(last) = last_node.replace(node) {
                let cable = song.new_id(Kind::Cable);
                let fields = [
                    ("from", Value::Id(last)),
                    ("to", node.into()),
                    ("into", "sound".into()),
                ];
                steps.push(Step::make(cable, fields));
            }
            all_nodes.push(node);
        }
        for c in 0..clips {
            let clip = song.new_id(Kind::Clip);
            let fields = [
                ("in", track.into()),
                ("name", "Clip".into()),
                ("loop", time(30720)),
                ("from", time(0)),
                ("at", time(c * 30720)),
                ("for", time(30720)),
            ];
            steps.push(Step::make(clip, fields));
            for n in 0..50 {
                let note = song.new_id(Kind::Note);
                let fields = [
                    ("in", clip.into()),
                    ("at", time(n * 240)),
                    ("pitch", whole(40 + n % 24)),
                    ("len", time(240)),
                    ("vel", whole(96)),
                ];
                steps.push(Step::make(note, fields));
            }
        }
    }
    for node in &all_nodes[..20] {
        let curve = song.new_id(Kind::Curve);
        let fields = [("node", (*node).into()), ("setting", "cutoff".into())];
        steps.push(Step::make(curve, fields));
        for p in 0..points {
            let point = song.new_id(Kind::Point);
            let fields = [
                ("in", curve.into()),
                ("at", time(p * 960)),
                ("value", Value::Number(500.0)),
                ("then", "line".into()),
            ];
            steps.push(Step::make(point, fields));
        }
    }
    song.edit(steps, by()).unwrap();
    song
}

/// The middle one of many rounds, so that one slow moment doesn't count.
fn time(name: &str, mut work: impl FnMut(i64)) {
    let mut rounds: Vec<f64> = (0..200)
        .map(|round| {
            let start = Instant::now();
            (0..50).for_each(|n| work(round * 50 + n));
            start.elapsed().as_secs_f64() * 1e6 / 50.0
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    println!("  {name:34} {:8.2} µs", rounds[100]);
}

fn main() {
    for (clips, points) in [(4, 86), (46, 143)] {
        let start = Instant::now();
        let mut song = big(clips, points);
        let made = start.elapsed().as_secs_f64() * 1e3;
        println!(
            "{} records, made as one edit in {made:.0} ms",
            song.records().len()
        );
        // Made once more, so that nothing of it is shared.
        let opened = big(clips, points);
        let mut all = [vec![], vec![]];
        for _ in 0..40 {
            let start = Instant::now();
            let mut copy = black_box(song.clone());
            all[0].push(start.elapsed().as_secs_f64() * 1e3);
            let start = Instant::now();
            assert!(copy.goes_on_as(&opened));
            all[1].push(start.elapsed().as_secs_f64() * 1e3);
        }
        for (name, mut rounds) in ["a copy of the song", "goes on as the one that's opened"]
            .into_iter()
            .zip(all)
        {
            rounds.sort_by(f64::total_cmp);
            println!("  {name:34} {:8.2} ms", rounds[20]);
        }
        let middle = |song: &Song, kind| {
            let all: Vec<Id> = song.records().of(kind).map(|(id, _)| id).collect();
            all[all.len() / 2]
        };
        let (node, note) = (middle(&song, Kind::Node), middle(&song, Kind::Note));
        let clip = middle(&song, Kind::Clip);
        time("turn a knob", |n| {
            let to = 100.0 + (n % 7919) as f64;
            let step = Step::set(node, "set.cutoff", to);
            black_box(song.edit(vec![step], by()).unwrap());
        });
        time("move a note", |n| {
            let step = Step::set(note, "at", Ticks(20_000 + n % 7919));
            black_box(song.edit(vec![step], by()).unwrap());
        });
        time("turn a knob, and undo it", |n| {
            let step = Step::set(node, "set.res", 100.5 + (n % 7919) as f64);
            let change = song.edit(vec![step], by()).unwrap().unwrap();
            black_box(song.undo(change, by()).unwrap());
        });
        time("remove a clip of 50, and undo it", |_| {
            let change = song.edit(vec![Step::Remove(clip)], by()).unwrap().unwrap();
            black_box(song.undo(change, by()).unwrap());
        });
        time("move a clip", |n| {
            let step = Step::set(clip, "for", Ticks(20_000 + n % 7919));
            black_box(song.edit(vec![step], by()).unwrap());
        });
        // As bad as it gets: everything comes after the first node, so it's all looked at.
        let nodes = song.records().of(Kind::Node);
        let line = nodes.filter(|(_, record)| record.get("is") == Some(&"made-up".into()));
        let line: Vec<Id> = line.map(|(id, _)| id).take(3).collect();
        // The first two are joined already.
        let (first, third) = (line[0], line[2]);
        time("add a cable, and undo it", |_| {
            let fields = [
                ("from", Value::Id(first)),
                ("to", third.into()),
                ("into", "sound".into()),
            ];
            let cable = song.new_id(Kind::Cable);
            let change = song.edit(vec![Step::make(cable, fields)], by()).unwrap();
            black_box(song.undo(change.unwrap(), by()).unwrap());
        });
        // `edit` puts every edit together in a draft, however small.
        let track = song.records().of(Kind::Track).last().unwrap().0;
        for (name, nodes) in [
            ("a draft that turns a knob", 0),
            ("a draft that adds 50 nodes", 50),
        ] {
            let mut rounds: Vec<f64> = (0..40)
                .map(|round| {
                    let start = Instant::now();
                    let mut draft = song.draft();
                    for _ in 0..nodes {
                        let add = AddNode {
                            place: Place::In(track),
                            is: "made-up".into(),
                            name: "New".into(),
                            box_name: "Box".into(),
                            set: vec![],
                        };
                        draft.add_node(add).unwrap();
                    }
                    let knob = Step::set(node, "set.res", 100.5 + f64::from(round));
                    draft.step(knob).unwrap();
                    black_box(draft.done());
                    start.elapsed().as_secs_f64() * 1e6
                })
                .collect();
            rounds.sort_by(f64::total_cmp);
            println!("  {name:34} {:8.0} µs", rounds[20]);
        }
        let before = song.records().len();
        let mut rounds: Vec<f64> = (0..40)
            .map(|_| {
                let start = Instant::now();
                let mut draft = song.draft();
                let copy = CopyTrack {
                    track,
                    name: "Copy".into(),
                    colour: None,
                };
                draft.copy_track(copy).unwrap();
                black_box(draft.done());
                start.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        rounds.sort_by(f64::total_cmp);
        assert_eq!(song.records().len(), before, "a draft changes nothing");
        let with = |id: &Id| song.records().track_of(*id) == Some(track);
        let on_it = song.records().iter().filter(|(id, _)| with(id)).count();
        let name = format!("a draft that copies {on_it} records");
        println!("  {name:34} {:8.0} µs", rounds[20]);
        // Every note of the first clips, 1,000 in all.
        let notes: Vec<Id> = song.records().of(Kind::Note).map(|(id, _)| id).collect();
        let mut rounds: Vec<f64> = (0..100)
            .map(|round| {
                let set = |id: &Id| Step::set(*id, "vel", Value::Whole(1 + round % 127));
                let steps = notes[..1000].iter().map(set).collect();
                let start = Instant::now();
                black_box(song.edit(steps, by()).unwrap());
                start.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        rounds.sort_by(f64::total_cmp);
        println!(
            "  {:34} {:8.2} µs",
            "change 1,000 notes in one edit", rounds[50]
        );
        // Ten thousand small edits that belong together, as a long drag makes.
        for n in 0..10_000 {
            let step = Step::set(note, "len", Ticks(100 + n % 7919));
            song.edit_group("drag", vec![step], by()).unwrap();
        }
        let last = song.since(0).next_back().unwrap().number;
        let start = Instant::now();
        song.undo(last, by()).unwrap();
        println!(
            "  {:34} {:8.0} µs",
            "undo a group of 10,000",
            start.elapsed().as_secs_f64() * 1e6
        );
        time("ask who last changed a field", |_| {
            black_box(song.last_changed(black_box(note), "at"));
        });
        let start = Instant::now();
        song.records().check().unwrap();
        println!(
            "  {:34} {:8.0} µs",
            "check all of it",
            start.elapsed().as_secs_f64() * 1e6
        );
    }
}

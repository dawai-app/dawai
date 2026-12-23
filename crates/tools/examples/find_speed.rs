//! How long `find` keeps everyone waiting, in a song with 1,000 samples:
//! `cargo run --release -p tools --example find_speed`
use nodes as _;
use serde_json::{Value, json};
use song::{Kind, Nodes, Song, Step};
use stage::{Ask, Stage};
use std::sync::Arc;
use std::time::{Duration, Instant};

const TIMES: usize = 200;

fn main() {
    let mut stage = Stage::new(Song::new(Arc::new(Nodes::default())), 48_000.0);
    let steps = stage.make_steps(|song| {
        let all = (0..1_000).map(|n| {
            let fields = [
                ("name", format!("Dusty snare take {n}").as_str().into()),
                ("file", format!("{n}.wav").as_str().into()),
                ("rate", 48_000i64.into()),
                ("frames", 96_000i64.into()),
                ("channels", 2i64.into()),
            ];
            Step::make(song.new_id(Kind::Sample), fields)
        });
        all.collect()
    });
    let by = song::By::new(&song::Who::new("Robin"), 0, 1);
    stage.edit(steps, Ask::person(by)).unwrap();
    // The most that's taken: 50 searches of 200 characters, with as many words as fit, that find nothing or everything.
    let long = |n: usize| {
        let words = (0..50).map(|m| format!("{:03}", (n * 50 + m) % 1_000));
        words.collect::<Vec<_>>().join(" ")
    };
    let most: Vec<String> = (0..50).map(|n| long(n)[..199].into()).collect();
    for (what, fields) in [
        (
            "one search that finds every sample",
            json!({"for": ["snare"]}),
        ),
        (
            "one search in four words",
            json!({"for": ["a dusty snare for vibrato"]}),
        ),
        ("one exact name", json!({"for": ["saw"]})),
        ("everything", json!({})),
        ("the largest call", json!({"for": most})),
    ] {
        let mut took: Vec<Duration> = (0..TIMES).map(|_| time(&stage, &fields)).collect();
        took.sort();
        let (middle, worst) = (took[TIMES / 2], took[TIMES - 1]);
        println!("{what}: {middle:.2?}, at worst {worst:.2?}");
    }
}

fn time(stage: &Stage, fields: &Value) -> Duration {
    let begins = Instant::now();
    let said = tools::find(stage.song().records(), fields.as_object().unwrap());
    let took = begins.elapsed();
    assert!(said.is_ok());
    took
}

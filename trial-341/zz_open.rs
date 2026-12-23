//! How long it takes to save and open a big song: `cargo run --release -p song --example saving -- <a new folder>`
//! It has about 70,000 records and 20,000 changes. The folder is made, and left for you to look at.
use song::saving::{Opened, make, open};
use song::*;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use time::Ticks;

fn timed<T>(what: &str, work: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let done = work();
    println!("{:8.1} ms  {what}", start.elapsed().as_secs_f64() * 1e3);
    done
}

fn main() {
    let folder = std::env::args_os().nth(1).expect("give a new folder");
    let big = std::env::args().nth(2).unwrap();
    let nodes = || Arc::new(Nodes::new(vec![]));
    let by = || By::new(&Who::new("p1"), 0, 1);
    let counts: Vec<usize> = std::env::args().skip(4).map(|a| a.parse().unwrap()).collect();
    let how_many: i64 = std::env::args().nth(3).unwrap().parse().unwrap();
    for count in counts {
        let folder = Path::new(&folder).join(format!("{big}-{how_many}-{count}"));
        let Opened { mut song, mut saver, .. } = make(&folder, nodes()).unwrap();
        let mut steps = vec![];
        let mut notes = vec![];
        let (track, more) = song.new_track("Track", 1, 0.0);
        steps.extend(more);
        for n in 0..how_many {
            let clip = song.new_id(Kind::Clip);
            steps.push(Step::make(clip, [
                ("in", track.into()), ("name", "Clip".into()), ("loop", Ticks(15_360).into()),
                ("from", Ticks(0).into()), ("at", Ticks(n * 15_360).into()), ("for", Ticks(15_360).into()),
            ]));
            for n in 0..50i64 {
                let note = song.new_id(Kind::Note);
                steps.push(Step::make(note, [
                    ("in", clip.into()), ("at", Ticks(n * 240).into()), ("pitch", (40 + n % 12).into()),
                    ("len", Ticks(200).into()), ("vel", 96i64.into()),
                ]));
                notes.push(note);
            }
        }
        song.edit(steps, by()).unwrap();
        for n in 0..count {
            let step = match big == "text" {
                true => Step::set(Id::SONG, "name", format!("{n}{}", "x".repeat(150))),
                false => Step::set(notes[n * 7919 % notes.len()], "vel", Value::Whole(1 + n as i64 % 95)),
            };
            song.edit(vec![step], by()).unwrap();
        }
        saver.save(&song);
        saver.wait();
        let records = song.records().len();
        saver.close(&song).unwrap();
        let mut best = f64::MAX;
        for _ in 0..5 {
            let start = Instant::now();
            let opened = open(&folder, nodes()).unwrap();
            best = best.min(start.elapsed().as_secs_f64() * 1e3);
            assert!(opened.song.records().len() == records);
            opened.saver.close(&opened.song).unwrap();
        }
        let size = |name: &str| folder.join(name).metadata().unwrap().len() as f64 / 1e6;
        println!("{records:6} records {count:6} changes: open {best:7.1} ms, song {:.2} MB, history {:.2} MB", size("song.jsonl"), size("history.jsonl"));
    }
}

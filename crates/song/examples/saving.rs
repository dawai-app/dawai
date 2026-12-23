//! How long it takes to save and open a big song: `cargo run --release -p song --example saving -- <a new folder>`
//! It has about 70,000 records and 20,000 changes. The folder is made, and left for you to look at. It takes about 520 MB.
use song::saving::{Ending, Opened, make, open};
use song::*;
use std::io::Read;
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
    let folder = Path::new(&folder);
    let nodes = || Arc::new(Nodes::new(vec![]));
    let by = || By::new(&Who::new("p1"), 0, 1);
    let Opened {
        mut song,
        mut people,
        samples,
        mut saver,
        ..
    } = make(folder, nodes()).unwrap();
    people.person(&by().who, "Anna").unwrap();
    let mut steps = vec![];
    let mut notes = vec![];
    for n in 0..30 {
        let (track, more) = song.new_track("Track", 1, f64::from(n));
        steps.extend(more);
        for n in 0..46i64 {
            let clip = song.new_id(Kind::Clip);
            let fields = [
                ("in", track.into()),
                ("name", "Clip".into()),
                ("loop", Ticks(15_360).into()),
                ("from", Ticks(0).into()),
                ("at", Ticks(n * 15_360).into()),
                ("for", Ticks(15_360).into()),
            ];
            steps.push(Step::make(clip, fields));
            for n in 0..50i64 {
                let note = song.new_id(Kind::Note);
                let fields = [
                    ("in", clip.into()),
                    ("at", Ticks(n * 240).into()),
                    ("pitch", (40 + n % 12).into()),
                    ("len", Ticks(200).into()),
                    ("vel", 96i64.into()),
                ];
                steps.push(Step::make(note, fields));
                notes.push(note);
            }
        }
    }
    song.edit(steps, by()).unwrap();
    println!("{} records", song.records().len());
    timed("hand over the change that made them", || {
        saver.save(&song, &people)
    });
    timed("get it on disk", || saver.wait());
    for n in 0..20_000 {
        let note = notes[n * 7919 % notes.len()];
        let step = Step::set(note, "vel", Value::Whole(1 + n as i64 % 95));
        song.edit(vec![step], by()).unwrap();
    }
    timed("hand over 20,000 changes", || saver.save(&song, &people));
    timed("get them on disk", || saver.wait());
    let long = std::io::repeat(7).take(500_000_000);
    let file = timed("put a recording of 500 MB in", || {
        samples.add(long, Ending::Wav).unwrap()
    });
    timed("find it, and see that it's whole", || {
        samples.find(&file).unwrap()
    });
    let step = Step::set(notes[0], "vel", 127i64);
    song.edit(vec![step], by()).unwrap();
    timed("hand over one change", || saver.save(&song, &people));
    timed("get it on disk", || saver.wait());
    timed("write the song, and close it", || {
        saver.close(&song, &people).unwrap()
    });
    let opened = timed("open it", || open(folder, nodes()).unwrap());
    assert!(opened.song.records() == song.records());
    assert!(opened.song.since(0).eq(song.since(0)));
    for name in ["song.jsonl", "history.jsonl"] {
        let size = folder.join(name).metadata().unwrap().len();
        println!("{:8.1} MB  {name}", size as f64 / 1e6);
    }
}

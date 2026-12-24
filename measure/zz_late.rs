//! How late plans are at worst, by the real clock, on a pretend device that asks for 512 samples at a time.
#![allow(dead_code)]
use common::Pretend;
use dawai::{FIRST, Moves, OpenSong, Owner, first_song};
use mac::{Out, Speakers};
use song::{By, Kind, Song, Step, Who};
use stage::{Ask, When};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
#[path = "../../mac/tests/common/mod.rs"]
mod common;
#[path = "/tmp/edit_speed_pub.rs"]
mod big;

fn runs(what: &str, song: &Song) {
    let out = Out { db: 0.0, rises: Duration::ZERO, eases: Duration::ZERO, muted: false };
    for scene in ["nothing", "a knob dragged", "agents' edits for the next bar", "the largest edit"] {
        let device = Pretend::with(1, 48_000);
        device.world().settles = true;
        let moves = Moves::Speakers(Speakers::open(device.clone(), out).unwrap());
        let mine = song.clone();
        let owner = Owner::start(dawai::windows("run".into()), move || OpenSong::new(mine, moves)).unwrap();
        let (stop, slow) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        let (s, w, d) = (stop.clone(), slow.clone(), device.clone());
        let asks = std::thread::spawn(move || {
            let began = Instant::now();
            for i in 1u32.. {
                if s.load(Relaxed) { break; }
                d.ask(512, 2);
                let due = Duration::from_secs_f64(f64::from(i) * 512.0 / 48_000.0);
                match due.checked_sub(began.elapsed()) {
                    Some(left) => std::thread::sleep(left),
                    None => { w.fetch_max((began.elapsed() - due).as_micros() as u64, Relaxed); }
                }
            }
        });
        std::thread::sleep(Duration::from_millis(700));
        owner.ask(OpenSong::play_aloud).unwrap().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        let filters: Vec<_> = (song.records().of(Kind::Node))
            .filter(|(_, n)| n.get("is") == Some(&"filter".into())).map(|(id, _)| id).collect();
        let whole = big::largest(song, 1_000);
        let began = Instant::now();
        let mut held = 0.0f64;
        let mut n = 0usize;
        while began.elapsed() < Duration::from_secs(6) {
            let (every, id) = match scene {
                "nothing" => (500, None),
                "a knob dragged" => (33, Some(filters[0])),
                "the largest edit" => (1_500, None),
                _ => (100, Some(filters[n % filters.len()])),
            };
            let started = Instant::now();
            if scene == "the largest edit" {
                let whole = whole.clone();
                owner.ask(move |open| big::asks(open, tools::edit, serde_json::json!({"steps": whole})).map(drop)).unwrap().unwrap_or_else(|no| println!("refused: {no}"));
            } else if let Some(id) = id {
                let by = By::new(&Who::new(if every == 33 { "p1" } else { "a1" }), 0, 1);
                let ask = if every == 33 { Ask::person(by) } else { Ask::agent(by).at(When::Bar) };
                let step = Step::set(id, "set.cutoff", 500.0 + (n % 50) as f64);
                owner.ask(move |open| open.edit(vec![step], ask).map(drop).map_err(|no| no.to_string())).unwrap().unwrap();
            }
            held = held.max(started.elapsed().as_secs_f64() * 1e3);
            n += 1;
            std::thread::sleep(Duration::from_millis(every).saturating_sub(started.elapsed()));
        }
        let late = owner.ask(|open| open.how_are_you()).unwrap();
        println!("{what}, {scene}: {n} times, longest answer {held:.1} ms, {:?}, refused {:?}, the device waited at most {} us", late.late, late.refused, slow.load(Relaxed));
        stop.store(true, Relaxed);
        asks.join().unwrap();
        owner.stop().unwrap();
    }
}

#[test]
fn how_late() {
    let mut first = Song::new(translator::nodes());
    first_song(&mut first, FIRST).unwrap();
    runs("First song", &first);
    runs("200 tracks", &big::large(200).unwrap());
}

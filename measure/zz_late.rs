//! How late plans are at worst, by the real clock, on a pretend device that asks for 512 samples at a time. #625.
#![allow(dead_code)]
use common::Pretend;
use dawai::{FIRST, Moves, OpenSong, Owner, first_song};
use mac::{Out, Speakers};
use song::{By, Kind, Song, Step, Who};
use stage::{Ask, When};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};
#[path = "/tmp/edit_speed_pub.rs"]
mod big;
#[path = "../../mac/tests/common/mod.rs"]
mod common;

const SCENES: [&str; 6] = [
    "nothing",
    "a knob dragged",
    "agents' edits for the next bar",
    "the largest edit",
    LOOKS,
    HELD_UP,
];
const LOOKS: &str = "an agent looks again and again";
/// To see that lateness is noticed at all.
const HELD_UP: &str = "on purpose: the song's thread held up for 100 ms";

fn ms(micros: &AtomicU64) -> f64 {
    micros.load(Relaxed) as f64 / 1_000.0
}

fn runs(what: &str, song: &Song) {
    let out = Out {
        db: 0.0,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: false,
    };
    for scene in SCENES {
        // ONLY=look runs the scenes with that in their name, and ONLY=200 that song.
        let only = std::env::var("ONLY").unwrap_or_default();
        if !format!("{what}, {scene}").contains(&only) {
            continue;
        }
        if scene == HELD_UP && what != "First song" {
            continue;
        }
        let device = Pretend::with(1, 48_000);
        device.world().settles = true;
        let moves = Moves::Speakers(Speakers::open(device.clone(), out).unwrap());
        let mine = song.clone();
        let windows = dawai::windows("run".into());
        let owner = Owner::start(windows, move || OpenSong::new(mine, moves)).unwrap();
        let stop = AtomicBool::new(false);
        let (waited, busy) = (AtomicU64::new(0), AtomicU64::new(0));
        let measures = AtomicBool::new(false);
        let long = std::sync::Mutex::new(vec![]);
        let opened = Instant::now();
        std::thread::scope(|scope| {
            // The device. It never waits for the song's thread, only for the sound itself.
            scope.spawn(|| {
                let began = Instant::now();
                for i in 1u32.. {
                    if stop.load(Relaxed) {
                        break;
                    }
                    device.ask(512, 2);
                    let due = Duration::from_secs_f64(f64::from(i) * 512.0 / 48_000.0);
                    match due.checked_sub(began.elapsed()) {
                        Some(left) => std::thread::sleep(left),
                        None => {
                            let by = began.elapsed() - due;
                            waited.fetch_max(by.as_micros() as u64, Relaxed);
                        }
                    }
                }
            });
            // How long the song's thread is busy at a stretch: whoever asks for nothing waits that long.
            scope.spawn(|| {
                while !stop.load(Relaxed) {
                    let began = Instant::now();
                    owner.ask(|_| ()).unwrap();
                    let took = began.elapsed().as_millis();
                    if took >= 20 {
                        long.lock()
                            .unwrap()
                            .push((opened.elapsed().as_millis(), took));
                    }
                    if measures.load(Relaxed) {
                        busy.fetch_max(began.elapsed().as_micros() as u64, Relaxed);
                    }
                    std::thread::sleep(Duration::from_millis(3));
                }
            });
            std::thread::sleep(Duration::from_millis(700));
            owner.ask(OpenSong::play_aloud).unwrap().unwrap();
            std::thread::sleep(Duration::from_millis(500));
            measures.store(true, Relaxed);
            let nodes = song.records().of(Kind::Node);
            let filters = nodes.filter(|(_, n)| n.get("is") == Some(&"filter".into()));
            let filters: Vec<_> = filters.map(|(id, _)| id).collect();
            let whole = big::largest(song, 2_500);
            owner
                .ask(|open| big::asks(open, tools::look, serde_json::json!({})))
                .unwrap()
                .unwrap();
            let began = Instant::now();
            let (mut held, mut n, mut looked, mut newest) = (0.0f64, 0usize, 0.0f64, 0);
            while began.elapsed() < Duration::from_secs(5) {
                let every = match scene {
                    "nothing" => 500,
                    "a knob dragged" => 33,
                    HELD_UP | LOOKS => 120,
                    "the largest edit" => 400,
                    _ => 100,
                };
                let started = Instant::now();
                if scene == LOOKS {
                    let look =
                        |open: &mut OpenSong| big::asks(open, tools::look, serde_json::json!({}));
                    looked = looked.max(owner.ask(look).unwrap().unwrap());
                }
                if scene == HELD_UP {
                    owner
                        .ask(|_| std::thread::sleep(Duration::from_millis(100)))
                        .unwrap();
                }
                if scene == "the largest edit" && n % 2 == 0 {
                    let steps = serde_json::json!({ "steps": whole.clone(), "when": "now" });
                    let went = owner.ask(move |open| {
                        big::asks(open, tools::edit, steps)?;
                        Ok::<_, String>(open.stage().song().since(0).next_back().unwrap().number)
                    });
                    newest = went.unwrap().unwrap();
                } else if scene == "the largest edit" {
                    // So that the next one is the same.
                    let went = owner.ask(move |open| {
                        let ask = Ask::agent(By::new(&Who::new("a1"), 0, 1));
                        open.undo(newest, ask)
                            .map(drop)
                            .map_err(|no| no.to_string())
                    });
                    went.unwrap().unwrap();
                }
                if scene != "nothing" {
                    let is_person = scene == "a knob dragged";
                    let by = By::new(&Who::new(if is_person { "p1" } else { "a1" }), 0, 1);
                    let (ask, id) = match is_person {
                        true => (Ask::person(by), filters[0]),
                        false => (Ask::agent(by).at(When::Bar), filters[n % filters.len()]),
                    };
                    let step = Step::set(id, "set.cutoff", 500.0 + (n % 50) as f64);
                    let went = owner.ask(move |open| {
                        open.edit(vec![step], ask)
                            .map(drop)
                            .map_err(|no| no.to_string())
                    });
                    went.unwrap().unwrap();
                }
                held = held.max(started.elapsed().as_secs_f64() * 1e3);
                n += 1;
                std::thread::sleep(Duration::from_millis(every).saturating_sub(started.elapsed()));
            }
            let (plays, at) = owner
                .ask(|open| (open.stage().is_playing(), open.stage().now().song))
                .unwrap();
            assert!(plays);
            println!(
                "  It played to tick {}. Busy for 20 ms or more, when and for how long: {:?}",
                at.0,
                long.lock().unwrap()
            );
            let health = owner.ask(|open| open.how_are_you()).unwrap();
            println!(
                "{what}, {scene}: {n} times. Longest look {looked:.1} ms, longest answer {held:.1} ms, the song's thread busy at most {:.1} ms at a stretch. {:?}. \
                 Refused {:?}. The sound came {:.1} ms after its time at most.",
                ms(&busy),
                health.late,
                health.refused,
                ms(&waited),
            );
            stop.store(true, Relaxed);
        });
        owner.stop().unwrap();
    }
}

#[test]
fn how_late() {
    let mut first = Song::new(translator::nodes());
    first_song(&mut first, FIRST).unwrap();
    runs("First song", &first);
    runs("100 tracks", &big::large(100).unwrap());
    runs("200 tracks", &big::large(200).unwrap());
}

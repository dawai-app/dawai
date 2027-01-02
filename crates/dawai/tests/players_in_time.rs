//! Players beside a device that plays by the real clock, where one that's stuck really costs time. In other tests an answer is
//! always there before the song goes on.
use common::Pretend;
use dawai::{Moves, OpenSong, test_song};
use players::{Ask as ToRun, Helper, Stopped, To};
use song::{By, Id, Kind, Song, Step, Value, Who};
use speakers::{Out, Speakers};
use stage::{Act, Ask, Ended, LoopPlays, PlayerIs, When};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};
use time::Ticks;

#[path = "../../speakers/tests/common/mod.rs"]
mod common;

const RATE: u32 = 48_000;
/// The clips go round every second.
const ROUND: i64 = 2 * 960;
const SAME: &str = "function loop({notes}) { return notes }";
const STUCK: &str = "function loop({n, notes}) { while (n > 2); return notes }";

fn by() -> By {
    By::new(&Who::new("a1"), 0, 1)
}

/// For each of these a track, with a clip and a player on it.
fn a_song(codes: &[&str]) -> (Song, Vec<Id>) {
    let mut song = test_song(1).unwrap();
    let tempo = song.records().of(Kind::Tempo).next().unwrap().0;
    let mut steps = vec![Step::set(tempo, "bpm", 120.0)];
    let mut players = vec![];
    for (n, code) in codes.iter().enumerate() {
        let (track, made) = song.new_track(&format!("Track {n}"), 1, 10.0 + n as f64);
        steps.extend(made);
        let (clip, player) = (song.new_id(Kind::Clip), song.new_id(Kind::Player));
        let time = |ticks| Value::Time(Ticks(ticks));
        let of_clip: [(&str, Value); 6] = [
            ("in", track.into()),
            ("name", "Clip".into()),
            ("loop", time(ROUND)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(60 * ROUND)),
        ];
        let of_player: [(&str, Value); 5] = [
            ("name", format!("Player {n}").as_str().into()),
            ("on", clip.into()),
            ("code", (*code).into()),
            ("seed", 1i64.into()),
            ("by", "Agent".into()),
        ];
        steps.push(Step::make(clip, of_clip));
        steps.push(Step::make(player, of_player));
        players.push(player);
    }
    song.edit(steps, by()).unwrap();
    (song, players)
}

/// Starts these, in this order.
fn open(song: Song, players: &[Id]) -> (Pretend, OpenSong) {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let out = Out {
        db: 0.0,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: false,
    };
    let speakers = Speakers::open(device.clone(), out).unwrap();
    let helper = Helper {
        program: env!("CARGO_BIN_EXE_dawai").into(),
        words: vec!["run-players".into()],
    };
    let mut open = OpenSong::new(song, Moves::Speakers(speakers)).runs_players_by(helper);
    for _ in 0..5 {
        device.ask(4_800, 2);
    }
    open.play().unwrap();
    let acts = players
        .iter()
        .map(|player| Act::StartPlayer { player: *player });
    let ask = Ask::agent(by()).at(When::Now);
    open.cue("start", acts.collect(), ask).unwrap();
    (device, open)
}

/// Plays for so long by the real clock, and looks a hundred times a second.
fn plays(device: &Pretend, open: &mut OpenSong, seconds: f64, mut looks: impl FnMut(&OpenSong)) {
    let began = Instant::now();
    let mut asked = 0;
    while began.elapsed().as_secs_f64() < seconds {
        let due = (began.elapsed().as_secs_f64() * f64::from(RATE)) as usize;
        while asked < due {
            device.ask_if_open(480, 2);
            asked += 480;
        }
        open.wake();
        looks(open);
        thread::sleep(Duration::from_millis(5));
    }
}

/// Keeps every processor busy until it's dropped, also by a test that fails.
struct Busy(std::sync::Arc<AtomicBool>);

impl Busy {
    fn new() -> Busy {
        let is_over = std::sync::Arc::new(AtomicBool::new(false));
        for _ in 0..thread::available_parallelism().map_or(4, usize::from) {
            let is_over = is_over.clone();
            thread::spawn(move || {
                while !is_over.load(Ordering::Relaxed) {
                    std::hint::spin_loop();
                }
            });
        }
        Busy(is_over)
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[test]
#[ignore = "./check full runs it"]
fn a_stuck_one_goes_and_two_good_ones_stay_on_a_busy_computer_in_full() {
    let (song, players) = a_song(&[STUCK, SAME, SAME]);
    let (device, mut open) = open(song, &players);
    let busy = Busy::new();
    plays(&device, &mut open, 12.0, |_| {});
    drop(busy);
    let stuck = open.stage().player(players[0]);
    let PlayerIs::Ended { how, at } = &stuck else {
        panic!("{stuck:?}")
    };
    assert!(matches!(how, Ended::Late | Ended::OutOfTime), "{how:?}");
    // Its third, fourth and fifth loop, and what it takes to stop the last.
    assert!(at.running.0 < 7 * ROUND, "{at:?}");
    for player in &players[1..] {
        let is = open.stage().player(*player);
        let PlayerIs::Running {
            in_loop: Some(one), ..
        } = &is
        else {
            panic!("{is:?}")
        };
        assert!(one.n > 10, "{one:?}");
    }
}

/// An agent can try code that never ends as often as it likes.
#[test]
#[ignore = "./check full runs it"]
fn a_stuck_try_never_holds_up_what_plays_in_full() {
    let (song, players) = a_song(&[SAME]);
    let (device, mut open) = open(song, &players);
    plays(&device, &mut open, 1.5, |_| {});
    let (tell, told) = channel();
    // Together they take longer than a loop is asked for ahead.
    for _ in 0..12 {
        let tell = tell.clone();
        let never_ends = ToRun {
            to: To::Clip(vec![]),
            code: "function loop() { [].reverse.call({length: 2**53-1}) }".into(),
            seed: 1,
            n: 1,
            bar: 1,
            beats: 4.0,
            key: "C".into(),
            tracks: Default::default(),
        };
        let tells = Box::new(move |went| tell.send(went).unwrap());
        tools::Dawai::tries_players(&mut open, vec![never_ends; 2], tells).unwrap();
    }
    let player = players[0];
    plays(&device, &mut open, 4.0, |open| {
        let is = open.stage().player(player);
        let PlayerIs::Running {
            in_loop: Some(one), ..
        } = &is
        else {
            panic!("{is:?}")
        };
        assert!(matches!(one.plays, LoopPlays::Given(_)), "{one:?}");
    });
    let went: Vec<_> = told.try_iter().flatten().collect();
    // How many of them are through by now depends on how busy the computer is.
    assert!(!went.is_empty());
    let all_stuck = went
        .iter()
        .all(|went| matches!(went, Err(Stopped::OutOfTime { .. })));
    assert!(all_stuck, "{went:?}");
}

//! Random edits to random songs, with every node there is. Whatever anyone does to a song, it can be translated and
//! played, and what's kept from before never shows: the plan is the one that a new translator makes.
//!
//! `TRANSLATOR_SESSIONS=20000` for more of them, `TRANSLATOR_SEED=123` to start from one that failed.
use common::{Desk, RATE, by, told};
use engine::{Ready, Start, render};
use song::random::{Dice, allowed, proposed};
use song::{Fact, Id, Kind, Part, Song, Value};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use time::Ticks;
use translator::{Performed, Plays, Recordings, Translator};

mod common;

/// What happened, to be sure the sessions really did everything.
type Counts = BTreeMap<&'static str, u64>;

/// Enough to have tried everything, whichever seed they start from. With fewer, that's luck, so it isn't asked.
const FULL: u64 = 200;

#[test]
fn every_song_can_be_played_and_nothing_old_is_left_in_it() {
    sessions(40);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn every_song_can_be_played_and_nothing_old_is_left_in_it_in_full() {
    sessions(FULL);
}

fn sessions(usual: u64) {
    let from_outside = |name, usual| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse::<u64>().expect("a number"))
    };
    let first = from_outside("TRANSLATOR_SEED", 1);
    let end = first + from_outside("TRANSLATOR_SESSIONS", usual);
    let (next, total) = (AtomicU64::new(first), Mutex::new(Counts::new()));
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(3));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut counts = Counts::new();
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= end {
                        break;
                    }
                    let run = AssertUnwindSafe(|| Session::new(seed).run(&mut counts));
                    if catch_unwind(run).is_err() {
                        next.store(end, Ordering::Relaxed); // the others can stop
                        panic!("run it again with: TRANSLATOR_SEED={seed} TRANSLATOR_SESSIONS=1 cargo test -p translator --test sessions");
                    }
                }
                let mut total = total.lock().unwrap();
                for (what, n) in counts {
                    *total.entry(what).or_default() += n;
                }
            });
        }
    });
    let total = total.into_inner().unwrap();
    for (what, n) in &total {
        println!("{n:10}  {what}");
    }
    if end - first >= FULL {
        for what in [
            "undone",
            "something came back",
            "several changes told at once",
            "played",
            "with sound in it",
            "a clip of the grid",
            "a curve in a clip that plays",
            "something leaves before a mute",
            "a slice",
            "a recording that isn't loaded",
            "a box with something in it",
        ] {
            assert!(total.contains_key(what), "no session had: {what}");
        }
    }
}

/// By chance alone it takes long before anything can be heard. So half of them begin with two tracks that can be: one is
/// moved by a curve and a macro, and ducked by the other.
fn something_to_hear() -> Song {
    let mut desk = Desk::default();
    let made = [0.0, 0.5].map(|at| {
        let track = desk.track("Saw");
        let kit = desk.node(track, "notes", &[]);
        let [saw, filter] = ["saw", "filter"].map(|is| desk.node(kit, is, &[]));
        desk.cable(saw, filter);
        desk.cable(filter, kit);
        let duck = desk.node(track, "compressor", &[]);
        desk.cable(kit, duck);
        let mute = desk.own(track, Part::Mute);
        desk.cable(duck, mute);
        let clip = desk.clip(track, 0.0, 16.0, 4.0, 0.0);
        desk.notes(clip, &[(at, 1.0, 50, 100), (at + 2.0, 1.0, 57, 80)]);
        let points = [(0.0, 300.0, "line"), (3.0, 3000.0, "hold")];
        desk.curve(Some(clip), filter, "cutoff", &points);
        let knob = desk.node(Id::SONG, "macro", &[("value", 30.0.into())]);
        desk.moves(knob, filter, "resonance", 40.0);
        (track, duck)
    });
    desk.join(made[0].0, "raw", made[1].1, "trigger", None);
    desk.song
}

struct Session {
    dice: Dice,
    song: Song,
    translator: Translator,
    performed: Performed,
    recordings: Recordings,
    /// What was done to the song since the translator was last told.
    untold: Vec<Fact>,
    done: Vec<u64>,
}

impl Session {
    fn new(seed: u64) -> Session {
        Session {
            // Seeds one apart would otherwise share most of their numbers.
            dice: Dice::new(seed.wrapping_mul(0xd1342543de82ef95)),
            song: if seed.is_multiple_of(2) {
                something_to_hear()
            } else {
                Song::new(translator::nodes())
            },
            translator: Translator::default(),
            performed: Performed::default(),
            recordings: Recordings::default(),
            untold: vec![],
            done: vec![],
        }
    }

    fn run(mut self, counts: &mut Counts) {
        for turn in 0..100 {
            let mut count = |what| *counts.entry(what).or_default() += 1;
            match self.dice.whole(1, 20) {
                1..=4 if !self.done.is_empty() => {
                    let last = self.done.len() as i64 - 1;
                    let n = self.dice.whole((last - 6).max(0), last) as usize;
                    if let Ok(undo) = self.song.undo(self.done[n], by()) {
                        count("undone");
                        self.note(undo);
                        if (self.untold.iter()).any(|f| matches!(f, Fact::Made(..))) {
                            count("something came back");
                        }
                    }
                }
                5 | 6 => self.play_something_else(),
                7 | 8 => self.load_something(),
                9 | 10 => {
                    let steps = proposed(&mut self.song, &mut self.dice);
                    if let Ok(Some(change)) = self.song.edit(steps, by()) {
                        self.note(change);
                    }
                }
                _ => {
                    let steps = allowed(&mut self.song, &mut self.dice);
                    if let Some(change) = self.song.edit(steps, by()).unwrap() {
                        self.note(change);
                    }
                }
            }
            // The translator can be told of several changes at once.
            if self.dice.one_in(4) {
                count("several changes told at once");
                continue;
            }
            let facts = std::mem::take(&mut self.untold);
            self.translator.changed(self.song.records(), &facts);
            self.compare();
            if turn % 10 == 9 {
                self.play(&mut count);
            }
        }
    }

    fn note(&mut self, change: u64) {
        self.done.push(change);
        let facts = &self.song.change(change).unwrap().facts;
        self.untold.extend(facts.iter().cloned());
    }

    fn compare(&mut self) {
        let records = self.song.records();
        let told = |translator: &mut Translator| {
            let plan = translator.plan(records, &self.performed, &self.recordings);
            told(&plan.unwrap())
        };
        let mut new = Translator::default();
        assert_eq!(told(&mut self.translator), told(&mut new));
    }

    fn play_something_else(&mut self) {
        let records = self.song.records();
        let tracks = records.of(Kind::Track).map(|(id, _)| id);
        let Some(track) = self.dice.pick(tracks) else {
            return;
        };
        // Its own clips, from the grid or not, and now and then one of another track.
        let clips: Vec<Id> = if self.dice.one_in(8) {
            records.of(Kind::Clip).map(|(id, _)| id).collect()
        } else {
            records.naming_of(track, Kind::Clip).collect()
        };
        let plays = match (self.dice.whole(1, 6), self.dice.pick(clips)) {
            (1, _) => Plays::Nothing,
            (2, _) | (_, None) => Plays::Timeline,
            (_, Some(clip)) => {
                let since = Ticks(self.dice.whole(0, 20_000));
                Plays::Clip { clip, since }
            }
        };
        self.performed.tracks.insert(track, plays);
    }

    /// Loads or forgets a file. What's in it needn't be as long as the song says.
    fn load_something(&mut self) {
        let files = self.song.records().of(Kind::Sample);
        let file = |(_, sample): (Id, &song::Record)| {
            Some(sample.get("file").and_then(Value::text)?.to_string())
        };
        let Some(file) = self.dice.pick(files.filter_map(file)) else {
            return;
        };
        if self.dice.one_in(4) {
            self.recordings.remove(&file);
        } else {
            let long = self.dice.whole(1, 3_000);
            let sound: Vec<_> = (0..long).map(|i| [(i as f32 / 20.0).sin(); 2]).collect();
            let rate = self.dice.pick([22_050, 44_100, 48_000, 96_000]);
            self.recordings.add(&file, rate.unwrap(), sound);
        }
    }

    fn play(&mut self, count: &mut impl FnMut(&'static str)) {
        let records = self.song.records();
        let plan = self
            .translator
            .plan(records, &self.performed, &self.recordings);
        let plan = plan.unwrap();
        let seen = told(&plan);
        let clips = |p: &Plays| matches!(p, Plays::Clip { .. });
        for (what, is_so) in [
            (
                "a clip of the grid",
                self.performed.tracks.values().any(clips),
            ),
            (
                "a curve in a clip that plays",
                seen.contains("CurvePattern {"),
            ),
            (
                "something leaves before a mute",
                (plan.cables.iter())
                    .any(|c| translator::song_id(c.from).unwrap().kind() == Kind::Track),
            ),
            (
                "a slice",
                records.of(Kind::Entry).any(|(id, _)| records.is_slice(id)),
            ),
            ("a recording that isn't loaded", seen.contains(": nothing")),
            (
                "a box with something in it",
                (plan.tracks.iter().flat_map(|t| &t.nodes)).any(|n| !n.holds.is_empty()),
            ),
        ] {
            if is_so {
                count(what);
            }
        }
        // Where a clip begins, or a little into it.
        let begins = plan.tracks.iter().flat_map(|t| &t.plays).map(|p| p.from.0);
        let at = self.dice.pick(begins).unwrap_or(0) + self.dice.whole(0, 200);
        let ready = Ready::new(plan, RATE).unwrap_or_else(|no| panic!("{no}\n{seen}"));
        let mut loudest = 0f32;
        let hear = |piece: &[[f32; 2]]| {
            let all = piece.as_flattened().iter();
            loudest = all.fold(loudest, |most, x| {
                assert!(x.is_finite());
                most.max(x.abs())
            });
        };
        let failed = render(ready, Start::at(Ticks(at)), 1_000, hear).unwrap();
        assert!(failed.is_empty(), "{failed:?}\n{seen}");
        count("played");
        if loudest > 0.0 {
            count("with sound in it");
        }
    }
}

//! Random sessions by a person and two agents while the song plays, goes round, jumps and pauses. What sounds is
//! compared with a much simpler way to work it out: the newest of the changes that have landed decides each thing, in
//! the order they were made.
//!
//! 10 in the quick check, 68 in the full one and 50,000 in the deep one. `STAGE_SESSIONS=100000` for more of them,
//! `STAGE_SEED=123` to start from one that failed.
use common::both::Both;
use common::moments::{Course, Launched, is_silent, time_map};
use common::{On, Plain, check, files_for, made_on, plain, replay};
use players::{Gave, Moves, Note, Point, Setting, Stopped, Then, To};
use song::random::{Dice, allowed, proposed};
use song::*;
use stage::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use time::{BarBeat, Line, Ticks};

mod common;

const RATE: f64 = 48_000.0;
/// What happened, to be sure the sessions really did everything.
type Counts = BTreeMap<String, u64>;

const MISSED: &str = "a person's could have landed with a few others";
/// Sessions that once found a fault the others hadn't. A new rule in `song`, or a new random edit, changes what a seed gives, and
/// nobody is told. So these may no longer try what they once found, most of all since #61's actions are among the random edits:
/// #469 looks at them one by one. What a session finds needs a small test of its own. 4197, 8287 and 16220 have one in moments.rs.
const FOUND: [u64; 8] = [1_266, 1_520, 7_160, 8_514, 17_631, 573, 100_142, 102_808];

fn from_outside(name: &str, usual: u64) -> u64 {
    let given = std::env::var(name).ok();
    given.map_or(usual, |n| n.parse().expect("a number"))
}

/// Which rule the dice keep to: `a` as they are, `b` agents' changes always in order, `c` nothing cuts a clip that a waiting change
/// is about, `d` nothing that waits is undone or cancelled.
fn rule(which: &str) -> bool {
    static RULE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    RULE.get_or_init(|| std::env::var("STAGE_RULE").unwrap_or_default()) == which
}

fn traces() -> bool {
    static TRACES: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACES.get_or_init(|| std::env::var("STAGE_TRACE").is_ok())
}

static STATS: Mutex<BTreeMap<String, u64>> = Mutex::new(BTreeMap::new());

fn stat(what: &str, n: u64) {
    let mut all = STATS.lock().unwrap_or_else(|e| e.into_inner());
    *all.entry(what.into()).or_default() += n;
}

static LATER: Mutex<Vec<i64>> = Mutex::new(vec![]);
static MORE: Mutex<Vec<(i64, i64)>> = Mutex::new(vec![]);

fn part_of(all: &mut [i64], part: f64) -> i64 {
    all.sort();
    let at = (all.len() as f64 * part) as usize;
    all.get(at.min(all.len().max(1) - 1)).copied().unwrap_or(0)
}

thread_local! {
    static WENT_WRONG: RefCell<String> = const { RefCell::new(String::new()) };
    static WAITED: RefCell<BTreeSet<u64>> = const { RefCell::new(BTreeSet::new()) };
}

/// Goes on past what fails, and counts what was tried also in the sessions that fail.
fn goes_on(seeds: impl Iterator<Item = u64> + Send) {
    use std::time::Instant;
    let began = Instant::now();
    std::panic::set_hook(Box::new(|info| {
        let place = info
            .location()
            .map(|at| format!("{}:{}", at.file(), at.line()));
        let what = info.payload();
        let said = what.downcast_ref::<String>().cloned();
        let said = said.or_else(|| what.downcast_ref::<&str>().map(|s| s.to_string()));
        let all = format!("{} {}", place.unwrap_or_default(), said.unwrap_or_default());
        let all = all.replace('\n', " / ");
        WENT_WRONG.with(|w| {
            let mut w = w.borrow_mut();
            if w.is_empty() {
                *w = all
                    .chars()
                    .take(if traces() { 3000 } else { 350 })
                    .collect();
            }
        });
    }));
    let seeds = Mutex::new(seeds);
    let (sessions, failed) = (AtomicU64::new(0), AtomicU64::new(0));
    let running: Mutex<BTreeMap<usize, (u64, Instant)>> = Mutex::new(BTreeMap::new());
    let total = Mutex::new(Counts::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let left = AtomicU64::new(threads as u64);
    let sums = |how: &str| {
        let (sessions, failed) = (
            sessions.load(Ordering::Relaxed),
            failed.load(Ordering::Relaxed),
        );
        println!(
            "=== {how}: {sessions} sessions, {failed} failed, {} s",
            began.elapsed().as_secs()
        );
        for (what, n) in STATS.lock().unwrap().iter() {
            println!("=== stat {n:10}  {what}");
        }
        for (what, n) in total.lock().unwrap().iter() {
            println!("=== count {n:10}  {what}");
        }
    };
    std::thread::scope(|scope| {
        for thread in 0..threads {
            let (seeds, sessions, failed) = (&seeds, &sessions, &failed);
            let (running, total, left) = (&running, &total, &left);
            scope.spawn(move || {
                loop {
                    let Some(seed) = seeds.lock().unwrap().next() else {
                        break;
                    };
                    let from = Instant::now();
                    running.lock().unwrap().insert(thread, (seed, from));
                    WENT_WRONG.with(|w| w.borrow_mut().clear());
                    WAITED.with(|w| w.borrow_mut().clear());
                    let mut counts = Counts::new();
                    let run = AssertUnwindSafe(|| Session::new(seed).run(&mut counts));
                    if catch_unwind(run).is_err() {
                        failed.fetch_add(1, Ordering::Relaxed);
                        WENT_WRONG.with(|w| println!("=== failed seed {seed} {}", w.borrow()));
                    }
                    running.lock().unwrap().remove(&thread);
                    sessions.fetch_add(1, Ordering::Relaxed);
                    if from.elapsed().as_secs() > 20 {
                        println!("=== slow seed {seed} {} s", from.elapsed().as_secs());
                    }
                    let mut total = total.lock().unwrap();
                    for (what, n) in counts {
                        *total.entry(what).or_default() += n;
                    }
                }
                left.fetch_sub(1, Ordering::Relaxed);
            });
        }
        while left.load(Ordering::Relaxed) > 0 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            let old = running.lock().unwrap().clone();
            let stuck = |at: &&(u64, Instant)| at.1.elapsed().as_secs() > 400;
            // Its thread can't be stopped, so all of it ends once only such are left.
            let stuck: Vec<u64> = old.values().filter(stuck).map(|at| at.0).collect();
            if !stuck.is_empty() && stuck.len() as u64 == left.load(Ordering::Relaxed) {
                println!("=== stuck seeds {stuck:?}");
                sums("ended by those");
                std::process::exit(0);
            }
        }
    });
    sums("done");
    let mut later = LATER.lock().unwrap().clone();
    println!(
        "=== later, in quarter notes: {} of them, half {} worst tenth {} most {}",
        later.len(),
        part_of(&mut later, 0.5),
        part_of(&mut later, 0.9),
        part_of(&mut later, 1.0)
    );
    let more = MORE.lock().unwrap().clone();
    let mut shown: Vec<i64> = more.iter().map(|m| m.0).collect();
    let mut extra: Vec<i64> = more.iter().map(|m| m.1).collect();
    println!(
        "=== shown now: half {} worst tenth {} most {}; more: half {} worst tenth {} most {}",
        part_of(&mut shown, 0.5),
        part_of(&mut shown, 0.9),
        part_of(&mut shown, 1.0),
        part_of(&mut extra, 0.5),
        part_of(&mut extra, 0.9),
        part_of(&mut extra, 1.0)
    );
}

/// Always the same ones, unless it's told otherwise.
fn seeds(usual: u64) -> impl Iterator<Item = u64> + Send {
    let first = from_outside("STAGE_SEED", 1);
    first..first + from_outside("STAGE_SESSIONS", usual)
}

#[test]
fn once_everything_has_landed_the_sound_is_the_song() {
    if std::env::var("STAGE_ON").is_ok() {
        return goes_on(seeds(10));
    }
    run(seeds(10));
}

#[test]
#[ignore = "checks/full/stage-random-sessions runs it"]
fn many_sessions_go_right_and_try_everything() {
    // Two edits that each need the other are rare. 573, in `FOUND`, has them.
    let total = run(FOUND.into_iter().chain(seeds(70)));
    for what in [
        "a person's brought forward 1",
        "a person's brought forward more",
        "a person's waited for a recording",
        "landed together",
        "waited for one that isn't due",
        "a late recording got a new moment",
        "cancelled, and neither landed",
        "cancelled, and both landed",
        "cancelling refused",
        "heard early",
        "landed at once: nobody can hear it",
        "nowhere while going round",
        "moved",
        "a cue landed",
        "a person's went before an agent's",
        "a cue changed the course",
        "ten minutes went by",
        "refused: gone by",
        "its bar didn't come again",
        "goes round",
        "its bars moved away from the song",
        "the next bars come by something that waits",
        "landed with the list unfinished",
        "hidden, and not heard",
        "a cut brought forward what waits",
        "a cut waited for what waits",
        "a group started again",
        "went back past what came and went",
        "went back past an undo of an undo",
        "a player's loop is heard",
        "a player's loop wasn't there in time",
        "a player was stopped by someone",
        "a player took over from another",
        "a player failed",
        "a player was late three times",
        "a player didn't start",
        "a player moves a setting",
        "a player leaves a setting alone",
        "a hand has what a player gives",
        "a player had a setting, and that was found again",
        "a newer player has a setting",
        "a setting's own player has a loop",
        "a player on the song is heard on a track",
        "a late player on the song keeps a track",
    ] {
        assert!(
            total.get(what).is_some_and(|n| *n > 0),
            "no session had: {what}"
        );
    }
}

/// A loop that somebody was asked for.
struct ToCome {
    id: u64,
    /// What its player is like.
    nature: u8,
    n: u64,
    to: Wants,
}

enum Wants {
    Clip,
    Setting,
    /// The tracks that were there then.
    Song(Vec<(Id, String)>),
}

/// The pitch and the velocity of every note that a player on the song gives for this track, so that each is known by its notes.
fn marks(track: Id) -> (u8, u8) {
    let number = track.number();
    ((number % 64) as u8 + 30, (number / 64 % 100) as u8 + 10)
}

/// What some loop gives for a level.
fn a_level(dice: &mut Dice) -> Moves {
    let level = Setting::Number(dice.whole(-50, 0) as f64);
    match dice.whole(0, 5) {
        0..=2 => Moves::To(level),
        halves => Moves::Along(vec![Point {
            at: halves as f64 / 2.0,
            value: level,
            then: Then::Hold,
        }]),
    }
}

/// The next bars, once it has been seen that this is what the stage plays.
fn follows(stage: &Stage) -> Vec<NextBar> {
    let bars = stage.next_bars(8);
    let mut ahead = stage.clone();
    for bar in &bars {
        // Whatever takes the song elsewhere on the way changes which sample that's on. Not `sample_of`: a course that began in the
        // middle of a tick gives its own beginning for the next one, and what lands on that is still to come then.
        let at = |ahead: &Stage| {
            let there = ahead.course().place_of(bar.running, ahead.time_map());
            there.0 + 1
        };
        while ahead.play_to_next(at(&ahead)).is_some() {}
        assert!(ahead.is_playing(), "{bars:?}");
        let map = ahead.time_map();
        let song = ahead.course().place_of(bar.running, map).1;
        let place = map.bar_beat(song);
        assert_eq!(place.bar, bar.bar, "{bar:?} of {bars:?}");
        assert!(place.beat == 1.0 || bar.goes, "{bar:?} of {bars:?}");
    }
    bars
}

/// As session 1101 once had it: a loop is chosen in the middle of the last tick before a bar, and a jump waits for that bar.
#[test]
fn a_jump_on_the_tick_after_a_new_course_is_followed() {
    let mut stage = Stage::new(Song::new(common::all_nodes()), RATE);
    stage.play();
    let bar = |bar: i64| Ticks((bar - 1) * 3_840);
    let by = || By::new(&Who::new("person"), 0, 1);
    let jump = Act::Play { from: Some(bar(8)) };
    let on_bar_2 = Ask::person(by()).at(When::AtBar(2));
    stage.cue("a jump", vec![jump], on_bar_2).unwrap();
    // A tick is 25 samples.
    stage.play_to(96_000 - 10);
    let these = Loops::These {
        from: bar(1),
        to: bar(5),
    };
    let ask = Ask::person(by());
    stage.cue("a loop", vec![Act::Loop(these)], ask).unwrap();
    assert_eq!(follows(&stage)[0].bar, 8);
}

/// As session 23117 once had it: a cut waits past its own bar for a change that's then cancelled. So it's for the next bar, and
/// stays that when the song goes elsewhere.
#[test]
fn a_cut_that_missed_its_bar_is_for_the_next_one_after_a_jump_too() {
    let (mut session, mut counts) = (Session::new(1), Counts::new());
    let [person, agent, _] = [0, 1, 2].map(|n| By::new(&session.people[n], 0, 1));
    let bar = |bar: i64| Ticks((bar - 1) * 3_840);
    let (clip, note, steps) = session.stage.make_steps(|song| {
        let (track, mut steps) = song.new_track("Bass", 1, 1.0);
        let (clip, note) = (song.new_id(Kind::Clip), song.new_id(Kind::Note));
        let time = |ticks| Value::Time(ticks);
        let of_clip = [
            ("in", track.into()),
            ("name", "Line".into()),
            ("loop", time(bar(3))),
            ("from", time(Ticks(0))),
            ("at", time(Ticks(0))),
            ("for", time(bar(9))),
        ];
        let of_note = [
            ("in", clip.into()),
            ("at", time(Ticks(0))),
            ("pitch", 60i64.into()),
            ("len", time(Ticks(240))),
            ("vel", 100i64.into()),
        ];
        steps.extend([Step::make(clip, of_clip), Step::make(note, of_note)]);
        (clip, note, steps)
    });
    session.asks(steps, Ask::person(person.clone()), &mut counts);
    session.stage.play();
    session.plays_to(1_000, &mut counts);
    let louder = vec![Step::set(note, "vel", 120i64)];
    let ask = Ask::agent(agent.clone()).at(When::AtBar(8));
    let louder = session.asks(louder, ask, &mut counts).unwrap();
    let (part, (steps, outcome)) = session.stage.make_steps(|song| {
        let mut draft = song.draft();
        let part = draft.split_clip(clip, bar(5)).unwrap();
        (part, draft.done())
    });
    session.parts.insert(part, [louder].into());
    let ask = Ask::agent(agent).at(When::AtBar(3)).cutting(&outcome.cut);
    let cut = session.asks(steps, ask, &mut counts).unwrap();
    // Bar 3 begins at 192,000.
    session.plays_to(200_000, &mut counts);
    let line = |session: &Session, number| {
        let mut all = session.stage.waiting().into_iter();
        all.find(|w| w.number == number).unwrap()
    };
    assert_eq!(line(&session, cut).needs, [louder]);
    session.cancels(line(&session, louder), person, &mut counts);
    let lands = |session: &Session| line(session, cut).lands.unwrap().song;
    assert_eq!(lands(&session), bar(4));
    session.goes(Ticks(bar(6).0 + 100));
    assert_eq!(lands(&session), bar(7));
}

fn run(seeds: impl Iterator<Item = u64> + Send) -> Counts {
    let (seeds, total) = (Mutex::new(seeds), Mutex::new(Counts::new()));
    let (failed, sessions) = (AtomicBool::new(false), AtomicU64::new(0));
    let next = || {
        let going = !failed.load(Ordering::Relaxed);
        going.then(|| seeds.lock().unwrap().next()).flatten()
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut counts = Counts::new();
                while let Some(seed) = next() {
                    let run = AssertUnwindSafe(|| Session::new(seed).run(&mut counts));
                    if catch_unwind(run).is_err() {
                        failed.store(true, Ordering::Relaxed); // the others can stop
                        panic!("run it again with: STAGE_SEED={seed} STAGE_SESSIONS=1 cargo test -p stage --test sessions");
                    }
                    sessions.fetch_add(1, Ordering::Relaxed);
                }
                let mut total = total.lock().unwrap();
                for (what, n) in counts {
                    *total.entry(what).or_default() += n;
                }
            });
        }
    });
    let (total, sessions) = (total.into_inner().unwrap(), sessions.into_inner());
    for (what, n) in &total {
        println!("{n:10}  {what}");
    }
    let missed = total.get(MISSED).copied().unwrap_or(0);
    assert!(
        missed * 5_000 <= sessions,
        "{missed} of {sessions} sessions had: {MISSED}"
    );
    total
}

/// What's different once all of these are done, field by field. A change and its undo can both be among them.
fn comes_to(facts: &[Fact]) -> BTreeMap<(Id, String), [Option<Value>; 2]> {
    let mut all: BTreeMap<(Id, String), [Option<Value>; 2]> = BTreeMap::new();
    let mut set = |id, field: String, was: Option<&Value>, now: Option<&Value>| {
        let first = [was.cloned(), None];
        all.entry((id, field)).or_insert(first)[1] = now.cloned();
    };
    for fact in facts {
        match fact {
            Fact::Set {
                id,
                field,
                was,
                now,
            } => set(*id, field.to_string(), was.as_ref(), now.as_ref()),
            Fact::Made(id, record) => {
                let fields = record.fields();
                fields.for_each(|(field, value)| set(*id, field.to_string(), None, Some(value)));
            }
            Fact::Gone(id, record) => {
                let fields = record.fields();
                fields.for_each(|(field, value)| set(*id, field.to_string(), Some(value), None));
            }
        }
    }
    all.retain(|_, [was, now]| was != now);
    all
}

struct Known {
    changes: usize,
    gone: usize,
    landed: BTreeSet<u64>,
    made_on: BTreeMap<u64, Vec<On>>,
    sounding: Result<Plain, String>,
}

/// The song's course, what waits, and what then already waited for the next bar instead of its own.
type Was = (Course, Vec<Waiting>, BTreeSet<u64>);

struct Session {
    known: RefCell<Option<Rc<Known>>>,
    dice: Dice,
    stage: Both,
    start: Records,
    people: Vec<Who>,
    played: i64,
    landed: BTreeSet<u64>,
    /// Cancelled, with what undid them: they never sound.
    gone: BTreeSet<u64>,
    /// What undid an edit that they land together with, at that one's moment.
    beside: BTreeSet<u64>,
    /// The stage didn't find that a few others together would let a person's land.
    missed_some: bool,
    /// These asked for a bar that went by while their recording loaded.
    missed: BTreeSet<u64>,
    /// How many were told since the last count that their bar doesn't come again.
    went_by: u64,
    /// The longest bar there has been, in ticks.
    longest: i64,
    cues: BTreeSet<u64>,
    /// What each waiting cue is about.
    cued: BTreeMap<u64, Id>,
    /// Who asked for each cue, and what it does.
    acts: BTreeMap<u64, (Who, Vec<Act>)>,
    /// What a person's cue is doing right now, if it never waited.
    at_once: Vec<Act>,
    /// Only some sessions have these. They're dice of their own, so the other sessions stay as they were.
    rivals: Option<Dice>,
    /// The same for players that run, which the test runs in place of their code.
    players: Option<Dice>,
    /// The loops that players were asked for and that haven't come.
    to_come: Vec<ToCome>,
    /// The settings that some loop gave.
    gave: BTreeSet<(Id, String)>,
    /// How each player was when that was last looked at.
    were: Vec<(Id, PlayerIs)>,
    /// The files that are loaded.
    loaded: BTreeSet<String>,
    /// The place that was last chosen to loop, and whether it's on, unless a jump has turned it off since.
    chosen: Option<((Ticks, Ticks), bool)>,
    /// What asked for a bar that had gone by, and that comes round again.
    again: BTreeSet<u64>,
    /// The cues that have landed. The stage can make one itself, so that the song goes back into the loop.
    did: BTreeSet<u64>,
    launched: Launched,
    /// Tracks are stopped too, and cues play and stop the song. Not in the sessions that are kept, so that they stay what they
    /// were.
    performs: bool,
    /// The edits and cues whose moments are worked out here too.
    asked: BTreeSet<u64>,
    /// The second part of each clip that was cut in two, and what was waiting on that clip then.
    parts: BTreeMap<Id, BTreeSet<u64>>,
    /// And the clip that was cut.
    cut_from: BTreeMap<Id, Id>,
    /// The edits that were asked for right now: they get no new moment.
    now: BTreeSet<u64>,
    /// How many samples had been played when each change landed or was cancelled.
    when: Vec<(i64, u64)>,
    /// What had each setting on some running ticks.
    sets: Vec<(Ticks, common::Sets)>,
    came_forward: BTreeSet<u64>,
    were_held: BTreeSet<u64>,
}

impl Session {
    fn new(seed: u64) -> Session {
        let song = Song::new(common::all_nodes());
        Session {
            // Seeds one apart would otherwise share most of their numbers.
            dice: Dice::new(seed.wrapping_mul(0xd1342543de82ef95)),
            start: song.records().clone(),
            stage: Both::new(Stage::new(song, RATE), seed, !FOUND.contains(&seed)),
            people: ["person", "agent 1", "agent 2"].map(Who::new).to_vec(),
            played: 0,
            landed: BTreeSet::new(),
            gone: BTreeSet::new(),
            beside: BTreeSet::new(),
            known: RefCell::new(None),
            missed_some: false,
            missed: BTreeSet::new(),
            went_by: 0,
            longest: 0,
            cues: BTreeSet::new(),
            cued: BTreeMap::new(),
            acts: BTreeMap::new(),
            at_once: vec![],
            rivals: (seed % 4 == 0 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 1)),
            players: (seed % 5 == 2 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 2)),
            to_come: vec![],
            gave: BTreeSet::new(),
            were: vec![],
            loaded: BTreeSet::new(),
            chosen: None,
            again: BTreeSet::new(),
            did: BTreeSet::new(),
            launched: Launched::new(),
            performs: !FOUND.contains(&seed),
            asked: BTreeSet::new(),
            parts: BTreeMap::new(),
            cut_from: BTreeMap::new(),
            now: BTreeSet::new(),
            when: vec![],
            sets: vec![],
            came_forward: BTreeSet::new(),
            were_held: BTreeSet::new(),
        }
    }

    /// Whatever takes the news also keeps in mind what now waits for the next bar instead.
    fn take_news(&mut self) -> Vec<News> {
        let all = self.stage.take_news();
        for news in &all {
            if let Told::CameForward { .. } = news.what
                && self.came_forward.insert(news.number)
            {
                stat("brought forward by a person's", 1);
            }
            if let Told::WentBy { .. } = news.what {
                self.missed.insert(news.number);
                self.went_by += 1;
            }
        }
        all
    }

    fn run(mut self, counts: &mut Counts) {
        for _ in 0..20 {
            self.edit(counts); // something to play with first
        }
        self.stage.play();
        for turn in 0..120 {
            // Something waits for a bar to come round again. Now and then it doesn't.
            let comes_again = |w: &Waiting| self.again.contains(&w.number) && !w.held;
            if self.performs && self.stage.waiting().iter().any(comes_again) && self.dice.one_in(4)
            {
                self.loops(Loops::Off);
            }
            let band = self.stage.course().goes_round();
            if let Some(band) = band.filter(|_| self.performs && self.dice.one_in(8)) {
                self.at_the_loops_end(band, counts);
            }
            match self.dice.whole(1, 24) {
                1..=9 => self.edit(counts),
                10 | 11 => self.undo(counts),
                12 => self.cancel(counts),
                13 => self.swap(counts),
                14 => self.turn_back(counts),
                15 => self.cue(),
                16 => self.change_course(counts),
                17 => self.load(counts),
                18 => self.launch(),
                _ => self.play(counts),
            }
            self.has_players(counts);
            for news in self.take_news() {
                if let Told::Moved { from: Some(_), .. } = news.what {
                    *counts.entry("moved".into()).or_default() += 1;
                }
            }
            if self.went_by > 0 {
                *counts
                    .entry("its bar didn't come again".into())
                    .or_default() += self.went_by;
                self.went_by = 0;
            }
            for line in self.stage.waiting().iter().filter(|w| w.held && !w.is_cue) {
                if self.were_held.insert(line.number) {
                    stat("edits that were held", 1);
                    if self.people[0] != line.who {
                        stat("agents' edits that were held", 1);
                    }
                }
            }
            self.note_hidden();
            self.note_the_longest(&plain(self.stage.sound()));
            self.keeps_to_the_loop(counts);
            self.the_next_bars_come(counts);
            self.plays_what_it_was_told(counts);
            let person = |w: &Waiting| w.held && w.who == self.people[0];
            let persons = self.dice.one_in(3) && self.stage.waiting().iter().any(person);
            if turn % 40 == 39 {
                self.goes_back_both_ways(counts);
            }
            if turn % 10 == 5 {
                self.nothing_is_heard_of_what_is_hidden(counts);
            }
            if turn % 10 == 0 || persons {
                self.nothing_waits_for_nothing(counts);
            }
        }
        self.finish(counts);
    }

    fn change(&self, number: u64) -> &Change {
        self.stage.song().change(number).unwrap()
    }

    /// Some person or agent, asking for some moment.
    fn ask(&mut self) -> Ask {
        let n = self.dice.whole(0, 2) as usize;
        let by = By::new(&self.people[n], 0, 1);
        let ask = if n == 0 {
            Ask::person(by)
        } else {
            Ask::agent(by)
        };
        let bar = self.stage.time_map().bar_beat(self.stage.now().song).bar;
        let ask = match self.dice.whole(1, if n == 0 { 20 } else { 10 }) {
            1 => ask.at(When::Now),
            2 => ask.at(When::Beat),
            3 => ask.at(When::FourBars),
            4 => ask.at(When::Loop),
            5 | 6 => ask.at(When::AtBar(bar + self.dice.whole(0, 6))),
            _ => ask,
        };
        match self.dice.whole(1, 4) {
            1 => ask.in_group("fills"),
            _ => ask,
        }
    }

    fn edit(&mut self, counts: &mut Counts) {
        if self.performs && self.dice.one_in(8) {
            return self.cut(counts);
        }
        let ask = self.ask();
        let fits = !self.dice.one_in(3);
        let dice = &mut self.dice;
        let steps = self.stage.make_steps(|song| match fits {
            true => allowed(song, dice),
            false => proposed(song, dice),
        });
        // Not in those of `FOUND`: another throw of the dice, and they no longer try what they're kept for.
        let again = self.performs && ask.group.is_some() && self.dice.one_in(2) && !rule("d");
        let ask = if again { ask.again() } else { ask };
        let went = self.asks(steps, ask, counts);
        if let Some(number) = went.filter(|_| again) {
            let group = self.change(number).group.as_ref().unwrap();
            let what = match group.place {
                1 => "a group begun",
                _ => "a group started again",
            };
            *counts.entry(what.into()).or_default() += 1;
        }
    }

    /// A clip is cut in two, mostly while a change to one of its notes waits.
    fn cut(&mut self, counts: &mut Counts) {
        let song = self.stage.song().records();
        let long = song.of(Kind::Clip).filter_map(|(id, clip)| {
            let time = |field| match clip.get(field) {
                Some(Value::Time(time)) => Some(time.0),
                _ => None,
            };
            let (at, long) = (time("at")?, time("for")?);
            (long > 1).then_some((id, at + long / 2))
        });
        let Some((clip, middle)) = self.dice.pick(long) else {
            return;
        };
        let notes = song.of(Kind::Note);
        let notes = notes.filter(|(_, note)| note.owner() == Some(clip));
        if let Some((note, _)) = self.dice.pick(notes)
            && !self.dice.one_in(4)
            && !rule("c")
        {
            let vel = self.dice.whole(1, 127);
            let ask = Ask::agent(By::new(&self.people[1], 0, 1)).at(When::FourBars);
            self.asks(vec![Step::set(note, "vel", vel)], ask, counts);
        }
        let done = self.stage.make_steps(|song| {
            let mut draft = song.draft();
            let split = draft.split_clip(clip, Ticks(middle));
            split.ok().map(|part| (part, draft.done()))
        });
        let Some((part, (steps, outcome))) = done else {
            return;
        };
        assert_eq!(outcome.cut, [(clip, part)]);
        let mut on_it = self.waits_on(clip);
        on_it.extend(self.parts.get(&clip).into_iter().flatten());
        let needs = on_it.iter().any(|n| self.is_to_come(&self.landed, *n));
        if needs && rule("c") {
            return;
        }
        // Before it's asked for, because that's looked at right after it.
        self.parts.insert(part, on_it);
        self.cut_from.insert(part, clip);
        let ask = self.ask().cutting(&outcome.cut);
        if self.asks(steps, ask, counts).is_none() {
            self.parts.remove(&part);
            self.cut_from.remove(&part);
        } else if needs {
            let what = if self.stage.sound().get(part).is_some() {
                "a cut brought forward what waits"
            } else {
                "a cut waited for what waits"
            };
            *counts.entry(what.into()).or_default() += 1;
        }
    }

    /// The changes still to land that do something to this clip, or to what's in it.
    fn waits_on(&self, clip: Id) -> BTreeSet<u64> {
        let (song, sound) = (self.stage.song().records(), self.stage.sound());
        let is_in = |id: Id| {
            [song, sound].iter().any(|records| {
                let owner = |id: &Id| records.get(*id).and_then(|record| record.owner());
                std::iter::successors(Some(id), owner).any(|id| id == clip)
            })
        };
        let touches = |fact: &&Fact| match fact {
            Fact::Set { id, .. } => is_in(*id),
            Fact::Made(id, record) | Fact::Gone(id, record) => {
                is_in(*id) || record.owner().is_some_and(is_in)
            }
        };
        let changes = self.stage.song().since(0);
        let changes = changes.filter(|c| !self.landed.contains(&c.number));
        let changes = changes.filter(|c| !self.gone.contains(&c.number));
        let on_it = changes.filter(|c| {
            let mut left = c.facts.iter().filter(touches);
            left.any(|fact| !self.is_settled(&self.landed, c.number, fact))
        });
        on_it.map(|c| c.number).collect()
    }

    /// Whether something newer that has landed decides that already.
    fn is_settled(&self, landed: &BTreeSet<u64>, number: u64, fact: &Fact) -> bool {
        let newer = landed.range(number + 1..);
        let mut newer = newer.flat_map(|n| &self.change(*n).facts);
        newer.any(|other| {
            let same = match (fact, other) {
                (Fact::Set { field, .. }, Fact::Set { field: other, .. }) => field == other,
                (_, Fact::Set { .. }) => false,
                _ => true,
            };
            same && other.id() == fact.id()
        })
    }

    /// Whether something of it is still to be heard.
    fn is_to_come(&self, landed: &BTreeSet<u64>, number: u64) -> bool {
        let mut facts = self.change(number).facts.iter();
        !landed.contains(&number)
            && !self.gone.contains(&number)
            && facts.any(|fact| !self.is_settled(landed, number, fact))
    }

    /// With rule `b` an agent's never asks for a moment before one that an agent's change already waits for. It takes that one.
    fn in_order(&mut self, ask: &mut Ask) {
        if ask.person || !self.stage.is_playing() || !rule("b") {
            return;
        }
        let waiting = self.stage.waiting();
        let agents = waiting
            .iter()
            .filter(|w| !w.is_cue && w.who != self.people[0]);
        let last = agents.filter_map(|w| Some((w.lands?, w.asked)));
        let Some((last, asked)) = last.max_by_key(|(at, _)| at.running) else {
            return;
        };
        let (course, sound) = (self.course(), self.stage.sound());
        let moment = |when| course.moment(when, None, sound, &self.launched);
        let Ok(Some(own)) = moment(ask.when.unwrap_or(When::Bar)) else {
            return;
        };
        if own >= last.running {
            return;
        }
        let bar = self.stage.time_map().bar_beat(last.song).bar;
        let mut ways = vec![asked, When::Bar, When::FourBars, When::Loop, When::Beat];
        ways.extend((bar..bar + 4).map(When::AtBar));
        let ways = ways.into_iter().filter_map(|when| {
            let at = moment(when).ok()??;
            (at >= last.running).then_some((at, when))
        });
        let Some((at, when)) = ways.min_by_key(|(at, _)| *at) else {
            return stat("rule b: found no such moment", 1);
        };
        stat(
            match at == last.running {
                true => "rule b: took the moment of another",
                false => "rule b: took a later one",
            },
            1,
        );
        let quarters = (at.0 - own.0) / 960;
        LATER.lock().unwrap().push(quarters);
        ask.when = Some(when);
    }

    /// How many lines the list has at each step, and how many of them a person isn't shown.
    fn note_hidden(&self) {
        if std::env::var("COUNT").is_err() || !self.stage.is_playing() {
            return;
        }
        let waiting = self.stage.waiting();
        if waiting.is_empty() {
            return;
        }
        let unheard = self.stage.unheard();
        let (mut never, mut settled, mut nothing, mut both) = (0, 0, 0, 0);
        for line in &waiting {
            let n = line.number;
            match (unheard.is_never_heard(n), unheard.is_settled(n)) {
                (true, true) => both += 1,
                (true, false) => never += 1,
                (false, true) => settled += 1,
                _ if unheard.comes_to_nothing(n) => nothing += 1,
                _ => {}
            }
        }
        stat("list: looked at", 1);
        stat("list: lines that wait", waiting.len() as u64);
        stat("list: hidden, never", never);
        stat("list: hidden, never and settled", both);
        stat("list: hidden, settled only", settled);
        stat("list: hidden, an undo that comes to nothing", nothing);
        let more = never + nothing;
        stat(
            "list: lists with a line more if never and nothing were shown",
            u64::from(more > 0),
        );
        let mut all = MORE.lock().unwrap();
        all.push((
            (waiting.len() as u64 - never - nothing - settled - both) as i64,
            more as i64,
        ));
    }

    fn note_asked(&self, asked: &Asked, ask: &Ask) {
        let who = if ask.person { "a person's" } else { "agents'" };
        stat(&format!("{who} edits asked"), 1);
        if asked.waiting.is_some() {
            WAITED.with(|w| w.borrow_mut().insert(asked.number));
            stat(&format!("{who} edits that waited"), 1);
        }
    }

    /// What landed at one moment, or for agents before an earlier one of an agent's.
    fn note_landed(&self, edits: &[u64], later: &[u64]) {
        if edits.len() > 1 {
            stat("edits that landed with others", edits.len() as u64);
        }
        let agents = |n: &u64| self.change(*n).by.who != self.people[0];
        let waiting = self.stage.waiting();
        let waiting = waiting.iter().filter(|w| !w.is_cue).map(|w| w.number);
        let left: Vec<u64> = waiting
            .chain(later.iter().copied())
            .filter(agents)
            .collect();
        let before = edits
            .iter()
            .filter(|n| agents(n) && left.iter().any(|l| l < *n));
        let lines = self.stage.waiting();
        for n in before {
            stat(
                "agents' edits that landed before an earlier one of an agent's",
                1,
            );
            let own = match WAITED.with(|w| w.borrow().contains(n)) {
                true => "waited itself",
                false => "landed as it was asked for",
            };
            let earlier: Vec<_> = lines
                .iter()
                .filter(|w| left.contains(&w.number) && w.number < *n)
                .collect();
            let has = |f: &dyn Fn(&stage::Waiting) -> bool| earlier.iter().any(|w| f(w));
            let why = if earlier.is_empty() {
                "the earlier landed later in the same step"
            } else if has(&|w| w.lands.is_some() && !w.held) {
                "an earlier one has a moment"
            } else if has(&|w| w.held && !w.loading.is_empty()) {
                "all the earlier have none: held for a recording"
            } else if has(&|w| w.held) {
                "all the earlier have none: held for others"
            } else {
                "all the earlier have none: the song doesn't get there"
            };
            stat(&format!("out of order: {own}, {why}"), 1);
        }
    }

    fn asks(&mut self, steps: Vec<Step>, mut ask: Ask, counts: &mut Counts) -> Option<u64> {
        self.in_order(&mut ask);
        if traces() {
            println!(
                "=== step asks {:?} {} {}",
                self.stage.now(),
                short(&ask, 400),
                short(&steps, 500)
            );
        }
        let before = self.stage.song().since(0).count();
        let course = self.course();
        let sound = self.stage.sound().clone();
        let result = self.stage.edit(steps, ask.clone());
        match result {
            Ok(Some(asked)) => {
                self.note_asked(&asked, &ask);
                if traces() {
                    println!(
                        "=== step   is #{} waiting {}",
                        asked.number,
                        short(&asked.waiting, 500)
                    );
                }
                self.lands_when_it_should(&asked, &ask, &course, &sound);
                self.asked.insert(asked.number);
                self.is_for_the_next_time(asked.number, ask.when, &course);
                self.check_asked(&asked, &ask, counts);
                Some(asked.number)
            }
            Ok(None) => None,
            Err(refused) => {
                assert_eq!(self.stage.song().since(0).count(), before);
                if refused.to_string().contains("has already gone by") {
                    let Some(When::AtBar(bar)) = ask.when else {
                        panic!("{refused}")
                    };
                    assert!(self.stage.is_playing() && course.is_past(bar));
                    *counts.entry("refused: gone by".into()).or_default() += 1;
                }
                None
            }
        }
    }

    fn course(&self) -> Course {
        Course::new(&self.stage)
    }

    /// Whether it's for a bar that had gone by, as the song was then.
    fn is_for_the_next_time(&mut self, number: u64, when: Option<When>, course: &Course) {
        if matches!(when, Some(When::AtBar(bar)) if course.is_past(bar)) {
            self.again.insert(number);
        }
    }

    /// An edit waits for its moment, unless that's here already, playback is paused, or nobody can hear it before then.
    fn lands_when_it_should(&self, asked: &Asked, ask: &Ask, course: &Course, sound: &Records) {
        let when = ask.when;
        let when = when.unwrap_or(if ask.person { When::Now } else { When::Bar });
        let moment = course.moment(when, None, sound, &self.launched);
        let cued = self.cued.values().copied().collect();
        let facts = &self.change(asked.number).facts;
        let due = !self.stage.is_playing() || {
            let at =
                moment.unwrap_or_else(|()| panic!("{when} should have been refused: {facts:?}"));
            let before = (course, at);
            let silent = is_silent(
                facts,
                self.stage.song(),
                sound,
                before,
                &self.launched,
                &cued,
            );
            silent || at.is_some_and(|at| at.0 == course.running)
        };
        match &asked.waiting {
            Some(line) if due => assert!(line.held, "{line:?}: {facts:?}"),
            // If something else landed, that could be a new tempo.
            Some(line) if asked.landed.is_none() => {
                assert!(!line.held);
                assert_eq!(line.lands.map(|at| at.running), moment.unwrap(), "{line:?}");
            }
            Some(_) => {}
            None if due => {}
            None => {
                let news = self.stage.clone().take_news();
                let forward = |n: &News| matches!(n.what, Told::CameForward { .. });
                let told = news.iter().any(|n| n.number == asked.number && forward(n));
                assert!(
                    told,
                    "#{} was heard before {moment:?}: {facts:?}",
                    asked.number
                );
            }
        }
    }

    fn was(&self) -> Was {
        // What the stage has said went by and nobody has read yet counts already: it can be from this very moment.
        let news = self.stage.clone().take_news();
        let went_by = |n: &News| matches!(n.what, Told::WentBy { .. });
        let unread = news.iter().filter(|n| went_by(n)).map(|n| n.number);
        let missed = self.missed.iter().copied().chain(unread).collect();
        (self.course(), self.stage.waiting(), missed)
    }

    /// After a jump, a new stretch to go round, or a new tempo or signature, everything that was waiting has the right
    /// moment.
    fn moved_right(&self, (before, lines, missed): &Was) {
        let after = self.course();
        for line in self.stage.waiting().iter().filter(|w| !w.held) {
            let old = lines.iter().find(|w| w.number == line.number && !w.held);
            let Some(old) = old.filter(|_| self.asked.contains(&line.number)) else {
                continue;
            };
            let bars = old.lands.map_or(1, |at| before.bars_to_go(at.running));
            let sound = self.stage.sound();
            // A bar that went by while a recording loaded became the next bar, and stays that.
            let missed = missed.contains(&line.number);
            let asked = if missed { When::Bar } else { line.asked };
            let moment = match asked {
                When::AtBar(bar) if self.again.contains(&line.number) => {
                    let next = || after.moment(When::Bar, Some(1), sound, &self.launched);
                    after.comes_round(bar).map_or_else(next, |at| Ok(Some(at)))
                }
                _ => after.moment(asked, Some(bars), sound, &self.launched),
            };
            let lands = line.lands.map(|at| at.running);
            assert_eq!(Ok(lands), moment, "{old:?}\nnow {line:?}");
        }
    }

    fn goes(&mut self, to: Ticks) {
        if traces() {
            println!("=== step goes {:?} to {to:?}", self.stage.now());
        }
        let was = self.was();
        self.stage.jump(to);
        assert_eq!(self.stage.now().song, to);
        self.moved_right(&was);
    }

    /// A person's, right now.
    fn loops(&mut self, what: Loops) {
        let ask = Ask::person(By::new(&self.people[0], 0, 1)).at(When::Now);
        self.cues_it(vec![Act::Loop(what)], ask, None);
    }

    fn some_loops(&mut self) -> Loops {
        match self.dice.whole(1, 6) {
            1 => Loops::On,
            2 => Loops::Off,
            3 => Loops::Remove,
            _ => {
                let from = self.dice.whole(0, 32) * 960;
                let long = self.dice.whole(1, 24) * 960;
                Loops::These {
                    from: Ticks(from),
                    to: Ticks(from + long),
                }
            }
        }
    }

    /// While it's on, the song is in the bars it's out to, or gets there within a bar, as long as the bars were. Or something waits to take it there.
    fn keeps_to_the_loop(&self, counts: &mut Counts) {
        let (course, map) = (self.stage.course(), self.stage.time_map());
        let now = self.stage.looping();
        assert_eq!(now.is_some(), self.chosen.is_some());
        let Some((now, (chosen, on))) = now.zip(self.chosen) else {
            return assert_eq!(course.round(), None);
        };
        // One bar after the other, until there's one that ends late enough.
        let start = |bar| {
            let bar = BarBeat { bar, beat: 1.0 };
            map.ticks_at_bar_beat(bar).unwrap()
        };
        let first = (1..).find(|bar| start(bar + 1) > chosen.0).unwrap();
        let last = (first..).find(|bar| start(bar + 1) >= chosen.1).unwrap();
        assert_eq!((now.from, now.to), (start(first), start(last + 1)));
        assert!(on || !now.is_on);
        if !now.is_on {
            return assert_eq!(course.round(), None);
        }
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let song = self.stage.now().song;
        if course.round() == Some((now.from, now.to)) {
            assert!(song < now.to && course.goes_round().is_some());
            assert!(song.0 >= now.from.0 - self.longest, "{song:?} {now:?}");
            count("goes round");
        } else {
            let waiting = self.stage.waiting();
            let there = |act: &Act| matches!(act, Act::Loop(loops) if loops.starts());
            let goes_there = waiting.iter().any(|line| line.acts.iter().any(there));
            // Or it's turned off by then, which takes the place of going there. Off at a later bar doesn't.
            let sound = self.stage.sound();
            let next = self.course().moment(When::Bar, None, sound, &self.launched);
            let next = next.unwrap().unwrap();
            let off = |act: &Act| matches!(act, Act::Loop(loops) if !loops.starts());
            let goes_off = waiting.iter().any(|line| {
                line.lands.is_some_and(|at| at.running <= next) && line.acts.iter().any(off)
            });
            assert!(goes_there || goes_off, "{waiting:?}");
            count("its bars moved away from the song");
        }
    }

    /// The bars that are said to come next are the ones that do, if nothing that lands on the way moves the bars.
    fn the_next_bars_come(&self, counts: &mut Counts) {
        let waiting = self.stage.waiting();
        let moves_bars = |line: &Waiting| {
            let facts = |n| self.change(n).facts.iter().map(Fact::id);
            let time = |id: Id| [Kind::Tempo, Kind::Signature].contains(&id.kind());
            line.asked == When::Loop
                || !line.is_cue && facts(line.number).any(time)
                || line
                    .acts
                    .iter()
                    .any(|act| matches!(act, Act::Launch { .. }))
        };
        if !self.stage.is_playing() || waiting.iter().any(moves_bars) {
            return;
        }
        for bar in follows(&self.stage).iter().filter(|bar| bar.waits) {
            let what = "the next bars come by something that waits";
            *counts.entry(what.into()).or_default() += 1;
            assert!(bar.goes, "{bar:?}");
        }
    }

    fn check_asked(&mut self, asked: &Asked, ask: &Ask, counts: &mut Counts) {
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let now = self.stage.now();
        let landed = asked.landed.iter().flat_map(|l| &l.edits);
        let itself = landed.clone().any(|n| *n == asked.number);
        assert_eq!(itself, asked.waiting.is_none());
        if ask.when == Some(When::Now) {
            self.now.insert(asked.number);
        }
        if let Some(waiting) = &asked.waiting {
            if ask.person && waiting.held {
                // Rule 1, except for rule 6.
                assert!(!waiting.loading.is_empty(), "{waiting:?}");
                count("a person's waited for a recording");
            }
            if waiting.lands.is_none() && !waiting.held {
                assert!(matches!(ask.when, Some(When::AtBar(_))));
                count("nowhere while going round");
            }
            assert!(waiting.lands.is_none_or(|at| at.running > now.running));
        } else if !ask.person && self.stage.is_playing() && ask.when.is_none() {
            let line = self.stage.time_map().next(Line::Bar, now.song);
            if line > now.song {
                count("landed at once: nobody can hear it");
            }
        }
        self.landed_now(asked.landed.as_ref(), counts);
    }

    /// What should be sounding, and whether it is.
    fn landed_now(&mut self, landed: Option<&Landed>, counts: &mut Counts) {
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let Some(now) = landed else { return };
        if traces() {
            println!(
                "=== step landed {:?} edits {:?} cues {:?} {}",
                now.at,
                now.edits,
                now.cues,
                short(&now.facts, 600)
            );
        }
        self.note_landed(&now.edits, &[]);
        for cue in &now.cues {
            self.lands_once(*cue);
            self.cued.remove(cue);
            count("a cue landed");
        }
        let clips = plain(self.stage.sound());
        let lost = self.performed(now, clips);
        for _ in &lost {
            count("a person's went before an agent's");
        }
        let earlier = self.landed.clone();
        for number in &now.edits {
            assert!(self.landed.insert(*number), "it lands once");
            assert!(!self.gone.contains(number));
            self.when.push((self.played, *number));
        }
        self.sounds_right();
        let before = self.sounding(&earlier).unwrap();
        let used = files_for(&before, &plain(self.stage.sound()));
        assert!(used.is_subset(&self.loaded), "it can't be heard yet");
        let news = self.take_news();
        let told = news.iter().filter_map(|one| match &one.what {
            Told::PersonsTrack {
                track, by, rest, ..
            } => {
                assert!(*by == self.people[0] && !rest, "{one:?}");
                Some((one.to.clone(), one.number, *track))
            }
            _ => None,
        });
        assert_eq!(told.collect::<BTreeSet<_>>(), lost, "each agent is told");
        let mut forward: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        for told in &news {
            // A launch brings forward what makes its clip.
            if let Told::CameForward { because } = told.what
                && self.stage.song().change(because).is_some()
            {
                forward.entry(because).or_default().insert(told.number);
                let who = [told.number, because].map(|n| self.change(n).by.who.clone());
                for who in who {
                    let same = |n: &News| n.to == who && n.what == told.what;
                    assert!(news.iter().any(same), "both are told");
                }
            }
        }
        for (person, others) in &forward {
            assert_eq!(self.change(*person).by.who, self.people[0]);
            count(match others.len() {
                1 => "a person's brought forward 1",
                _ => "a person's brought forward more",
            });
        }
        // Only what was needed came: without any one of them, it wouldn't have fitted.
        if let [(person, others)] = &forward.iter().collect::<Vec<_>>()[..]
            && now.edits.len() == others.len() + 1
        {
            for other in *others {
                let mut without = (*others).clone();
                without.remove(other);
                without.insert(**person);
                let ready = self.is_ready(&earlier, &without);
                assert!(
                    !ready,
                    "#{other} came for nothing: {forward:?} {:?}",
                    now.edits
                        .iter()
                        .map(|n| self.change(*n))
                        .collect::<Vec<_>>()
                );
            }
        }
        self.told_what_was_heard_early(now, &news, counts);
    }

    /// And not after it was taken back, or another took its place. Nobody asked for one that the stage makes itself.
    fn lands_once(&mut self, cue: u64) {
        assert!(self.did.insert(cue), "it lands once");
        let waited = self.cues.remove(&cue);
        assert!(waited || !self.acts.contains_key(&cue), "it still waited");
    }

    /// What each track plays by the cues that landed. The last of them wins, but on a track that a person's is about, an
    /// agent's does nothing. Gives those agents, with the number of their cue and the track.
    /// `sounding`: the song as it's heard once this has landed.
    fn performed(&mut self, now: &Landed, sounding: Plain) -> BTreeSet<(Who, u64, Id)> {
        // One it made itself only turns on the loop there is, and isn't among these.
        let acts = |cue: &u64| Some((*cue, self.acts.remove(cue)?));
        let all: Vec<_> = now.cues.iter().filter_map(acts).collect();
        let person = self.people[0].clone();
        let clips = [sounding, plain(self.stage.song().records())];
        let of = |clips: &Plain, act: &Act| match act {
            Act::Launch { clip } => clips.get(clip)?.get("in")?.id(),
            Act::Silence { track } => Some(*track),
            Act::Back { track } => *track,
            _ => None,
        };
        // An agent's clip needn't be ready yet.
        let about = |act: &Act| of(&clips[0], act).or_else(|| of(&clips[1], act));
        let at_once = std::mem::take(&mut self.at_once);
        let theirs = all.iter().filter(|(_, (who, _))| *who == person);
        let theirs = theirs.flat_map(|(_, (_, acts))| acts).chain(&at_once);
        let theirs = theirs.filter_map(|act| of(&clips[0], act));
        let theirs: BTreeSet<Id> = theirs.collect();
        let mut lost = BTreeSet::new();
        for (cue, (who, mut acts)) in all {
            if who != person {
                acts.retain(
                    |act| match about(act).filter(|track| theirs.contains(track)) {
                        Some(track) => {
                            lost.insert((who.clone(), cue, track));
                            false
                        }
                        None => true,
                    },
                );
            }
            self.does(&who, &acts, now.at.running, &clips[0]);
        }
        lost
    }

    /// `clips`: what was sounding then.
    fn does(&mut self, who: &Who, acts: &[Act], since: Ticks, clips: &Plain) {
        let by = who.clone();
        for act in acts {
            match *act {
                Act::Play { .. }
                | Act::Stop
                | Act::GiveBack { .. }
                | Act::AutomationOn { .. }
                | Act::Ramp { .. }
                | Act::EndRamp { .. }
                // Those are in tempo.rs.
                | Act::RampTempo { .. }
                | Act::EndTempoRamp
                | Act::GiveTempoBack
                | Act::StartPlayer { .. }
                | Act::EndPlayer { .. }
                // No session here solos anything: those are in log.rs and solo.rs.
                | Act::Solo { .. }
                | Act::Unsolo { .. }
                | Act::Restart { .. } => {}
                Act::Loop(Loops::These { from, to }) => self.chosen = Some(((from, to), true)),
                Act::Loop(Loops::Remove) => self.chosen = None,
                Act::Loop(what) => {
                    let on = what == Loops::On;
                    self.chosen = self.chosen.map(|(chosen, _)| (chosen, on));
                }
                Act::Launch { clip } => {
                    if let Some(track) = clips.get(&clip).and_then(|clip| clip.get("in")?.id()) {
                        let by = by.clone();
                        let plays = OnTrack::Clip { clip, since, by };
                        self.launched.insert(track, plays);
                    }
                }
                // Whoever stopped it first is who did.
                Act::Silence { track } => match self.launched.get(&track) {
                    Some(OnTrack::Nothing { .. }) => {}
                    _ => drop(
                        self.launched
                            .insert(track, OnTrack::Nothing { by: by.clone() }),
                    ),
                },
                Act::Back { track: Some(track) } => drop(self.launched.remove(&track)),
                Act::Back { track: None } => self.launched.clear(),
            }
        }
    }

    /// If an undo brought back the value that something waiting sets, both are told.
    fn told_what_was_heard_early(&self, now: &Landed, news: &[News], counts: &mut Counts) {
        let undoes = |n: &&u64| !self.change(**n).undoes.is_empty();
        for undo in now.edits.iter().filter(undoes) {
            for fact in &self.change(*undo).facts {
                let Fact::Set {
                    id,
                    field,
                    now: Some(value),
                    ..
                } = fact
                else {
                    continue;
                };
                let same = |f: &Fact| match f {
                    Fact::Set {
                        id: of,
                        field: at,
                        now,
                        ..
                    } => (of, at) == (id, field) && now.as_ref() == Some(value),
                    _ => false,
                };
                if !now.facts.iter().any(same) || now.edits.len() > 1 {
                    continue;
                }
                for waiting in self.stage.waiting().iter().filter(|w| !w.is_cue) {
                    let early = waiting.number < *undo
                        && self.change(waiting.number).facts.iter().any(same);
                    if early {
                        *counts.entry("heard early".into()).or_default() += 1;
                        let what = Told::HeardEarly { because: *undo };
                        for who in [&waiting.who, &self.change(*undo).by.who] {
                            let told = News {
                                to: who.clone(),
                                number: waiting.number,
                                what: what.clone(),
                            };
                            assert!(news.contains(&told), "{told:?}");
                        }
                    }
                }
            }
        }
    }
}

impl Session {
    /// The same for everything asked until something changes, and working it out takes most of the time.
    fn known(&self, landed: &BTreeSet<u64>) -> Rc<Known> {
        let changes = self.stage.song().since(0).count();
        let same = |k: &&Rc<Known>| {
            (k.changes, k.gone) == (changes, self.gone.len()) && k.landed == *landed
        };
        if let Some(known) = self.known.borrow().as_ref().filter(same) {
            return known.clone();
        }
        let known = Rc::new(Known {
            changes,
            gone: self.gone.len(),
            landed: landed.clone(),
            made_on: made_on(self.stage.song(), &self.gone),
            sounding: self.sounding(landed),
        });
        *self.known.borrow_mut() = Some(known.clone());
        known
    }

    /// What would sound if these landed too, if that's a valid song.
    fn with(&self, landed: &BTreeSet<u64>, more: &BTreeSet<u64>) -> Option<Plain> {
        let all = landed | more;
        let known = self.known(landed);
        let (before, made_on) = (known.sounding.as_ref().ok()?, &known.made_on);
        for number in more {
            // One that's brought back can't be there twice: the old one goes first.
            let facts = &self.change(*number).facts;
            let twice = facts.iter().zip(&made_on[number]).any(|(fact, on)| {
                let there = matches!(fact, Fact::Made(..)) && before.contains_key(&fact.id());
                let settled = || {
                    let since = all.range(number + 1..).map(|n| &self.change(*n).facts);
                    let mut since = since.flatten().filter(|f| f.id() == fact.id());
                    since.any(|f| !matches!(f, Fact::Set { .. }))
                };
                there && !all.contains(&on.copy) && !settled()
            });
            // The second part of a clip that was cut has what was waiting on that clip.
            let too_soon = facts.iter().any(|fact| {
                let on_it = matches!(fact, Fact::Made(..)).then(|| self.parts.get(&fact.id()));
                let mut on_it = on_it.flatten().into_iter().flatten();
                on_it.any(|n| !all.contains(n) && self.is_to_come(landed, *n))
                    && !self.is_settled(&all, *number, fact)
            });
            // Removing a clip waits for as long as what was cut from it does.
            let silent = facts.iter().any(|fact| {
                self.goes_before_its_part(landed, &all, *number, fact)
                    && !self.is_settled(&all, *number, fact)
            });
            if twice || too_soon || silent {
                return None;
            }
        }
        let changes = self.stage.song().since(0);
        let changes = changes.filter(|c| all.contains(&c.number));
        let song = replay(&self.start, changes, made_on).ok()?;
        check(&song, &self.start).is_ok().then_some(song)
    }

    /// Whether this removes a clip, and not a second part that was cut from it before, which is still to be made and has something
    /// that waits. `all`: `landed`, and what lands with this.
    fn goes_before_its_part(
        &self,
        landed: &BTreeSet<u64>,
        all: &BTreeSet<u64>,
        number: u64,
        fact: &Fact,
    ) -> bool {
        let Fact::Gone(clip, _) = fact else {
            return false;
        };
        let mut parts = self.cut_from.iter().filter(|(_, of)| *of == clip);
        parts.any(|(part, _)| {
            let is = |f: &&Fact| f.id() == *part;
            let mut own = self.change(number).facts.iter().filter(is);
            let goes_too = own.any(|f| matches!(f, Fact::Gone(..)));
            let mut waits = self.parts[part].iter();
            let waits = waits.any(|n| self.is_to_come(landed, *n));
            let mut changes = self.stage.song().since(0);
            !goes_too
                && waits
                && changes.any(|c| {
                    let mut makes = c.facts.iter().filter(is);
                    c.number < number
                        && !all.contains(&c.number)
                        && !self.gone.contains(&c.number)
                        && makes.any(|f| {
                            matches!(f, Fact::Made(..)) && !self.is_settled(all, c.number, f)
                        })
                })
        })
    }

    fn fits(&self, landed: &BTreeSet<u64>, more: &BTreeSet<u64>) -> bool {
        self.with(landed, more).is_some()
    }

    /// Whether they fit, and every recording is loaded.
    fn is_ready(&self, landed: &BTreeSet<u64>, more: &BTreeSet<u64>) -> bool {
        let song = self.with(landed, more);
        song.is_some_and(|song| {
            let known = self.known(landed);
            let before = known.sounding.as_ref().unwrap();
            files_for(before, &song).is_subset(&self.loaded)
        })
    }

    fn sounding(&self, landed: &BTreeSet<u64>) -> Result<Plain, String> {
        let song = self.stage.song();
        let changes = song.since(0).filter(|c| landed.contains(&c.number));
        replay(&self.start, changes, &made_on(song, &self.gone))
    }

    fn sounds_right(&self) {
        let expected = self.sounding(&self.landed).unwrap();
        let sound = plain(self.stage.sound());
        for id in sound.keys().chain(expected.keys()) {
            let about = || {
                let all = self.stage.song().since(0);
                let touches = all.filter(|c| c.facts.iter().any(|f| f.id() == *id));
                let each = touches.map(|c| {
                    let landed = self.landed.contains(&c.number);
                    let facts = c.facts.iter().filter(|f| f.id() == *id);
                    let facts: Vec<_> = facts.collect();
                    format!(
                        "#{} landed {landed} gone {} undoes {:?}: {facts:?}",
                        c.number,
                        self.gone.contains(&c.number),
                        c.undoes
                    )
                });
                each.collect::<Vec<_>>().join("\n")
            };
            assert_eq!(sound.get(id), expected.get(id), "{id}\n{}", about());
        }
        self.stage.sound().check().unwrap();
        assert!(*self.stage.time_map() == time_map(self.stage.sound()));
        check(&sound, &self.start).unwrap();
    }

    /// A moment that was is found in one go as it is entry by entry, from now and from another moment that was. No dice: the
    /// sessions stay what they were.
    fn goes_back_both_ways(&self, counts: &mut Counts) {
        let reach = self.stage.log_goes_back_to();
        for (at, sets) in self.sets.iter().filter(|(at, _)| *at >= reach) {
            assert_eq!(common::was_set_at(&self.stage, *at), *sets, "at {at:?}");
            let theirs = |by| matches!(by, SetBy::Player(_) | SetBy::Left);
            let theirs = sets.values().filter(|(by, ..)| theirs(*by)).count();
            *counts
                .entry("a player had a setting, and that was found again".into())
                .or_default() += theirs as u64;
        }
        let now = self.stage.then();
        let from = self.stage.log_goes_back_to().0;
        let long = now.at.0 - from;
        let (mut on, mut by_entry) = (Some(now.clone()), Some(now.clone()));
        for part in [7, 5, 2, 0] {
            let at = Ticks(from + long * part / 8);
            by_entry = by_entry.and_then(|then| then.back_to_step_by_step(&self.stage, at));
            on = on.and_then(|then| then.back_to(&self.stage, at));
            let straight = now.clone().back_to(&self.stage, at);
            for then in [&on, &straight] {
                let (Some(then), Some(right)) = (then, &by_entry) else {
                    assert!(then.is_none() && by_entry.is_none(), "one way, at {at:?}");
                    continue;
                };
                assert_eq!(then.refused, 0, "in one go was refused, at {at:?}");
                assert_eq!((then.at, then.course), (right.at, right.course));
                assert_eq!(then.tracks, right.tracks, "at {at:?}");
                assert_eq!(then.players, right.players, "at {at:?}");
                assert_eq!(plain(&then.sound), plain(&right.sound), "at {at:?}");
                then.sound.check().unwrap();
            }
            if straight.is_some_and(|then| then.left_out > 0) {
                *counts
                    .entry("went back past what came and went".into())
                    .or_default() += 1;
            }
        }
        let again = |number: &u64| {
            let mut undone = self.change(*number).undoes.iter();
            undone.any(|undone| !self.change(*undone).undoes.is_empty())
        };
        if by_entry.is_some() && self.landed.iter().any(again) {
            *counts
                .entry("went back past an undo of an undo".into())
                .or_default() += 1;
        }
    }

    /// What landed without what players do, which is worked out apart from this.
    fn but_for_players(&self, landed: Vec<Landed>) -> Vec<Landed> {
        if self.players.is_none() {
            return landed;
        }
        let each = landed.into_iter().map(|one| Landed {
            loops: vec![],
            afresh: vec![],
            ..one
        });
        let is_theirs = |one: &Landed| {
            one.edits.is_empty() && one.cues.is_empty() && one.turn.is_none() && !one.goes_round
        };
        each.filter(|one| !is_theirs(one)).collect()
    }

    /// Someone makes, starts or stops a player now and then, and the song plays on a little at a time, as dawai has it.
    fn has_players(&mut self, counts: &mut Counts) {
        let Some(mut dice) = self.players.take() else {
            return;
        };
        // While they're taken out, nothing would leave them out of what lands.
        self.players = Some(dice.clone());
        if dice.one_in(3) {
            self.some_player(&mut dice, counts);
        }
        self.gives_loops(&mut dice, counts);
        for _ in 0..dice.whole(0, 8) {
            if self.stage.is_playing() {
                self.plays_to(self.played + dice.whole(1, 400) * 32, counts);
            }
            self.gives_loops(&mut dice, counts);
        }
        self.players = Some(dice);
    }

    fn some_player(&mut self, dice: &mut Dice, counts: &mut Counts) {
        let sound = self.stage.sound();
        let all: Vec<Id> = sound.of(Kind::Player).map(|(id, _)| id).collect();
        let who = dice.whole(0, 2) as usize;
        let by = By::new(&self.people[who], 0, 1);
        let ask = match who {
            0 => Ask::person(by),
            _ => Ask::agent(by),
        };
        let when = [When::Now, When::Beat, When::Bar][dice.whole(0, 2) as usize];
        if all.len() < 2 || dice.one_in(8) {
            // Mostly one that's heard now.
            let now = self.stage.now().song;
            let plays = |clip: &Record| {
                let time = |field| clip.get(field).and_then(Value::time).unwrap_or(Ticks(-1));
                (time("at").0..time("at").0 + time("for").0).contains(&now.0)
            };
            let clips = sound.of(Kind::Clip);
            let (heard, others): (Vec<_>, Vec<_>) = clips.partition(|(_, clip)| plays(clip));
            let some = match heard.is_empty() || dice.one_in(4) {
                true => others,
                false => heard,
            };
            let Some(clip) = dice.pick(some.into_iter().map(|(id, _)| id).collect::<Vec<_>>())
            else {
                return;
            };
            let seed = dice.whole(1, 99);
            let loud = self.some_loud(dice).filter(|_| dice.one_in(3));
            let on = match loud {
                Some(node) => node,
                None if dice.one_in(2) => Id::SONG,
                None => clip,
            };
            let steps = self.stage.make_steps(|song| {
                let mut fields: Vec<(&str, Value)> = vec![
                    ("name", "Gaps".into()),
                    ("on", on.into()),
                    ("code", format!("// {seed}").into()),
                    ("seed", seed.into()),
                    ("by", "Agent".into()),
                ];
                fields.extend(loud.map(|_| ("setting", "level".into())));
                vec![Step::make(song.new_id(Kind::Player), fields)]
            });
            self.asks(steps, ask.at(When::Now), counts);
            return;
        }
        let player = dice.pick(all).unwrap();
        if dice.one_in(3)
            && let Some(node) = self.some_loud(dice)
        {
            let setting = "level".to_string();
            if dice.one_in(2) {
                let back = vec![Act::GiveBack { node, setting }];
                self.cues_it(back, ask.at(when), None);
            } else {
                let to = dice.whole(-50, 0) as f64;
                let ask = Ask::person(By::new(&self.people[0], 0, 1));
                self.asks(vec![Step::set(node, "set.level", to)], ask, counts);
            }
            return;
        }
        let act = match dice.whole(1, 4) {
            1 => Act::EndPlayer { player },
            _ => Act::StartPlayer { player },
        };
        self.cues_it(vec![act], ask.at(when), Some(player));
    }

    /// The last thing that waits can be hours away, with every loop of a player in between.
    fn stops_players(&mut self) {
        for (player, is) in self.stage.players() {
            if matches!(is, PlayerIs::Running { .. } | PlayerIs::Starting { .. }) {
                let ask = Ask::person(By::new(&self.people[0], 0, 1)).at(When::Now);
                self.cues_it(vec![Act::EndPlayer { player }], ask, None);
                let is = self.stage.player(player);
                assert!(matches!(is, PlayerIs::Ended { .. }), "{is:?}");
            }
        }
    }

    /// Some loops come at once, some later or never in time, and some go wrong.
    fn gives_loops(&mut self, dice: &mut Dice, counts: &mut Counts) {
        // Random edits make players on settings too, and some of those edits still wait.
        let copies = [self.stage.sound(), self.stage.song().records()];
        let own = copies.into_iter().flat_map(|song| song.of(Kind::Player));
        let own = own.filter_map(|(_, player)| {
            let setting = player.get("setting")?.text()?.to_string();
            Some((player.get("on")?.id()?, setting))
        });
        self.gave.extend(own);
        loop {
            let asked = self.stage.loops_to_run();
            if asked.is_empty() {
                break;
            }
            // Some players are slow by nature, and some do things wrong.
            let nature = |code: &str| code.bytes().last().unwrap_or(0) % 5;
            let sound = self.stage.sound();
            // It can be a track that an edit is still to add or rename. If it isn't clear which, none is given notes.
            let copies = [sound, self.stage.song().records()];
            let named = |name: &str| {
                let is_it =
                    |song: &Records, id: &Id| song.name(*id) == Some(name) && *id != Id::MAIN;
                let find = |song: &Records| {
                    let mut all = song.of(Kind::Track).map(|(id, _)| id);
                    all.find(|id| is_it(song, id))
                };
                let [one, other] = copies.map(find);
                let is_clear = one.is_none() || other.is_none() || one == other;
                Some((one.or(other).filter(|_| is_clear)?, name.to_string()))
            };
            let is_clear = |ask: &players::Ask, name: &str| {
                let all = ask.tracks.iter();
                let same = all.filter(|(one, _)| one.to_lowercase() == name.to_lowercase());
                same.count() == 1
            };
            let asked: Vec<ToCome> = asked
                .into_iter()
                .map(|(id, ask)| ToCome {
                    id,
                    nature: nature(&ask.code),
                    n: ask.n,
                    to: match ask.to {
                        To::Clip(_) => Wants::Clip,
                        To::Setting => Wants::Setting,
                        To::Song => {
                            let names = ask.tracks.iter().map(|(name, _)| name.as_str());
                            let names = names.filter(|name| is_clear(&ask, name));
                            Wants::Song(names.filter_map(named).collect())
                        }
                    },
                })
                .collect();
            self.to_come.extend(asked);
            for one in std::mem::take(&mut self.to_come) {
                let ToCome { id, nature, n, .. } = one;
                let note = |at: i64| Note {
                    at: at as f64 / 4.0,
                    pitch: 40.0 + n as f64 % 40.0,
                    length: 0.5,
                    velocity: 90.0,
                };
                let failed = |message: &str| Stopped::Failed {
                    message: message.into(),
                    line: None,
                };
                let went = match dice.whole(1, 40) {
                    1..=5 => {
                        self.to_come.push(one);
                        continue;
                    }
                    6..=38 if n > 1 && nature == 1 => Err(Stopped::OutOfTime {
                        message: "it used 50 ms".into(),
                        line: None,
                    }),
                    6..=25 if nature == 2 && n > 1 => Err(failed("x is not defined")),
                    6..=12 if nature == 2 => Err(failed("x is not defined")),
                    _ if matches!(one.to, Wants::Setting) => Ok(Gave {
                        value: Some(a_level(dice)),
                        ..Gave::default()
                    }),
                    _ if let Wants::Song(tracks) = &one.to => {
                        let some = tracks.iter().filter(|_| dice.one_in(2));
                        let tracks = some.map(|(track, name)| {
                            let (pitch, velocity) = marks(*track);
                            let note = |at: i64| Note {
                                at: at as f64 * 1.5,
                                pitch: pitch.into(),
                                length: 1.0,
                                velocity: velocity.into(),
                            };
                            (name.clone(), (0..8).map(note).collect())
                        });
                        Ok(Gave {
                            tracks: tracks.collect(),
                            set: self.some_level(dice),
                            ..Gave::default()
                        })
                    }
                    _ => {
                        let set = self.some_level(dice);
                        let only_sets = !set.is_empty() && dice.one_in(2);
                        let notes = (0..dice.whole(0, 3)).map(note).collect();
                        Ok(Gave {
                            notes: (!only_sets).then_some(notes),
                            set,
                            ..Gave::default()
                        })
                    }
                };
                if traces() {
                    println!("=== step came {:?} {}", self.stage.now(), short(&went, 400));
                }
                let landed = self.stage.loop_came(id, went);
                self.landed_now(landed.as_ref(), counts);
            }
        }
        self.players_are_right(counts);
        self.players_on_the_song_are_right(counts);
        self.players_settings_are_right(counts);
    }

    /// What a loop gives for the level of one node that sounds, or nothing.
    fn some_level(&mut self, dice: &mut Dice) -> Vec<(String, Moves)> {
        let loud = self.some_loud(dice).filter(|_| dice.one_in(2));
        self.gave.extend(loud.map(|node| (node, "level".into())));
        let set = loud.map(|node| (format!("{node}.level"), a_level(dice)));
        set.into_iter().collect()
    }

    /// One of the first few, so that several want the same.
    fn some_loud(&self, dice: &mut Dice) -> Option<Id> {
        let nodes = self.stage.sound().of(Kind::Node);
        let loud = nodes.filter(|(_, node)| node.get("is") == Some(&"loud".into()));
        dice.pick(loud.map(|(id, _)| id).take(3).collect::<Vec<_>>())
    }

    /// Of the players that give a value for a setting at most one is heard, and that's the one that has it. If its loop came with
    /// one value for all of it, that's what the translator is told.
    fn players_settings_are_right(&self, counts: &mut Counts) {
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let lines = self.stage.settings();
        let mut heard = BTreeMap::new();
        for (player, is) in self.stage.players() {
            let all = self.stage.settings_of(player);
            let in_loop = match is {
                PlayerIs::Running { in_loop, .. } => in_loop,
                // It can be one that runs and was started again. Until that has begun, it goes on.
                PlayerIs::Starting { .. } => None,
                _ => {
                    assert!(all.is_empty(), "{all:?}");
                    continue;
                }
            };
            for (node, setting, how) in all {
                let mut its = lines
                    .iter()
                    .filter(|l| (l.node, &l.setting) == (node, &setting));
                let line = its.next();
                match how {
                    PlayersSetting::Heard => {
                        let runs = matches!(self.stage.player(player), PlayerIs::Running { .. });
                        assert!(in_loop.is_some() || !runs, "a loop plays");
                        let line = line.expect("it has a line");
                        assert_eq!(line.line.by, Taker::Player { player });
                        count("a player moves a setting");
                        if let Some(one) = &in_loop
                            && let LoopPlays::Given(gave) = &one.plays
                            && one.began.running < self.stage.now().running
                            && one.put_right.is_empty()
                            && let Some(Moves::To(Setting::Number(x))) = gave
                                .value
                                .as_ref()
                                .or(gave.set.first().map(|(_, moves)| moves))
                        {
                            let IsSet::Loop { points, .. } = &line.is else {
                                panic!("{line:?}");
                            };
                            assert_eq!(points[0].1, (*x).into());
                        }
                        assert_eq!(heard.insert((node, setting), player), None);
                    }
                    PlayersSetting::GivenBack { .. } => count("a player leaves a setting alone"),
                    PlayersSetting::Held { by } => {
                        assert_eq!(line.map(|l| &l.line.who), Some(&by));
                        count("a hand has what a player gives");
                    }
                    PlayersSetting::Other(_) => count("a newer player has a setting"),
                    PlayersSetting::IsGone => {}
                }
            }
        }
        for line in lines {
            if let Taker::Player { player } = line.line.by {
                assert_eq!(heard.get(&(line.node, line.setting)), Some(&player));
            }
        }
    }

    /// Whoever runs is there, and has its clip for itself. What the translator is told is what plays.
    fn players_are_right(&mut self, counts: &mut Counts) {
        let players = self.stage.players();
        let were = std::mem::replace(&mut self.were, players.clone());
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let sound = self.stage.sound();
        let performed = self.stage.performed(Ticks(0));
        let now = self.stage.now();
        let tracks = self.stage.tracks().into_iter();
        let launched = tracks.filter(|one| matches!(one.plays, OnTrack::Clip { .. }));
        let launched: BTreeSet<Id> = launched.map(|one| one.track).collect();
        let mut taken = BTreeSet::new();
        for (player, is) in players {
            let on = sound.value(player, "on").and_then(|on| on.id()).unwrap();
            let is_on_a_setting = on.kind() == Kind::Node;
            let changed = !were.contains(&(player, is.clone()));
            match is {
                PlayerIs::Running { in_loop, .. } => {
                    let setting = sound.value(player, "setting").filter(|_| is_on_a_setting);
                    let setting = setting.map(|setting| setting.to_string());
                    let is_first = taken.insert((on, setting));
                    assert!(is_first || on == Id::SONG, "two run on {on}");
                    let Some(one) = in_loop else { continue };
                    assert!(one.n > 0 && one.began.running <= now.running);
                    if is_on_a_setting {
                        // An edit can have put it there in the middle of a clip's loop.
                        if let LoopPlays::Given(gave) = one.plays
                            && gave.value.is_some()
                        {
                            count("a setting's own player has a loop");
                        }
                        continue;
                    }
                    if on == Id::SONG {
                        continue; // see `players_on_the_song_are_right`
                    }
                    let track = sound.get(on).and_then(|clip| clip.owner()).unwrap();
                    let given = performed.players.get(&track);
                    let given = given.and_then(|by| by.given.as_ref());
                    match one.plays {
                        LoopPlays::Given(gave) if gave.notes.is_none() => {
                            assert!(given.is_none_or(|given| given.clip.is_none()));
                            if given.is_some() {
                                count(
                                    "a player on the song gives notes where a clip's own only gives settings",
                                );
                            }
                        }
                        LoopPlays::Given(gave) => {
                            let given = given.unwrap();
                            assert_eq!(given.clip, Some(on));
                            // If it came partway through, what had begun before stays in. From here on they're its own.
                            let into = match launched.contains(&track) {
                                true => now.running.0 - given.from.0,
                                false => now.song.0 - given.from.0,
                            };
                            let to_come = |at: &i64| *at >= into;
                            let last = given.long.0 - 1;
                            let its = gave.notes.iter().flatten();
                            let its = its.map(|note| ((note.at * 960.0) as i64).min(last));
                            let played = given.notes.iter().map(|note| note.at.0);
                            let its: Vec<i64> = its.filter(to_come).collect();
                            assert_eq!(played.filter(to_come).collect::<Vec<_>>(), its);
                            count("a player's loop is heard");
                        }
                        LoopPlays::Written => count("a player's loop wasn't there in time"),
                        LoopPlays::WrittenYet | LoopPlays::WrittenBehind => {}
                    }
                }
                PlayerIs::Ended { how, at } if changed => {
                    assert!(at.running <= now.running);
                    count(match how {
                        Ended::By(_) => "a player was stopped by someone",
                        Ended::TookOver(_) => "a player took over from another",
                        Ended::Failed { .. } => "a player failed",
                        Ended::DidntStart(_) => "a player didn't start",
                        Ended::Late | Ended::OutOfTime => "a player was late three times",
                    });
                }
                _ => {}
            }
        }
    }

    /// On each track that isn't stopped, somebody is heard if any on the song gives it notes, unless one that's late can have it or
    /// its clip has a player of its own.
    fn players_on_the_song_are_right(&mut self, counts: &mut Counts) {
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let sound = self.stage.sound();
        let performed = self.stage.performed(Ticks(0));
        // What each gives now, by its marks. Nothing for one that isn't ready.
        let mut ready: BTreeSet<(u8, u8)> = BTreeSet::new();
        let mut is_one_late = false;
        // While one starts again, nothing is told of its loop, and that plays on.
        let mut is_one_starting = false;
        let mut own: BTreeSet<Id> = BTreeSet::new();
        for (player, is) in self.stage.players() {
            let on = sound.value(player, "on").and_then(|on| on.id()).unwrap();
            is_one_starting |= matches!(is, PlayerIs::Starting { .. });
            let PlayerIs::Running {
                in_loop: Some(one), ..
            } = is
            else {
                continue;
            };
            match one.plays {
                LoopPlays::Given(gave) if on == Id::SONG => {
                    let firsts = gave.tracks.iter().map(|(_, notes)| &notes[0]);
                    ready.extend(firsts.map(|one| (one.pitch as u8, one.velocity as u8)));
                }
                _ if on == Id::SONG => is_one_late = true,
                LoopPlays::Given(gave) if gave.notes.is_none() => {}
                _ => own.extend(sound.get(on).and_then(|clip| clip.owner())),
            }
        }
        for one in self.stage.tracks() {
            let given = performed.players.get(&one.track);
            let given = given.and_then(|by| by.given.as_ref());
            // The engine refuses a whole plan for less, whoever's notes they are.
            let places = given.iter().flat_map(|given| given.notes.iter());
            let places: Vec<i64> = places.map(|note| note.at.0).collect();
            assert!(places.is_sorted() && places.first().is_none_or(|at| *at >= 0));
            let given = given.filter(|given| given.clip.is_none());
            let gives = ready.contains(&marks(one.track)) && one.track != Id::MAIN;
            if matches!(one.plays, OnTrack::Nothing { .. }) || one.is_gone {
                assert!(given.is_none(), "{} is stopped", one.track);
            } else if let Some(given) = given {
                assert!(gives || is_one_starting, "nobody gives {} notes", one.track);
                // If it came partway through, what had begun before stays in.
                let is_its =
                    |note: &&translator::Note| (note.key, note.velocity) == marks(one.track);
                let mut rest = given.notes.iter().skip_while(|note| !is_its(note));
                assert!(rest.all(|note| is_its(&note)), "{given:?}");
                count("a player on the song is heard on a track");
            } else if gives && !own.contains(&one.track) {
                assert!(
                    is_one_late || is_one_starting,
                    "{} should be a player's",
                    one.track
                );
                count("a late player on the song keeps a track");
            }
        }
    }

    /// Mostly something recent.
    fn some_change(&mut self) -> Option<u64> {
        let far = if self.dice.one_in(3) { 100 } else { 8 };
        let song = self.stage.song();
        let all: Vec<u64> = song.since(0).rev().take(far).map(|c| c.number).collect();
        self.dice.pick(all)
    }

    fn undo(&mut self, counts: &mut Counts) {
        let (Some(number), mut ask) = (self.some_change(), self.ask()) else {
            return;
        };
        if rule("d") && self.stage.waiting().iter().any(|w| w.number == number) {
            return;
        }
        self.in_order(&mut ask);
        if traces() {
            println!(
                "=== step undoes {:?} #{number} {}",
                self.stage.now(),
                short(&ask, 400)
            );
        }
        if let Ok(asked) = self.stage.undo(number, ask.clone()) {
            self.note_asked(&asked, &ask);
            if traces() {
                println!(
                    "=== step   is #{} waiting {}",
                    asked.number,
                    short(&asked.waiting, 500)
                );
            }
            self.check_asked(&asked, &ask, counts);
        }
    }

    /// Whether a change is later than another, or was undone and brought back later.
    fn is_since(&self, number: u64, other: u64) -> bool {
        let brings_back = |c: &&Change| {
            let undone = c.undoes.iter().flat_map(|n| &self.change(*n).undoes);
            c.number > other && undone.into_iter().any(|n| *n == number)
        };
        number > other || self.stage.song().since(other).any(|c| brings_back(&c))
    }

    fn cancel(&mut self, counts: &mut Counts) {
        if rule("d") {
            return;
        }
        let Some(waiting) = self.dice.pick(self.stage.waiting()) else {
            return;
        };
        let by = By::new(&self.dice.pick(self.people.clone()).unwrap(), 0, 1);
        self.cancels(waiting, by, counts);
    }

    fn cancels(&mut self, waiting: Waiting, by: By, counts: &mut Counts) {
        if traces() {
            println!(
                "=== step cancels {:?} #{} by {:?}",
                self.stage.now(),
                waiting.number,
                by.who
            );
        }
        let mut held = self.stage.waiting();
        held.retain(|w| w.held);
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let (before, course) = (self.stage.sound().clone(), self.course());
        let result = self.stage.cancel(waiting.number, by.clone());
        let still = |stage: &Stage| stage.waiting().iter().any(|w| w.number == waiting.number);
        let cancelled = match result {
            Ok(cancelled) => cancelled,
            Err(refused) => {
                assert!(still(&self.stage));
                let Refused::Song(refusal) = refused else {
                    panic!("{refused}");
                };
                // It says which later edit needs it.
                let later = |c: &Cause| c.change.is_some_and(|n| self.is_since(n, waiting.number));
                assert!(refusal.causes.iter().any(later), "{refusal}");
                return count("cancelling refused");
            }
        };
        let Some(undo) = cancelled.undo else {
            self.cues.remove(&waiting.number);
            self.cued.remove(&waiting.number);
            return;
        };
        assert_eq!(self.change(undo).undoes, [waiting.number]);
        assert_eq!(self.change(undo).by, by);
        // A cut that waited for it can have a new moment.
        let news = self.stage.clone().take_news();
        self.note_new_moments(&held, &news, &course, &before);
        let landed = cancelled.landed.iter().flat_map(|l| &l.edits);
        let both = landed
            .filter(|n| [waiting.number, undo].contains(n))
            .count();
        if still(&self.stage) || both > 0 {
            self.beside.insert(undo);
            count("cancelled, and both landed");
        } else {
            self.gone.extend([waiting.number, undo]);
            self.when.push((self.played, undo));
            self.when.push((self.played, waiting.number));
            // A cut that only waited for it lands, if it's a person's or was asked for right now. Everything else that was held
            // gets a new moment, which can be this one, right on a line. While the song is paused there are none.
            let course = self.course();
            let is_now = |w: &Waiting| {
                let moment = |asked| course.moment(asked, None, &before, &self.launched);
                // A bar that has gone by becomes the next one.
                let moment = moment(w.asked).or_else(|()| moment(When::Bar));
                matches!(moment, Ok(Some(at)) if at == self.stage.now().running)
            };
            let at_once = |n: &u64| {
                !self.stage.is_playing()
                    || self.change(*n).by.who == self.people[0]
                    || self.now.contains(n)
                    || held.iter().any(|w| w.number == *n && is_now(w))
            };
            let is_cut = |n: &u64| {
                let mut facts = self.change(*n).facts.iter();
                facts.any(|f| match f {
                    Fact::Made(id, _) => self.parts.contains_key(id),
                    Fact::Gone(id, _) => self.cut_from.values().any(|of| of == id),
                    Fact::Set { .. } => false,
                })
            };
            let edits: Vec<u64> = { cancelled.landed.iter() }
                .flat_map(|l| l.edits.clone())
                .collect();
            let cut = edits.iter().any(is_cut);
            // What a person's that lands was waiting for comes with it.
            let brought = |n: &u64| {
                let persons = |w: &&Waiting| self.change(w.number).by.who == self.people[0];
                let landed = held
                    .iter()
                    .filter(|w| !w.is_cue && edits.contains(&w.number));
                landed.filter(persons).any(|w| w.needs.contains(n))
            };
            let late = { held.iter() }
                .find(|w| edits.contains(&w.number) && !at_once(&w.number) && !brought(&w.number));
            assert!(self.missed_some || late.is_none(), "off the bar: {late:?}");
            assert!(
                self.missed_some || cut || *self.stage.sound() == before,
                "nothing heard changes: {:?}",
                cancelled.landed
            );
            count("cancelled, and neither landed");
        }
        self.landed_now(cancelled.landed.as_ref(), counts);
    }

    /// Two notes change places through a third, and the first step of that lands last. Then each of the other two needs
    /// the other one gone first. If a person takes the last step, it lands at once and brings both forward.
    fn swap(&mut self, counts: &mut Counts) {
        let sound = self.stage.sound();
        let notes: Vec<(Id, Id)> = sound
            .of(Kind::Note)
            .filter_map(|(id, r)| Some((r.owner()?, id)))
            .collect();
        let Some((clip, a)) = self.dice.pick(notes.clone()) else {
            return;
        };
        let others = notes.into_iter().filter(|n| n.0 == clip && n.1 != a);
        let Some((_, b)) = self.dice.pick(others) else {
            return;
        };
        let place = |id| {
            let field = |name| self.stage.song().records().get(id)?.get(name).cloned();
            Some((field("at")?, field("pitch")?))
        };
        let (Some(from), Some(to)) = (place(a), place(b)) else {
            return;
        };
        let away = (
            Value::Time(Ticks(self.dice.whole(1, 99_999))),
            from.1.clone(),
        );
        let moves = [(a, away), (b, from), (a, to)];
        let persons = self.performs && self.dice.one_in(2);
        for (n, (id, (at, pitch))) in moves.into_iter().enumerate() {
            let by = By::new(&self.people[1 + n % 2], 0, 1);
            let when = if n == 0 { When::FourBars } else { When::Bar };
            let ask = match n == 2 && persons {
                true => Ask::person(By::new(&self.people[0], 0, 1)),
                false => Ask::agent(by).at(when),
            };
            let steps = vec![Step::set(id, "at", at), Step::set(id, "pitch", pitch)];
            self.asks(steps, ask, counts);
        }
    }

    /// An agent changes something for later. A person changes it too, and undoes that.
    fn turn_back(&mut self, counts: &mut Counts) {
        let nodes: Vec<Id> = self.stage.sound().of(Kind::Node).map(|n| n.0).collect();
        let nodes = nodes.into_iter().filter(|id| {
            let is = |r: &Records| r.get(*id).and_then(|r| r.get("is")) == Some(&"loud".into());
            is(self.stage.song().records())
        });
        let nodes: Vec<Id> = nodes.collect();
        let Some(node) = self.dice.pick(nodes) else {
            return;
        };
        let level = self.dice.whole(-50, -1) as f64;
        let set = |to: f64| vec![Step::set(node, "set.level", to)];
        let [person, agent] = [0, 1].map(|n| By::new(&self.people[n], 0, 1));
        let later = Ask::agent(agent).at(When::FourBars);
        self.asks(set(level), later, counts);
        let Some(turned) = self.asks(set(level + 0.5), Ask::person(person.clone()), counts) else {
            return;
        };
        let ask = Ask::person(person);
        if let Ok(asked) = self.stage.undo(turned, ask.clone()) {
            self.note_asked(&asked, &ask);
            self.check_asked(&asked, &ask, counts);
        }
    }

    fn cue(&mut self) {
        let ask = self.ask();
        let sound = self.stage.sound();
        let about = sound.of(Kind::Clip).chain(sound.of(Kind::Track));
        let about: Vec<Id> = about.map(|(id, _)| id).collect();
        let about = self.dice.pick(about).unwrap();
        let acts = match self.performs && self.dice.one_in(2) {
            false if about.kind() == Kind::Clip => vec![Act::Launch { clip: about }],
            false if about.number() % 2 == 0 => vec![Act::Back { track: Some(about) }],
            false => vec![Act::Silence { track: about }],
            true => match self.dice.whole(1, 7) {
                1 => vec![Act::Stop],
                2 => vec![Act::Play { from: None }],
                3..=5 => vec![Act::Loop(self.some_loops())],
                _ => {
                    let from = Some(Ticks(self.dice.whole(0, 64) * 960));
                    vec![Act::Play { from }]
                }
            },
        };
        let rival = self.rival(&acts, &ask);
        self.cues_it(acts, ask, Some(about));
        if let Some((act, ask, about)) = rival {
            self.cues_it(vec![act], ask, Some(about));
        }
    }

    /// In some sessions a person and an agent want the same track for the same moment.
    fn rival(&mut self, acts: &[Act], ask: &Ask) -> Option<(Act, Ask, Id)> {
        let sound = self.stage.sound();
        let track = match acts[0] {
            Act::Launch { clip } => sound.get(clip)?.owner()?,
            Act::Silence { track } | Act::Back { track: Some(track) } => track,
            _ => return None,
        };
        let on_it = |clip: &Id| sound.get(*clip).and_then(|clip| clip.owner()) == Some(track);
        let clips = sound.of(Kind::Clip).map(|(clip, _)| clip);
        let clips: Vec<Id> = clips.filter(on_it).collect();
        let dice = self.rivals.as_mut()?;
        let (act, about) = match (dice.whole(1, 3), dice.pick(clips)) {
            (1, _) => (Act::Silence { track }, track),
            (2, Some(clip)) => (Act::Launch { clip }, clip),
            _ => (Act::Back { track: Some(track) }, track),
        };
        let by = |n: usize| By::new(&self.people[n], 0, 1);
        let ask_too = match ask.person {
            true => Ask::agent(by(1)),
            false => Ask::person(by(0)),
        };
        Some((act, ask_too.at(ask.when.unwrap_or(When::Bar)), about))
    }

    /// `about`: what it launches, or the track it's for, if it can be.
    fn cues_it(&mut self, acts: Vec<Act>, ask: Ask, about: Option<Id>) {
        if traces() {
            println!(
                "=== step cue {:?} {} {}",
                self.stage.now(),
                short(&acts, 300),
                short(&ask, 300)
            );
        }
        let now = ask.when == Some(When::Now) || (ask.person && ask.when.is_none());
        let when = ask.when;
        let about = about.unwrap_or(Id::MAIN);
        let launches = matches!(acts[..], [Act::Launch { .. } | Act::StartPlayer { .. }]);
        let at_once = now || !launches;
        let who = ask.by.who.clone();
        let was = self.was();
        let is_a_persons = ask.person;
        let asked = match self.stage.cue("launch", acts.clone(), ask) {
            Ok(asked) => asked,
            Err(why) => {
                let is_heard = |id: &Id| self.stage.sound().get(*id).is_some();
                let quiets = |act: &Act| match act {
                    Act::EndPlayer { player } => is_heard(player),
                    Act::Silence { track } | Act::Unsolo { track: Some(track) } => is_heard(track),
                    _ => false,
                };
                let is_wrong = is_a_persons && now && acts.iter().all(quiets);
                assert!(!is_wrong, "it's still heard: {acts:?} {why:?}");
                return;
            }
        };
        if traces() {
            println!(
                "=== step   is #{} waiting {}",
                asked.number,
                short(&asked.waiting, 500)
            );
        }
        for act in &acts {
            match act {
                Act::Launch { .. } => stat("launches", 1),
                Act::StartPlayer { .. } => stat("players started", 1),
                _ => {}
            }
        }
        self.is_for_the_next_time(asked.number, when, &was.0);
        if let (Some(_), [Act::Play { from: Some(to) }]) = (&asked.landed, &acts[..]) {
            assert_eq!(self.stage.now().song, *to);
            self.moved_right(&was);
        }
        if let [Act::Loop(_)] = acts[..] {
            // It can take the place of others that waited, which nobody hears of again.
            let left = self.stage.waiting();
            self.cues
                .retain(|n| left.iter().any(|line| line.number == *n));
            let changed = |l: &Landed| l.goes_round || l.turn.is_some();
            if asked.landed.as_ref().is_some_and(changed) {
                self.moved_right(&was);
            } else if asked.waiting.is_none() {
                // It was like that already, so nothing else gets another moment. At the end of the bars the song can go
                // back now and not on, because it took the place of one that would have turned them off there.
                for line in self.stage.waiting() {
                    let old = was.1.iter().find(|w| w.number == line.number).unwrap();
                    let moment = |line: &Waiting| line.lands.map(|at| (at.running, at.sample));
                    assert_eq!(moment(old), moment(&line));
                }
            }
        }
        let itself = |l: &Landed| l.cues.contains(&asked.number);
        assert_eq!(
            asked.landed.as_ref().is_some_and(itself),
            asked.waiting.is_none()
        );
        match asked.landed {
            Some(landed) if asked.waiting.is_none() => {
                assert!(at_once || self.stage.is_playing());
                let clips = plain(self.stage.sound());
                self.does(&who, &acts, landed.at.running, &clips);
                // What else goes round now, so what waits for `loop` can have another moment. A track also begins afresh when its
                // player stops, and then the same clip still goes round.
                let players = matches!(acts[..], [Act::StartPlayer { .. } | Act::EndPlayer { .. }]);
                if !landed.afresh.is_empty() && landed.edits.is_empty() && !players {
                    self.moved_right(&was);
                }
                if who == self.people[0] {
                    self.at_once = acts;
                }
                // An agent's that still waited for its clip can give way to it.
                let mut others = landed.cues.clone();
                others.retain(|cue| *cue != asked.number);
                self.landed_now(
                    Some(&Landed {
                        cues: others,
                        ..landed
                    }),
                    &mut Counts::new(),
                );
            }
            landed => {
                self.cues.insert(asked.number);
                if launches {
                    self.cued.insert(asked.number, about);
                }
                self.acts.insert(asked.number, (who, acts));
                self.asked.insert(asked.number);
                // What it brought forward, when it has to wait itself.
                self.landed_now(landed.as_ref(), &mut Counts::new());
            }
        }
    }

    fn change_course(&mut self, counts: &mut Counts) {
        match self.dice.whole(1, 6) {
            1 => self.stage.pause(),
            2 | 3 => {
                let to = Ticks(self.dice.whole(0, 64) * 960);
                self.goes(to);
            }
            4 => {
                let what = self.some_loops();
                self.loops(what);
            }
            5 => self.loops(Loops::Off),
            _ => {
                // A new tempo or signature, on the way.
                let ask = self.ask();
                let (kind, field, to) = match self.dice.whole(1, 2) {
                    1 => {
                        let bpm = self.dice.whole(40, 300) as f64;
                        (Kind::Tempo, "bpm", Value::Number(bpm))
                    }
                    _ => {
                        let top = self.dice.whole(1, 9);
                        (Kind::Signature, "top", Value::Whole(top))
                    }
                };
                let id = self.stage.sound().of(kind).next().unwrap().0;
                self.new_time(Step::set(id, field, to), ask, counts);
            }
        }
        if self.dice.one_in(3) {
            self.stage.play();
        }
    }

    fn new_time(&mut self, step: Step, ask: Ask, counts: &mut Counts) {
        let was = self.was();
        let (edits, map) = (self.landed.len(), self.stage.time_map().clone());
        self.asks(vec![step], ask, counts);
        // A later one can have settled it already, and then the timing stays as it was.
        let changed = *self.stage.time_map() != map;
        if self.landed.len() == edits + 1 && changed {
            self.moved_right(&was);
        }
    }

    /// The song is near the loop's end. An agent asks for the loop's first bar, which comes round again, or a new signature can
    /// take the bars away from under the song.
    fn at_the_loops_end(&mut self, (start, end): (Ticks, Ticks), counts: &mut Counts) {
        self.goes(Ticks(end.0 - 32));
        if self.dice.one_in(2) {
            let bar = self.stage.time_map().bar_beat(start).bar;
            let ask = Ask::agent(By::new(&self.people[1], 0, 1)).at(When::AtBar(bar));
            let dice = &mut self.dice;
            let steps = self.stage.make_steps(|song| allowed(song, dice));
            self.asks(steps, ask, counts);
        } else {
            let ask = Ask::person(By::new(&self.people[0], 0, 1)).at(When::Now);
            // The one the loop is in.
            let at = |r: &Record| r.get("at").and_then(Value::time).filter(|at| *at <= start);
            let all = self.stage.sound().of(Kind::Signature);
            let its = all.filter_map(|(id, r)| Some((at(r)?, id))).max();
            let top = self.dice.whole(1, 3);
            self.new_time(Step::set(its.unwrap().1, "top", top), ask, counts);
        }
    }

    /// What was held, and has been given a moment as if it had been asked for just now: whether its bar has gone by, and whether that
    /// comes round again. All as it was right before that.
    fn note_new_moments(
        &mut self,
        waiting: &[Waiting],
        news: &[News],
        course: &Course,
        sound: &Records,
    ) {
        let new = |n: &&News| matches!(n.what, Told::Moved { from: None, .. });
        for late in news.iter().filter(new) {
            let mut held = waiting.iter().filter(|w| w.held);
            let line = held.find(|w| w.number == late.number);
            if let Some(line) = line.filter(|line| self.asked.contains(&line.number)) {
                match course.moment(line.asked, None, sound, &self.launched) {
                    Ok(_) => self.missed.remove(&line.number),
                    Err(()) => self.missed.insert(line.number),
                };
                self.again.remove(&line.number);
                self.is_for_the_next_time(line.number, Some(line.asked), course);
            }
        }
    }

    fn load(&mut self, counts: &mut Counts) {
        if self.dice.one_in(3)
            && let Some(file) = self.dice.pick(self.loaded.clone())
        {
            self.stage.not_loaded(&file);
            self.loaded.remove(&file);
            // Something can start to use it just then.
            let records = self.stage.song().records();
            let file = Value::from(file.as_str());
            let sample = records
                .of(Kind::Sample)
                .find(|s| s.1.get("file") == Some(&file));
            let sample = sample.map(|(id, _)| id);
            let tapes = records
                .of(Kind::Node)
                .filter(|n| n.1.get("is") == Some(&"tape".into()));
            let tape = self.dice.pick(tapes.map(|(id, _)| id).collect::<Vec<_>>());
            if let (Some(sample), Some(tape)) = (sample, tape) {
                let ask = self.ask();
                self.asks(vec![Step::set(tape, "set.reel", sample)], ask, counts);
            }
            return;
        }
        let waiting = self.stage.waiting();
        let files = waiting.iter().flat_map(|w| w.loading.clone());
        let files: Vec<_> = files.collect();
        let Some(file) = self.dice.pick(files.clone()) else {
            return;
        };
        // One of them, or now and then all at once.
        let files: BTreeSet<_> = match self.stage.all_at_once() {
            true => files.into_iter().collect(),
            false => [file].into(),
        };
        self.loaded
            .extend(files.iter().map(|file| file.to_string()));
        let course = self.course();
        let sound = self.stage.sound().clone();
        let names: Vec<&str> = files.iter().map(|file| &**file).collect();
        let landed = self.stage.loaded(&names);
        // An agent's that only waited for this doesn't land partway through a bar, unless a person's needs it.
        let mine = |w: &&Waiting| w.held && w.who != self.people[0];
        let mine = waiting
            .iter()
            .filter(mine)
            .filter(|w| !w.loading.is_empty() && w.loading.iter().all(|f| files.contains(f)));
        let news = self.stage.clone().take_news();
        let forward = |n: &News| matches!(n.what, Told::CameForward { .. });
        for line in mine.filter(|w| w.asked != When::Now && self.stage.is_playing()) {
            let lands = landed.iter().any(|l| l.edits.contains(&line.number));
            let came = news.iter().any(|n| n.number == line.number && forward(n));
            if !lands || came || !self.asked.contains(&line.number) {
                continue;
            }
            let next = |when| course.moment(when, None, &sound, &self.launched);
            let moment = next(line.asked).or(next(When::Bar)).unwrap();
            assert_eq!(moment.map(|at| at.0), Some(course.running), "{line:?}");
        }
        self.note_new_moments(&waiting, &news, &course, &sound);
        self.landed_now(landed.as_ref(), counts);
        for news in self.take_news() {
            if let Told::Moved { from: None, to } = news.what {
                let lines = self.stage.waiting();
                let line = lines.iter().find(|w| w.number == news.number);
                let line = line.filter(|line| self.asked.contains(&line.number));
                if let (Some(line), None) = (line, &landed) {
                    let (course, sound) = (self.course(), self.stage.sound());
                    let next = |when| course.moment(when, None, sound, &self.launched);
                    let own = next(line.asked);
                    let expected = own.or(next(When::Bar));
                    assert_eq!(Ok(to.map(|at| at.running)), expected, "{line:?}");
                }
                let what = "a late recording got a new moment";
                *counts.entry(what.into()).or_default() += 1;
            }
        }
    }

    fn launch(&mut self) {
        let sound = self.stage.sound();
        let clips = sound.of(Kind::Clip).filter(|(_, r)| r.get("row").is_some());
        let clips: Vec<_> = clips.map(|(id, r)| (r.owner().unwrap(), id)).collect();
        if let Some((track, clip)) = self.dice.pick(clips) {
            let since = self.stage.now().running;
            let by = self.people[(clip.number() % 3) as usize].clone();
            let plays = match self.dice.whole(1, 3) {
                1 => OnTrack::Timeline,
                2 if self.performs => OnTrack::Nothing { by },
                _ => OnTrack::Clip { clip, since, by },
            };
            match &plays {
                OnTrack::Timeline => self.launched.remove(&track),
                other => self.launched.insert(track, other.clone()),
            };
            self.stage.plays_on(track, plays);
        }
    }

    /// The list has every track there is, with what it was last told to play, and says so if that clip is gone.
    fn plays_what_it_was_told(&self, counts: &mut Counts) {
        let sound = self.stage.sound();
        let tracks: Vec<Id> = sound.of(Kind::Track).map(|(id, _)| id).collect();
        let list = self.stage.tracks();
        assert_eq!(list.iter().map(|t| t.track).collect::<Vec<_>>(), tracks);
        for line in list {
            let told = self.launched.get(&line.track).cloned();
            assert_eq!(line.plays, told.unwrap_or_default());
            let is_gone = match line.plays {
                OnTrack::Clip { clip, .. } => {
                    let clips = sound.of(Kind::Clip);
                    let mut here = clips.filter(|(_, r)| r.owner() == Some(line.track));
                    !here.any(|(id, _)| id == clip)
                }
                _ => false,
            };
            assert_eq!(line.is_gone, is_gone, "{:?}", line.track);
            if is_gone {
                *counts.entry("a launched clip is gone".into()).or_default() += 1;
            }
        }
    }

    fn play(&mut self, counts: &mut Counts) {
        if !self.stage.is_playing() {
            if self.dice.one_in(3) {
                self.stage.play();
            }
            return;
        }
        let blocks = match self.dice.whole(1, 3) {
            // Now and then minutes go by.
            _ if self.dice.one_in(30) => self.dice.whole(1, 600_000),
            1 => self.dice.whole(1, 100),
            _ => self.dice.whole(1, 8_000),
        };
        self.plays_to(self.played + blocks * 32, counts);
    }

    fn plays_to(&mut self, mut to: i64, counts: &mut Counts) {
        let from = self.played;
        let began = self.stage.now().running;
        self.take_news();
        // Only just past where a cue starts or stops the song, or a track. What's worked out here has one course.
        let turns = self.stage.coming(to);
        if let Some(turn) = turns
            .iter()
            .find(|now| now.turn.is_some() || now.goes_round || !now.afresh.is_empty())
        {
            to = turn.at.sample + 1;
            *counts.entry("a cue changed the course".into()).or_default() += 1;
        }
        // Looking ahead changes nothing, and says exactly what happens then.
        let before = (self.stage.sound().clone(), self.stage.waiting());
        let coming = self.stage.coming(to);
        assert!(before.0 == *self.stage.sound());
        assert_eq!(before.1, self.stage.waiting());
        assert_eq!(self.stage.take_news(), []);
        let mut ahead = self.stage.clone();
        let landed = self.stage.play_to(to);
        // On the last tick that was played it was as it is now. Not if something happened right on this one.
        let now = self.stage.now().running;
        if now > began && landed.iter().all(|one| one.at.running < now) {
            let sets = common::set_now(&self.stage);
            self.sets.push((Ticks(now.0 - 1), sets));
        }
        let whole = landed.clone();
        // What a player will give isn't known before.
        let mut landed = self.but_for_players(landed);
        let coming = self.but_for_players(coming);
        for (now, said) in landed.iter_mut().zip(&coming) {
            let is_said = |one: &(Id, String)| said.settings.contains(one);
            now.settings
                .retain(|one| is_said(one) || !self.gave.contains(one));
        }
        assert_eq!(landed, coming);
        let mut last = Ticks(-1);
        for now in &landed {
            assert!((from..to).contains(&now.at.sample), "in this block");
            assert!(now.at.running >= last);
            last = now.at.running;
        }
        // Step by step it's the same, except that what lands together is checked all at once below.
        let halves = [from + (to - from) / 2, to].map(|to| ahead.play_to(to));
        assert_eq!(halves.concat(), whole);
        // One can come forward, or be told that it has to wait.
        let told = ahead.take_news().into_iter();
        let told = told.filter(|n| !matches!(n.what, Told::Moved { .. }));
        self.each_on_its_moment(&before.1, &landed, told.map(|n| n.number).collect());
        self.played = if self.stage.is_playing() { to } else { to - 1 };
        self.all_landed(&landed, counts);
        for one in landed.iter().filter(|l| l.edits.len() > 1) {
            if landed.len() != 1 {
                continue;
            }
            let mut only = self.landed.clone();
            only.retain(|n| !one.edits.contains(n));
            // Those that fit one after the other only came at the same moment. The rest each need another of the rest.
            let mut rest = one.edits.clone();
            while let Some(n) = rest.iter().position(|n| self.fits(&only, &[*n].into())) {
                only.insert(rest.remove(n));
            }
            if rest.len() > 1 && self.fits(&only, &rest.into_iter().collect()) {
                *counts.entry("landed together".into()).or_default() += 1;
            }
        }
    }

    /// With nothing more asked, whatever lands by itself and wasn't in a person's list changes nothing.
    fn nothing_is_heard_of_what_is_hidden(&self, counts: &mut Counts) {
        // It plays on to the last thing that waits. That can be hours away, with every loop of a player in between. So here the
        // players are stopped first, and if one is still to start it isn't looked at.
        let starts = |act: &Act| matches!(act, Act::StartPlayer { .. });
        let waiting = self.stage.waiting();
        if waiting.iter().any(|line| line.acts.iter().any(starts)) {
            return;
        }
        let unheard = self.stage.unheard();
        let hidden = self.stage.waiting().into_iter().map(|w| w.number);
        let hidden = hidden.filter(|n| unheard.comes_to_nothing(*n));
        let hidden: BTreeSet<u64> = hidden.collect();
        if hidden.is_empty() || !self.stage.is_playing() {
            return;
        }
        let mut ahead = Stage::clone(&self.stage);
        let runs =
            |is: &PlayerIs| matches!(is, PlayerIs::Running { .. } | PlayerIs::Starting { .. });
        let running = { ahead.players().into_iter() }.filter(|(_, is)| runs(is));
        let running: Vec<Id> = running.map(|(player, _)| player).collect();
        // One that a waiting edit takes out can't be stopped.
        let is_there = |player: &Id| self.stage.song().records().get(*player).is_some();
        if !running.iter().all(is_there) {
            return;
        }
        let stops = running.into_iter();
        let stops: Vec<Act> = stops.map(|player| Act::EndPlayer { player }).collect();
        if !stops.is_empty() {
            let ask = Ask::person(By::new(&self.people[0], 0, 1)).at(When::Now);
            ahead.cue("stop", stops, ask).unwrap();
        }
        let ends = |ahead: &Stage| {
            let lands = ahead.waiting().into_iter().filter_map(|w| w.lands);
            lands.map(|at| at.sample).max()
        };
        let mut turns = 0;
        while let Some(last) = ends(&ahead) {
            turns += 1;
            assert!(turns < 500, "it goes on for ever");
            if !ahead.is_playing() {
                ahead.play(); // a cue stopped it
            }
            for landed in ahead.play_to(last + 32) {
                if !landed.edits.is_empty() && landed.edits.iter().all(|n| hidden.contains(n)) {
                    let differs = comes_to(&landed.facts);
                    let edits = &landed.edits;
                    assert!(
                        differs.is_empty(),
                        "{edits:?} should be in the list: {differs:?}"
                    );
                    *counts.entry("hidden, and not heard".into()).or_default() += 1;
                }
            }
        }
    }

    /// Every length a bar has had, because the song can still be in one that was longer.
    fn note_the_longest(&mut self, sound: &Plain) {
        let signatures = sound.iter().filter(|(id, _)| id.kind() == Kind::Signature);
        let long = signatures.map(|(_, fields)| {
            let part = |field: &str| fields[field].whole().unwrap();
            part("top") * 3_840 / part("bottom")
        });
        self.longest = long.max().unwrap().max(self.longest);
    }

    fn all_landed(&mut self, landed: &[Landed], counts: &mut Counts) {
        let to = self.played;
        if let [one] = landed {
            self.played = one.at.sample;
            self.landed_now(Some(one), counts);
            self.played = to;
            return;
        }
        for (nth, now) in landed.iter().enumerate() {
            if traces() {
                println!(
                    "=== step landed {:?} edits {:?} cues {:?} {}",
                    now.at,
                    now.edits,
                    now.cues,
                    short(&now.facts, 600)
                );
            }
            let later: Vec<u64> = landed[nth + 1..]
                .iter()
                .flat_map(|l| l.edits.clone())
                .collect();
            self.note_landed(&now.edits, &later);
            let at = now.at.sample;
            self.when.extend(now.edits.iter().map(|n| (at, *n)));
            let edits = now.edits.iter();
            edits.for_each(|n| assert!(self.landed.insert(*n), "it lands once"));
            let cues = now.cues.iter();
            cues.for_each(|n| {
                self.lands_once(*n);
            });
            self.cued.retain(|cue, _| !now.cues.contains(cue));
            // As it was then: a later one can have removed a clip that this one launched, or put it on another track.
            let sound = self.sounding(&self.landed).unwrap();
            // A signature can come and go within one block.
            if now.facts.iter().any(|f| f.id().kind() == Kind::Signature) {
                self.note_the_longest(&sound);
            }
            self.performed(now, sound);
        }
        self.take_news();
        self.sounds_right();
    }

    /// The first moment to come in a block is as the list said. Later ones can move if a tempo lands first.
    fn each_on_its_moment(&self, listed: &[Waiting], landed: &[Landed], told: Vec<u64>) {
        // A loop of a player can begin before anything else happens.
        let mut all = landed.iter();
        let first = all.find(|now| !now.edits.is_empty() || !now.cues.is_empty());
        let Some(first) = first else { return };
        for number in first.edits.iter().chain(&first.cues) {
            let line = listed.iter().find(|w| w.number == *number).unwrap();
            let on_time = line.lands.is_none_or(|at| at == first.at);
            // One that had to wait for this moment isn't told so, but then it really couldn't land at its own.
            let had_to_wait = || {
                let gone_by = line.lands.is_some_and(|at| at.running < first.at.running);
                gone_by && !line.is_cue && !self.is_ready(&self.landed, &[*number].into())
            };
            assert!(
                on_time || told.contains(number) || had_to_wait(),
                "{line:?}"
            );
        }
        let due = listed.iter().filter(|w| w.lands == Some(first.at));
        assert!(due.count() > 0 || !told.is_empty());
    }

    /// Whatever's still waiting after its moment really can't land, and the list says what it needs.
    fn nothing_waits_for_nothing(&mut self, counts: &mut Counts) {
        let waiting = self.stage.waiting();
        let mut dice = Dice::new(self.played as u64);
        let mut held = vec![];
        for line in waiting.iter().filter(|w| w.lands.is_none()) {
            if line.is_cue && line.held {
                // Only a launch, for a clip that isn't there before its recording is.
                assert!(self.cued.contains_key(&line.number), "{line:?}");
                assert!(
                    !line.needs.is_empty() && !line.loading.is_empty(),
                    "{line:?}"
                );
                continue;
            }
            if !line.held {
                assert!(matches!(line.asked, When::AtBar(_)));
                continue;
            }
            assert!(
                !line.needs.is_empty() || !line.loading.is_empty(),
                "{line:?}"
            );
            let with = line.needs.iter().chain([&line.number]).copied().collect();
            assert!(self.fits(&self.landed, &with), "{line:?}");
            for need in &line.needs {
                let mut without = with.clone();
                without.remove(need);
                assert!(
                    !self.fits(&self.landed, &without),
                    "#{need} isn't needed: {line:?}"
                );
            }
            for file in &line.loading {
                assert!(!self.loaded.contains(&**file), "{file} is loaded");
            }
            // Rule 1: no other one that's waiting would let a person's land. For more of them together the stage
            // only looks so many ways, so now and then it misses some. Those are counted, and still land in the end.
            if line.who == self.people[0] && !self.beside.contains(&line.number) {
                assert!(!line.loading.is_empty(), "rule 1: {line:?}");
                let others = waiting.iter().filter(|w| !w.is_cue).map(|w| w.number);
                let others: Vec<u64> = others.filter(|n| *n != line.number).collect();
                for other in &others {
                    let ready = self.is_ready(&self.landed, &[line.number, *other].into());
                    assert!(!ready, "#{other} would let it land: {line:?}");
                }
                for _ in 0..8 {
                    let some = others.iter().copied().filter(|_| !dice.one_in(3));
                    let group = some.chain([line.number]).collect();
                    self.missed_some |= self.is_ready(&self.landed, &group);
                }
            }
            let sets = |number: u64, what: &str| {
                let facts = self.change(number).facts.iter();
                let of = facts.filter_map(|fact| match fact {
                    Fact::Set { id, field, .. } if id.kind() == Kind::Node => {
                        field.to_string().starts_with(what).then_some(*id)
                    }
                    _ => None,
                });
                of.collect::<BTreeSet<Id>>()
            };
            let set = sets(line.number, "set.");
            let mut swaps = line
                .needs
                .iter()
                .filter(|n| !sets(**n, "is").is_disjoint(&set));
            if swaps.next().is_some() {
                let what = "a setting waited for a swap";
                *counts.entry(what.into()).or_default() += 1;
            }
            if line.loading.is_empty() {
                held.push(line.number);
                let what = "waited for one that isn't due";
                *counts.entry(what.into()).or_default() += 1;
            }
        }
        for (n, a) in held.iter().enumerate().take(6) {
            for b in &held[n..] {
                let ready = self.is_ready(&self.landed, &[*a, *b].into());
                assert!(!ready, "#{a} and #{b} could have landed");
            }
        }
        // What's waiting, or landed in the last ten minutes of playing.
        let edits = waiting.iter().filter(|w| !w.is_cue).map(|w| w.number);
        let ago = |at: i64| (self.played - at) as f64 / RATE;
        let recent = self.when.iter().filter(|(at, _)| ago(*at) <= 600.0);
        let oldest = edits.chain(recent.map(|(_, n)| *n)).min();
        assert_eq!(self.stage.oldest_to_keep(), oldest);
        if self.when.iter().any(|(at, _)| ago(*at) > 600.0) {
            let what = "ten minutes went by";
            *counts.entry(what.into()).or_default() += 1;
        }
    }

    /// Plays on until nothing is waiting. Then the sound is the song.
    fn finish(mut self, counts: &mut Counts) {
        self.nothing_waits_for_nothing(counts);
        self.loops(Loops::Remove);
        self.stage.play();
        while let Some(file) = self.stage.waiting().iter().find_map(|w| w.loading.first()) {
            self.loaded.insert(file.to_string());
            let landed = self.stage.loaded(&[file]);
            self.landed_now(landed.as_ref(), counts);
        }
        let mut turns = 0;
        while let Some(last) = self
            .stage
            .waiting()
            .iter()
            .filter_map(|w| w.lands)
            .max_by_key(|at| at.running)
        {
            turns += 1;
            assert!(turns < 500, "it goes on for ever");
            if !self.stage.is_playing() {
                self.stage.play(); // a cue stopped it
            }
            self.stops_players();
            // One that still starts is stopped too, or it runs until the last of these lands, which can be months away.
            let waiting = self.stage.waiting();
            let starts = waiting.iter().filter(|w| {
                let mut acts = w.acts.iter();
                acts.any(|act| matches!(act, Act::StartPlayer { .. }))
            });
            let first = starts.filter_map(|w| w.lands).min_by_key(|at| at.running);
            self.played = first.unwrap_or(last).sample + 32;
            let landed = self.stage.play_to(self.played);
            self.all_landed(&landed, &mut Counts::new());
        }
        assert_eq!(self.stage.waiting(), [], "stuck");
        self.stage.is_the_same();
        for (what, n) in [
            (
                "asked for something with the list unfinished",
                self.stage.interrupted,
            ),
            ("landed with the list unfinished", self.stage.landed_halfway),
        ] {
            *counts.entry(what.into()).or_default() += n;
        }
        assert!(self.stage.sound() == self.stage.song().records());
        let edits = self.stage.song().since(0).map(|c| c.number);
        let all: BTreeSet<u64> = self.landed.union(&self.gone).copied().collect();
        assert_eq!(edits.collect::<BTreeSet<_>>(), all);
        assert_eq!(self.cues, BTreeSet::new());
        if self.missed_some {
            *counts.entry(MISSED.into()).or_default() += 1;
        }
    }
}

fn short(what: &impl std::fmt::Debug, long: usize) -> String {
    let all = format!("{what:?}").replace(&"x".repeat(40), "");
    all.chars().take(long).collect()
}

impl Drop for Session {
    fn drop(&mut self) {
        if !std::thread::panicking() || !traces() {
            return;
        }
        let _ = catch_unwind(AssertUnwindSafe(|| self.says_how_it_is()));
    }
}

impl Session {
    fn says_how_it_is(&self) {
        let stage = &self.stage;
        println!(
            "=== now {:?} playing {} round {:?}",
            stage.now(),
            stage.is_playing(),
            stage.course().goes_round()
        );
        for t in stage.tracks() {
            println!("=== track {}", short(&t, 400));
        }
        for p in stage.players() {
            println!("=== player {}", short(&p, 900));
        }
        let waiting = stage.waiting();
        for w in &waiting {
            println!("=== line {w:?}");
        }
        let ids: BTreeSet<Id> = waiting
            .iter()
            .filter_map(|w| stage.song().change(w.number))
            .flat_map(|c| c.facts.iter().map(Fact::id))
            .collect();
        for c in stage.song().since(0) {
            let is = waiting.iter().any(|w| w.number == c.number);
            let same = c.facts.iter().filter(|f| ids.contains(&f.id())).count();
            if is || c.number > 15 && same > 0 && same < 30 {
                println!(
                    "=== change #{} {} waits {is} landed {} gone {} undoes {:?} {}",
                    c.number,
                    c.by.who,
                    self.landed.contains(&c.number),
                    self.gone.contains(&c.number),
                    c.undoes,
                    short(&c.facts, if is { 1500 } else { 500 })
                );
            }
        }
        println!(
            "=== parts {} from {:?} missed {} beside {:?}",
            short(&self.parts, 1500),
            self.cut_from,
            self.missed_some,
            self.beside
        );
    }
}

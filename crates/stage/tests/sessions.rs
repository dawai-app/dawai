//! Random sessions by a person and two agents while the song plays, goes round, jumps and pauses. What sounds is
//! compared with a much simpler way to work it out: the newest of the changes that have landed decides each thing, in
//! the order they were made.
//!
//! 10 in the quick check, 85 in the full one and 50,000 in the deep one. `STAGE_SESSIONS=100000` for more of them,
//! `STAGE_SEED=123` to start from one that failed.
use common::both::Both;
use common::moments::{Course, Launched, is_silent, time_map};
use common::{GivesBack, On, Plain, check, files_for, gives_back, made_on, plain, replay};
use players::{Gave, Moves, Note, Point, Setting, Stopped, Then, To};
use song::random::{Dice, allowed, proposed};
use song::*;
use stage::*;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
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

/// Where the sessions' song ends, later than any of them gets. Or it would stop there by itself each time, and little would happen.
/// `ends.rs` has what does then.
const FAR: Ticks = Ticks(LONGEST / 2);

/// The same steps, but an end that they set for the song is after [`FAR`], and one that they take away is right there.
fn with_a_far_end(mut steps: Vec<Step>) -> Vec<Step> {
    for step in &mut steps {
        if let Step::Set {
            id: Id::SONG,
            field,
            to,
        } = step
            && *field == "end"
        {
            let end = to.as_ref().and_then(Value::time).unwrap_or_default();
            *to = Some(Ticks(FAR.0 + end.0).into());
        }
    }
    steps
}

/// An ordinary session takes a tenth of a second, and a few that go on to a far bar take some seconds.
const TOO_LONG: Duration = Duration::from_secs(120);
/// The sessions that go on now: since when, and what each does.
static GOING: Mutex<BTreeMap<u64, (Instant, String)>> = Mutex::new(BTreeMap::new());
thread_local!(static SEED: Cell<u64> = const { Cell::new(0) });

/// Says where the session of this thread is, for one that doesn't end.
fn is_at(turn: usize, what: &str) {
    if let Some((_, at)) = GOING.lock().unwrap().get_mut(&SEED.get()) {
        *at = format!("turn {turn}, {what}");
    }
}

/// A thread can't be stopped from outside, so a session that doesn't end ends all of them, as a failure.
fn all_end_in_time(left: &AtomicU64) {
    while left.load(Ordering::Relaxed) > 0 {
        std::thread::sleep(Duration::from_millis(20));
        let going = GOING.lock().unwrap();
        let old = going
            .iter()
            .find(|(_, (since, _))| since.elapsed() > TOO_LONG);
        if let Some((seed, (_, at))) = old {
            // Not `eprintln!`: the test's own output is only shown once it has ended.
            let line = format!("session {seed} hasn't ended after {TOO_LONG:?}. It's at {at}");
            writeln!(std::io::stderr(), "{line}").unwrap();
            std::process::exit(101);
        }
    }
}

fn from_outside(name: &str, usual: u64) -> u64 {
    let given = std::env::var(name).ok();
    given.map_or(usual, |n| n.parse().expect("a number"))
}

/// Always the same ones, unless it's told otherwise.
fn seeds(usual: u64) -> impl Iterator<Item = u64> + Send {
    let first = from_outside("STAGE_SEED", 1);
    first..first + from_outside("STAGE_SESSIONS", usual)
}

#[test]
fn once_everything_has_landed_the_sound_is_the_song() {
    run(seeds(10));
}

#[test]
#[ignore = "checks/full/stage-random-sessions runs it"]
fn many_sessions_go_right_and_try_everything() {
    // Two edits that each need the other are rare. 573, in `FOUND`, has them. And in 77 a player's loop isn't there in time. That
    // one can't be in `FOUND`: those have no players.
    let total = run(FOUND.into_iter().chain(seeds(77)));
    for what in [
        "agents stopped, with edits waiting",
        "agents stopped, and an edit stayed",
        "agents stopped, and all the rest landed",
        "a recorded knob was let go",
        "a recorded knob went back to its line",
        "a recording was written",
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
        "a person set the same",
        "a person set a tempo that waits",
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
        "plays towards the loop",
        "is past the loop",
        "Play at the marker",
        "its bars moved away from the song",
        "the next bars come by something that waits",
        "landed with the list unfinished",
        "hidden, and not heard",
        "undone, and still waits",
        "undone, and landed with nothing to do",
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
        "bars moved with a loop on",
        "landed with the swap it's for: Node",
        "landed with the swap it's for: Cable",
        "landed with the swap it's for: Curve",
        "landed with the swap it's for: Point",
        "landed with the swap it's for: Player",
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

/// The song's end is so far off that only what waits for the top of a clip that's nearly as long as a song can be is after it.
/// It's a little before [`FAR`] once bars have been taken out.
fn is_after_the_end(line: &Waiting) -> bool {
    line.ends_first.is_some_and(is_far_off)
}

fn is_far_off(at: Ticks) -> bool {
    at.0 > FAR.0 / 2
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

/// Counts its thread out, also when that ends by a panic.
struct Done<'a>(&'a AtomicU64);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// As session 100421 once had it. An agent's edit is past its bar and only waits for another agent's. That one comes forward with
/// a person's, which could land because what held it up was cancelled. So the first lands too, in the middle of a bar.
#[test]
fn what_only_waited_for_what_a_person_brings_lands_with_a_cancel() {
    let (mut session, mut counts) = (Session::new(1), Counts::new());
    let [person, agent, other] = [0, 1, 2].map(|n| By::new(&session.people[n], 0, 1));
    let time = |ticks| Value::Time(Ticks(ticks));
    let a_note = |clip: Id, at: i64| {
        [
            ("in", clip.into()),
            ("at", time(at)),
            ("pitch", 60i64.into()),
            ("len", time(240)),
            ("vel", 100i64.into()),
        ]
    };
    let ([first, new], (track, clip), steps) = session.stage.make_steps(|song| {
        let (track, mut steps) = song.new_track("Bass", 1, 1.0);
        let clip = song.new_id(Kind::Clip);
        let notes = [0; 2].map(|_| song.new_id(Kind::Note));
        let of_clip = [
            ("in", track.into()),
            ("name", "Line".into()),
            ("loop", time(2 * 3_840)),
            ("from", time(0)),
            ("at", time(0)),
            ("for", time(8 * 3_840)),
        ];
        steps.push(Step::make(clip, of_clip));
        steps.push(Step::make(notes[0], a_note(clip, 0)));
        (notes, (track, clip), steps)
    });
    session.asks(steps, Ask::person(person.clone()), &mut counts);
    session.stage.play();
    session.plays_to(1_000, &mut counts);

    // It brings a recording that isn't loaded, and changes a note.
    let (tape, more) = session
        .stage
        .make_steps(|song| (song.new_id(Kind::Sample), song.new_id(Kind::Clip)));
    let of_tape = [
        ("name", "Tape".into()),
        ("file", "0123456789abcde.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    let brings = vec![Step::set(first, "vel", 50i64), Step::make(tape, of_tape)];
    let brings = session
        .asks(
            brings,
            Ask::agent(agent.clone()).at(When::AtBar(2)),
            &mut counts,
        )
        .unwrap();
    let of_more = [
        ("in", track.into()),
        ("name", "More".into()),
        ("loop", time(3_840)),
        ("from", time(0)),
        ("at", time(20 * 3_840)),
        ("for", time(3_840)),
    ];
    let makes = vec![
        Step::make(new, a_note(clip, 2_880)),
        Step::make(more, of_more),
    ];
    let makes = session
        .asks(makes, Ask::agent(agent).at(When::AtBar(12)), &mut counts)
        .unwrap();
    let names = vec![Step::set(more, "name", "Other")];
    let names = session
        .asks(names, Ask::agent(other).at(When::AtBar(2)), &mut counts)
        .unwrap();
    // Bar 2 begins at 96,000.
    session.plays_to(100_000, &mut counts);
    let (part, (steps, outcome)) = session.stage.make_steps(|song| {
        let mut draft = song.draft();
        let part = draft.split_clip(clip, Ticks(4 * 3_840)).unwrap();
        (part, draft.done())
    });
    session.parts.insert(part, [brings, makes].into());
    session.cut_from.insert(part, clip);
    let ask = Ask::person(person.clone()).cutting(&outcome.cut);
    let cut = session.asks(steps, ask, &mut counts).unwrap();
    let line = |session: &Session, number| {
        let mut all = session.stage.waiting().into_iter();
        all.find(|w| w.number == number).unwrap()
    };
    assert_eq!(line(&session, names).needs, [makes]);
    assert_eq!(line(&session, cut).needs, [brings, makes]);
    session.cancels(line(&session, brings), person, &mut counts);
    assert_eq!(session.stage.waiting(), []);
    let name = session
        .stage
        .sound()
        .get(more)
        .unwrap()
        .get("name")
        .cloned();
    assert_eq!(name, Some("Other".into()));
}

fn run(seeds: impl Iterator<Item = u64> + Send) -> Counts {
    let (seeds, total) = (Mutex::new(seeds), Mutex::new(Counts::new()));
    let (failed, sessions) = (AtomicBool::new(false), AtomicU64::new(0));
    let next = || {
        let going = !failed.load(Ordering::Relaxed);
        going.then(|| seeds.lock().unwrap().next()).flatten()
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    let left = AtomicU64::new(threads as u64);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let _done = Done(&left);
                let mut counts = Counts::new();
                while let Some(seed) = next() {
                    SEED.set(seed);
                    GOING.lock().unwrap().insert(seed, (Instant::now(), String::new()));
                    let run = AssertUnwindSafe(|| Session::new(seed).run(&mut counts));
                    let went = catch_unwind(run);
                    GOING.lock().unwrap().remove(&seed);
                    if went.is_err() {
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
        all_end_in_time(&left);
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
    /// What cancelled an edit that waited.
    taken_back: BTreeSet<u64>,
    /// The stage didn't find that a few others together would let a person's land.
    missed_some: bool,
    /// These asked for a bar that went by while their recording loaded.
    missed: BTreeSet<u64>,
    /// Somebody was told that these won't happen.
    wont_happen: BTreeSet<u64>,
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
    /// And for bars that go into the whole song or out of it.
    bars: Option<Dice>,
    /// And for nodes that are swapped, and what's then made for them before that lands.
    swaps: Option<Dice>,
    /// The same for a person who sets what an agent's edit is still to set.
    presses: Option<Dice>,
    /// The same for the song's tempo.
    tempos: Option<Dice>,
    /// Some have, so the loop can be another than the one that was chosen.
    bars_moved: bool,
    /// The loops that players were asked for and that haven't come.
    to_come: Vec<ToCome>,
    /// The settings that some loop gave.
    gave: BTreeSet<(Id, String)>,
    /// How each player was when that was last looked at.
    were: Vec<(Id, PlayerIs)>,
    /// The files that are loaded.
    loaded: BTreeSet<String>,
    /// The place that was last chosen to loop, and whether it's on.
    chosen: Option<((Ticks, Ticks), bool)>,
    /// Somebody took the song out of the loop, or chose one while it stood still. Otherwise it's in it while it plays, or goes there.
    is_free: bool,
    /// Now and then the person moves the play marker, and presses Play there.
    marks: Option<Dice>,
    /// Whether the song plays, as far as what has landed says so.
    plays: bool,
    /// What asked for a bar that had gone by, and that comes round again.
    again: BTreeSet<u64>,
    /// The cues that have landed. The stage can make one itself, so that the song goes back into the loop.
    did: BTreeSet<u64>,
    launched: Launched,
    /// Tracks are stopped too, and cues play and stop the song. Not in the sessions that are kept, so that they stay what they
    /// were.
    performs: bool,
    /// Asks all that's held again after every turn, the long way.
    asks_again: bool,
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
    /// The tracks each time something landed since loops were last asked for.
    tracks_since: Vec<Tracks>,
}

/// Every track but Main, in the song's order, with its name.
type Tracks = Vec<(Id, String)>;

fn tracks_of(song: &Records) -> Tracks {
    let tracks = song.of(Kind::Track).filter(|(id, _)| *id != Id::MAIN);
    let mut all: Vec<_> = tracks
        .map(|(id, track)| {
            let order = track.get("order").and_then(Value::number);
            (order.unwrap_or(0.0), id, song.name(id).unwrap_or_default())
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    all.into_iter()
        .map(|(_, id, name)| (id, name.into()))
        .collect()
}

/// The nodes of these types.
fn of_types(song: &Song, types: &[&str]) -> Vec<Id> {
    let is = |id: Id| song.records().value(id, "is");
    let nodes = song.records().of(Kind::Node).map(|(id, _)| id);
    nodes
        .filter(|id| types.iter().any(|t| is(*id) == Some((*t).into())))
        .collect()
}

fn a_node(song: &mut Song, is: &str) -> (Id, Step) {
    let id = song.new_id(Kind::Node);
    let fields = [
        ("in", Id::MAIN.into()),
        ("is", is.into()),
        ("name", "Swapped".into()),
        ("on", true.into()),
    ];
    (id, Step::make(id, fields))
}

fn to_another_type(song: &mut Song, dice: &mut Dice) -> Vec<Step> {
    let types = ["sway", "wobbler", "knob"];
    let nodes = of_types(song, &types);
    let Some(node) = dice.pick(nodes) else {
        return vec![a_node(song, "sway").1];
    };
    let to = dice.pick(types).unwrap();
    let mut steps = vec![Step::set(node, "is", to)];
    let depth = song.records().get(node).and_then(|n| n.get("set.depth"));
    if to == "knob" && depth.is_some() {
        steps.push(Step::clear(node, "set.depth"));
    }
    steps
}

/// A cable, a curve or a player for a node's depth. If there's one already, how far it moves it or what it says is changed.
fn moves_a_depth(song: &mut Song, dice: &mut Dice) -> Vec<Step> {
    let nodes = of_types(song, &["sway", "wobbler"]);
    let Some(node) = dice.pick(nodes) else {
        return vec![a_node(song, "sway").1];
    };
    let to = dice.whole(1, 100) as f64;
    let kind = dice.pick([Kind::Cable, Kind::Curve, Kind::Player]).unwrap();
    let of_depth = |id: &Id| {
        let names = |field| song.records().value(*id, field) == Some("depth".into());
        names("into") || names("setting")
    };
    let there: Vec<Id> = { song.records().naming_of(node, kind) }
        .filter(of_depth)
        .collect();
    if let Some(id) = dice.pick(there) {
        return match kind {
            Kind::Cable => vec![Step::set(id, "amount", to)],
            Kind::Player => vec![Step::set(id, "code", format!("// {to}").as_str())],
            _ => {
                let points: Vec<Id> = song.records().naming_of(id, Kind::Point).collect();
                let points = dice.pick(points).into_iter();
                points.map(|p| Step::set(p, "value", to)).collect()
            }
        };
    }
    let id = song.new_id(kind);
    match kind {
        Kind::Cable => {
            let (hand, makes) = a_node(song, "hand");
            let fields = [
                ("from", hand.into()),
                ("to", node.into()),
                ("into", "depth".into()),
                ("amount", to.into()),
            ];
            vec![makes, Step::make(id, fields)]
        }
        Kind::Player => {
            let fields = [
                ("name", "Mover".into()),
                ("on", node.into()),
                ("setting", "depth".into()),
                ("code", format!("// {to}").as_str().into()),
                ("seed", 7i64.into()),
                ("by", "Agent".into()),
            ];
            vec![Step::make(id, fields)]
        }
        _ => {
            let of_curve = [("node", node.into()), ("setting", "depth".into())];
            let of_point = [
                ("in", id.into()),
                ("at", Value::Time(Ticks(0))),
                ("value", to.into()),
                ("then", "hold".into()),
            ];
            let point = song.new_id(Kind::Point);
            vec![Step::make(id, of_curve), Step::make(point, of_point)]
        }
    }
}

/// Whether what this sets is the same after a moment as it was before it. Everything in a [`Landed`] is on one sample. So a change
/// isn't heard if its undo follows it there, also if that lands by itself.
fn stays(landed: &[Fact], fact: &Fact) -> bool {
    let of = (fact.id(), field_of(fact));
    let mut on_it = landed.iter().filter(|f| f.id() == fact.id());
    if of.1.is_none() || !on_it.all(|f| matches!(f, Fact::Set { .. })) {
        return false;
    }
    let its = landed.iter().filter(|f| (f.id(), field_of(f)) == of);
    let mut its = its.filter_map(|f| match f {
        Fact::Set { was, now, .. } => Some((was, now)),
        _ => None,
    });
    let first = its.next();
    let last = its.next_back().or(first);
    first.map(|(was, _)| was) == last.map(|(_, now)| now)
}

fn field_of(fact: &Fact) -> Option<String> {
    match fact {
        Fact::Set { field, .. } => Some(field.to_string()),
        _ => None,
    }
}

impl Session {
    fn new(seed: u64) -> Session {
        let mut song = Song::new(common::all_nodes());
        let by = By::new(&Who::new("person"), 0, 1);
        song.edit(vec![Step::set(Id::SONG, "end", FAR)], by)
            .unwrap();
        let song = song.without_history();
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
            taken_back: BTreeSet::new(),
            known: RefCell::new(None),
            missed_some: false,
            missed: BTreeSet::new(),
            wont_happen: BTreeSet::new(),
            went_by: 0,
            longest: 0,
            cues: BTreeSet::new(),
            cued: BTreeMap::new(),
            acts: BTreeMap::new(),
            at_once: vec![],
            rivals: (seed % 4 == 0 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 1)),
            players: (seed % 5 == 2 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 2)),
            bars: (seed % 5 == 3 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 3)),
            swaps: (seed % 5 == 4 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 4)),
            presses: (seed % 3 == 1 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 5)),
            tempos: (seed % 3 == 2 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 6)),
            marks: (seed % 2 == 0 && !FOUND.contains(&seed)).then(|| Dice::new(seed + 7)),
            plays: false,
            bars_moved: false,
            to_come: vec![],
            gave: BTreeSet::new(),
            were: vec![],
            loaded: BTreeSet::new(),
            chosen: None,
            is_free: true,
            again: BTreeSet::new(),
            did: BTreeSet::new(),
            launched: Launched::new(),
            performs: !FOUND.contains(&seed),
            asks_again: seed % 10 == 3,
            asked: BTreeSet::new(),
            parts: BTreeMap::new(),
            cut_from: BTreeMap::new(),
            now: BTreeSet::new(),
            when: vec![],
            sets: vec![],
            tracks_since: vec![],
        }
    }

    /// Whatever takes the news also keeps in mind what now waits for the next bar instead.
    fn take_news(&mut self) -> Vec<News> {
        let all = self.stage.take_news();
        for news in &all {
            if let Told::WentBy { .. } = news.what {
                self.missed.insert(news.number);
                self.went_by += 1;
            }
            if let Told::Cancelled { .. } | Told::GaveWay { .. } = news.what {
                self.wont_happen.insert(news.number);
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
            is_at(turn, "what somebody does");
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
            is_at(turn, "players and bars");
            self.has_players(counts);
            self.moves_bars(counts);
            self.swaps_nodes(counts);
            self.sets_the_same(counts);
            self.sets_a_tempo_that_waits(counts);
            self.looks_on(counts);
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
            self.note_the_longest(&plain(self.stage.sound()));
            self.keeps_to_the_loop(counts);
            is_at(turn, "the next bars");
            self.the_next_bars_come(counts);
            self.plays_what_it_was_told(counts);
            let person = |w: &Waiting| w.held && w.who == self.people[0];
            let persons = self.dice.one_in(3) && self.stage.waiting().iter().any(person);
            if turn % 40 == 39 {
                self.goes_back_both_ways(counts);
            }
            if turn % 20 == 19 {
                is_at(turn, "all agents stop");
                self.all_agents_stop_elsewhere(counts);
                self.keeps_as_notes_elsewhere(counts);
            }
            if turn % 20 == 9 {
                is_at(turn, "somebody records");
                self.records_elsewhere(counts);
            }
            if turn % 10 == 5 {
                is_at(turn, "what's hidden");
                self.nothing_is_heard_of_what_is_hidden(counts);
                self.says_what_is_undone(counts);
            }
            is_at(turn, "what's held");
            if self.asks_again {
                self.stage.nothing_more_can_land();
            }
            if turn % 2 == 0 || persons {
                self.nothing_waits_for_nothing(counts);
            }
        }
        is_at(120, "the end");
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
        let steps = with_a_far_end(steps);
        // Not in those of `FOUND`: another throw of the dice, and they no longer try what they're kept for.
        let again = self.performs && ask.group.is_some() && self.dice.one_in(2);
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
        let newer = newer.flat_map(|n| self.change(*n).facts.iter().map(|f| (*n, f)));
        let newer = newer.filter(|(_, other)| other.id() == fact.id());
        let mut last = None;
        for (by, other) in newer {
            match (fact, other) {
                (Fact::Set { field, .. }, Fact::Set { field: other, .. }) if field != other => {}
                (Fact::Set { .. }, Fact::Set { .. }) => last = Some(by),
                (_, Fact::Set { .. }) => {}
                _ => return true,
            }
        }
        // An undo that gives back what was heard before this one leaves it to do.
        let (Some(last), Fact::Set { id, field, .. }) = (last, fact) else {
            return false;
        };
        if self.change(last).undoes.is_empty() {
            return true;
        }
        let made_on = made_on(&self.start, self.stage.song(), &self.gone);
        let gives = self.gives_back(landed, &made_on);
        let mut last = last;
        while let Some(gives) = gives.get(&(last, *id, field.to_string())) {
            if number > gives.by {
                return number > gives.waits;
            }
            last = gives.by;
        }
        true
    }

    fn gives_back(&self, landed: &BTreeSet<u64>, made_on: &BTreeMap<u64, Vec<On>>) -> GivesBack {
        let all = self.stage.song().since(0);
        let all: Vec<&Change> = all.filter(|c| !self.gone.contains(&c.number)).collect();
        gives_back(&all, landed, made_on)
    }

    /// These land, and nothing is heard of those that somebody was told won't happen. One that was brought back since can be.
    fn keeps_what_was_said(&self, now: &Landed, counts: &mut Counts) {
        let edits = &now.edits;
        let mut all = self.landed.clone();
        all.extend(edits);
        for number in edits.iter().filter(|n| self.wont_happen.contains(n)) {
            if self.stage.song().undone_by(*number).is_none() {
                continue;
            }
            // Or a newer one that lands with it sets the same, such as an undo that gives back what was heard before.
            let after = self.landed_after(*number);
            let newer = edits.iter().filter(|n| *n > number && !after.contains(n));
            let newer: Vec<&Fact> = newer.flat_map(|n| &self.change(*n).facts).collect();
            let is_set_over = |fact: &Fact| {
                match fact {
                Fact::Set { id, field, .. } => newer.iter().any(|newer| {
                    matches!(newer, Fact::Set { id: its, field: of, .. } if (its, of) == (id, field))
                }),
                _ => false,
            }
            };
            let mut facts = self.change(*number).facts.iter();
            let is_settled = facts.all(|fact| {
                is_set_over(fact) || stays(&now.facts, fact) || self.is_settled(&all, *number, fact)
            });
            assert!(is_settled, "#{number} lands, and was said not to");
            let what = "undone, and landed with nothing to do";
            *counts.entry(what.into()).or_default() += 1;
        }
    }

    /// Whether something of it is still to be heard.
    fn is_to_come(&self, landed: &BTreeSet<u64>, number: u64) -> bool {
        let mut facts = self.change(number).facts.iter();
        !landed.contains(&number)
            && !self.gone.contains(&number)
            && facts.any(|fact| !self.is_settled(landed, number, fact))
    }

    fn asks(&mut self, steps: Vec<Step>, ask: Ask, counts: &mut Counts) -> Option<u64> {
        let before = self.stage.song().since(0).count();
        let course = self.course();
        let sound = self.stage.sound().clone();
        let result = self.stage.edit(steps, ask.clone());
        match result {
            Ok(Some(asked)) => {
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
                let moment = moment.unwrap();
                match is_after_the_end(line) {
                    true => assert!(moment.is_some_and(is_far_off), "{moment:?}: {line:?}"),
                    false => assert_eq!(line.lands.map(|at| at.running), moment, "{line:?}"),
                }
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
            // How many bars it had to go isn't said of one that the song ended before.
            if is_after_the_end(old) {
                continue;
            }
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
            // What's for so late that the song has ended keeps its moment, and only the list doesn't say it.
            if is_after_the_end(line) {
                let is_right = moment.is_ok_and(|at| at.is_some_and(is_far_off));
                assert!(is_right, "{moment:?}: {line:?}");
                continue;
            }
            let lands = line.lands.map(|at| at.running);
            assert_eq!(Ok(lands), moment, "{old:?}\nnow {line:?}");
        }
    }

    fn goes(&mut self, to: Ticks) {
        let was = self.was();
        self.stage.jump(to);
        self.is_free = true;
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

    /// While it's on and nobody took the song out of it, the song is in the bars it's out to, or gets there within a bar, as long as
    /// the bars were. Or something waits to take it there. Out of them it goes round only if it comes to them.
    fn keeps_to_the_loop(&mut self, counts: &mut Counts) {
        let (course, map) = (self.stage.course(), self.stage.time_map());
        let now = self.stage.looping();
        assert_eq!(now.is_some(), self.chosen.is_some());
        let Some((now, (chosen, on))) = now.zip(self.chosen) else {
            self.is_free = true;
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
        // Every one here is long enough, so only somebody turns it off.
        assert_eq!(on, now.is_on);
        if !now.is_on {
            self.is_free = true;
            return assert_eq!(course.round(), None);
        }
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let song = self.stage.now().song;
        if course.round() == Some((now.from, now.to)) {
            assert_eq!(course.goes_round().is_some(), song < now.to);
            let is_in = song < now.to && song.0 >= now.from.0 - self.longest;
            assert!(is_in || self.is_free, "{song:?} {now:?}");
            count(match () {
                // Also when it's only a little before it.
                _ if song < now.from => "plays towards the loop",
                _ if is_in => "goes round",
                _ => "is past the loop",
            });
            // A little before it is as good as in it, but if its bars move once more, nothing takes the song along.
            self.is_free = !is_in || song < now.from || !self.stage.is_playing();
        } else {
            self.goes_there_by_the_next_bar();
            count("its bars moved away from the song");
        }
    }

    /// The song goes to the loop's bars by the next bar line, or another loop starts by then, or it's turned off, which takes the
    /// place of going there. What waits for a later bar doesn't count.
    fn goes_there_by_the_next_bar(&self) {
        let sound = self.stage.sound();
        let next = self.course().moment(When::Bar, None, sound, &self.launched);
        let next = next.unwrap().unwrap();
        let loops = |act: &Act| matches!(act, Act::Loop(_));
        let waiting = self.stage.waiting();
        let goes_there = waiting.iter().any(|line| {
            line.lands.is_some_and(|at| at.running <= next) && line.acts.iter().any(loops)
        });
        assert!(goes_there, "{waiting:?}");
    }

    /// The bars that are said to come next are the ones that do, if nothing that lands on the way moves the bars.
    fn the_next_bars_come(&self, counts: &mut Counts) {
        let waiting = self.stage.waiting();
        let moves_bars = |line: &Waiting| {
            let facts = |n| self.change(n).facts.iter().map(Fact::id);
            let time = |id: Id| [Kind::Tempo, Kind::Signature].contains(&id.kind());
            line.asked == When::Loop
                || !line.is_cue && facts(line.number).any(time)
                || !line.is_cue && !self.change(line.number).moved_bars.is_empty()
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
            if waiting.lands.is_none() && !waiting.held && !is_after_the_end(waiting) {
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

    /// What landed at the same moment as this one, but after it.
    fn landed_after(&self, number: u64) -> BTreeSet<u64> {
        let noted = self.stage.log_since(0).filter_map(|entry| entry.noted);
        let mut parts = noted.map(|noted| &noted.landed);
        let has = |part: &Together| part.edits.contains(&number);
        let parts = parts.find(|parts| parts.iter().any(has));
        let after = { parts.into_iter().flatten() }.skip_while(|part| !has(part));
        after.skip(1).flat_map(|part| part.edits.clone()).collect()
    }

    /// What should be sounding, and whether it is.
    fn landed_now(&mut self, landed: Option<&Landed>, counts: &mut Counts) {
        let Some(now) = landed else { return };
        self.is_free |= !self.stage.is_playing();
        self.keeps_what_was_said(now, counts);
        self.waited_for_their_swaps(&self.landed, &now.edits, counts);
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        self.tracks_since.push(tracks_of(self.stage.sound()));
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
            self.bars_moved |= !self.change(*number).moved_bars.is_empty();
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

    /// Nothing that lands is for what a node isn't yet.
    fn waited_for_their_swaps(&self, landed: &BTreeSet<u64>, edits: &[u64], counts: &mut Counts) {
        let all: BTreeSet<u64> = landed.iter().chain(edits).copied().collect();
        for number in edits {
            let on = &self.known(landed).made_on[number];
            // They needn't have landed as one: another swap can have gone first.
            let is_early = self.is_for_another(on, &all, &all, *number);
            assert!(!is_early, "#{number} is for a swap that's still to land");
            let kinds = { self.change(*number).facts.iter().zip(on) }
                .filter(|(_, on)| {
                    on.node
                        .is_some_and(|(_, by)| edits.contains(&by) && by != *number)
                })
                .map(|(fact, _)| fact.id().kind());
            for kind in kinds.collect::<BTreeSet<_>>() {
                let what = format!("landed with the swap it's for: {kind:?}");
                *counts.entry(what).or_default() += 1;
            }
        }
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

    /// Somebody pressed Play while the song stood still, or an agent's cue did. So it's at the marker, wherever the loop is, and
    /// all that's launched begins at its top.
    fn begins_anew(&mut self, who: &Who, now: Ticks) {
        (self.is_free, self.plays) = (true, true);
        for plays in self.launched.values_mut() {
            if let OnTrack::Clip { since, by, .. } = plays {
                (*since, *by) = (now, who.clone());
            }
        }
    }

    fn plays_at_the_marker(&mut self, dice: &mut Dice, counts: &mut Counts) {
        let stood = self.stage.now();
        if dice.one_in(2) {
            let to = Ticks(dice.whole(0, 64) * 480);
            self.stage.moves_the_play_marker(to);
        }
        assert_eq!(self.stage.now(), stood, "only the marker moves");
        let (was, who) = (self.was(), self.people[0].clone());
        self.stage.goes_to_the_marker(&who);
        assert_eq!(self.stage.now().song, self.stage.play_marker());
        self.begins_anew(&who, stood.running);
        self.moved_right(&was);
        self.stage.play();
        *counts.entry("Play at the marker".into()).or_default() += 1;
    }

    /// `clips`: what was sounding then.
    fn does(&mut self, who: &Who, acts: &[Act], since: Ticks, clips: &Plain) {
        let by = who.clone();
        for act in acts {
            match *act {
                // After a stop, what's done for the same moment leaves it where it is.
                Act::Play { from: None } if !self.plays => self.begins_anew(who, since),
                Act::Play { from: None } => {}
                Act::Play { from: Some(_) } => (self.is_free, self.plays) = (true, true),
                Act::Stop => (self.is_free, self.plays) = (true, false),
                Act::GiveBack { .. }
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
                Act::Loop(Loops::These { from, to }) => {
                    self.chosen = Some(((from, to), true));
                }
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

    /// If an undo brought back what something waiting sets, makes or removes, both are told. So they are if somebody set the same.
    fn told_what_was_heard_early(&self, now: &Landed, news: &[News], counts: &mut Counts) {
        for number in &now.edits {
            let change = self.change(*number);
            let facts = change.facts.iter().filter(|_| change.undoes.is_empty());
            for fact in facts {
                let Fact::Set {
                    id,
                    field,
                    was,
                    now: to,
                } = fact
                else {
                    continue;
                };
                if was != to {
                    continue;
                }
                let sets_it = |other: &Fact| matches!(other, Fact::Set { id: of, field: its, now, .. } if (of, its, now) == (id, field, to));
                for waiting in self.stage.waiting().iter().filter(|w| !w.is_cue) {
                    let is_older = waiting.number < *number;
                    if is_older && self.change(waiting.number).facts.iter().any(sets_it) {
                        let told = News {
                            to: waiting.who.clone(),
                            number: waiting.number,
                            what: Told::HeardEarly { because: *number },
                        };
                        assert!(news.contains(&told), "{told:?}");
                    }
                }
            }
        }
        let undoes = |n: &&u64| !self.change(**n).undoes.is_empty();
        for undo in now.edits.iter().filter(undoes) {
            for fact in &self.change(*undo).facts {
                let same = |other: &Fact| {
                    let is_the_same = match (fact, other) {
                        (
                            Fact::Set { field, now, .. },
                            Fact::Set {
                                field: at,
                                now: then,
                                ..
                            },
                        ) => field == at && now.is_some() && now == then,
                        (Fact::Made(..), Fact::Made(..)) | (Fact::Gone(..), Fact::Gone(..)) => true,
                        _ => false,
                    };
                    is_the_same && fact.id() == other.id()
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
            made_on: made_on(&self.start, self.stage.song(), &self.gone),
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
            // Removing a clip waits for as long as what was cut from it does, and so does bringing it back.
            let silent = facts.iter().any(|fact| {
                self.goes_before_its_part(landed, &all, *number, fact)
                    && !self.is_settled(&all, *number, fact)
            });
            if twice
                || too_soon
                || silent
                || self.is_for_another(&made_on[number], landed, &all, *number)
            {
                return None;
            }
        }
        let changes = self.stage.song().since(0);
        let changes = changes.filter(|c| all.contains(&c.number));
        let gives = self.gives_back(&all, made_on);
        let song = replay(&self.start, changes, made_on, &gives).ok()?;
        check(&song, &self.start).is_ok().then_some(song)
    }

    /// Whether any of it is for what a swap makes a node, and that swap hasn't landed. A setting is looked at in `replay`.
    /// `all`: `landed`, and what lands with this. `made_on`: what each of its facts was made on.
    fn is_for_another(
        &self,
        made_on: &[On],
        landed: &BTreeSet<u64>,
        all: &BTreeSet<u64>,
        number: u64,
    ) -> bool {
        let decides = |n: u64, node: Id| {
            let mut facts = self.change(n).facts.iter().filter(|f| f.id() == node);
            facts.any(|f| match f {
                Fact::Set { field, .. } => field.to_string() == "is",
                _ => true,
            })
        };
        let mut facts = self.change(number).facts.iter().zip(made_on);
        facts.any(|(fact, on)| {
            let Some((node, by)) = on.node else {
                return false;
            };
            // Any since will do, also its own: it knows what the node is. But a later swap that only lands with this one may need
            // this itself. Whatever makes or removes the same thing decides, whichever way it lands.
            let own = if fact.id() == node {
                number
            } else {
                number + 1
            };
            let knows = all.range(by..own).any(|n| decides(*n, node));
            let later = landed.range(number + 1..).any(|n| decides(*n, node));
            let is_whole = |id: Id| {
                let mut facts = all.range(number + 1..).flat_map(|n| &self.change(*n).facts);
                facts.any(|f| f.id() == id && !matches!(f, Fact::Set { .. }))
            };
            let gone = is_whole(node) || is_whole(fact.id());
            !knows && !later && !gone && !self.is_settled(landed, number, fact)
        })
    }

    /// Whether this removes a clip, or brings back one that sounds, and not a second part that was cut from it before, which is still to be made and has something
    /// that waits. One that's brought back doesn't wait for what's settled once this has landed. `all`: `landed`, and what lands
    /// with this.
    fn goes_before_its_part(
        &self,
        landed: &BTreeSet<u64>,
        all: &BTreeSet<u64>,
        number: u64,
        fact: &Fact,
    ) -> bool {
        let sounds = |clip| {
            let known = self.known(landed);
            known.sounding.as_ref().unwrap().contains_key(clip)
        };
        let (clip, comes_back) = match fact {
            Fact::Gone(clip, _) => (clip, false),
            Fact::Made(clip, _) if clip.kind() == Kind::Clip && sounds(clip) => (clip, true),
            _ => return false,
        };
        let mut parts = self.cut_from.iter().filter(|(_, of)| *of == clip);
        parts.any(|(part, _)| {
            let is = |f: &&Fact| f.id() == *part;
            let mut own = self.change(number).facts.iter().filter(is);
            let goes_too = own.any(|f| matches!(f, Fact::Gone(..)));
            let mut waits = self.parts[part].iter();
            let is_left = |n: u64| {
                let mut facts = self.change(n).facts.iter();
                facts.any(|fact| !self.is_settled(all, n, fact))
            };
            let waits = waits.any(|n| self.is_to_come(landed, *n) && (!comes_back || is_left(*n)));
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
        let made_on = made_on(&self.start, song, &self.gone);
        let gives = self.gives_back(landed, &made_on);
        replay(&self.start, changes, &made_on, &gives)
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

    /// Makes a node another type for later, and then what moves its depth, or changes that. All of these types but `knob` have a
    /// depth.
    fn swaps_nodes(&mut self, counts: &mut Counts) {
        let Some(mut dice) = self.swaps.take() else {
            return;
        };
        if dice.one_in(2) {
            let who = dice.whole(0, 2) as usize;
            let by = By::new(&self.people[who], 0, 1);
            let swaps = dice.one_in(3);
            let ask = match who {
                0 => Ask::person(by),
                _ if swaps => Ask::agent(by).at(When::FourBars),
                _ => Ask::agent(by).at(dice.pick([When::Now, When::Bar]).unwrap()),
            };
            let steps = self.stage.make_steps(|song| match swaps {
                true => to_another_type(song, &mut dice),
                false => moves_a_depth(song, &mut dice),
            });
            self.asks(steps, ask, counts);
        }
        self.swaps = Some(dice);
    }

    /// An agent sets a value for later, sometimes with something else, and a person sets the same. That's heard at once, and mostly undone
    /// again, some of it later.
    fn sets_the_same(&mut self, counts: &mut Counts) {
        let Some(mut dice) = self.presses.take() else {
            return;
        };
        if dice.one_in(4) {
            let song = self.stage.song().records();
            let nodes = song.of(Kind::Node).filter_map(|(id, node)| {
                let is = node.get("is")?.text()?;
                let muted = song.value(id, "set.mute");
                Some(match (is, muted) {
                    ("loud", _) => (id, "set.level", Value::Number(dice.whole(-50, -1) as f64)),
                    (_, Some(muted)) => (id, "set.mute", (muted != true.into()).into()),
                    ("sway" | "wobbler", _) => {
                        (id, "on", (node.get("on") == Some(&false.into())).into())
                    }
                    _ => return None,
                })
            });
            let mut all: Vec<(Id, &str, Value)> = nodes.collect();
            all.extend(song.of(Kind::Cable).filter_map(|(id, cable)| {
                let to = if cable.get("tap")?.text()? == "raw" {
                    "before"
                } else {
                    "raw"
                };
                Some((id, "tap", to.into()))
            }));
            // What a trigger listens to, from another track, taken at the same place.
            let tracks: Vec<Id> = song.of(Kind::Track).map(|(id, _)| id).collect();
            let sources = song.of(Kind::Cable).filter_map(|(id, cable)| {
                let is_one = cable.get("into")?.text()? == "trigger" && cable.get("tap").is_some();
                let from = cable.get("from")?.id()?;
                let others = tracks.iter().filter(|track| is_one && **track != from);
                Some((id, "from", (*dice.pick(others.collect::<Vec<_>>())?).into()))
            });
            all.extend(sources.collect::<Vec<_>>());
            if let Some((id, field, to)) = dice.pick(all) {
                let [person, agent] = [0, 1].map(|n| By::new(&self.people[n], 0, 1));
                let set = || Step::set(id, field, to.clone());
                let mut steps = vec![set()];
                let notes = self.stage.song().records().of(Kind::Note);
                let notes: Vec<Id> = notes.map(|(id, _)| id).collect();
                if let Some(note) = dice.pick(notes).filter(|_| dice.one_in(3)) {
                    steps.push(Step::set(note, "pitch", dice.whole(40, 80)));
                }
                let later = dice.pick([When::Bar, When::FourBars]).unwrap();
                self.asks(steps, Ask::agent(agent).at(later), counts);
                let person = || Ask::person(person.clone());
                if let Some(same) = self.asks(vec![set()], person(), counts) {
                    let is_same =
                        |fact: &Fact| matches!(fact, Fact::Set { was, now, .. } if was == now);
                    if self.change(same).facts.iter().all(is_same) {
                        *counts.entry("a person set the same".into()).or_default() += 1;
                        // It can still need another, such as the one that makes the node.
                        if !self.stage.waiting().iter().any(|w| w.number == same) {
                            assert_eq!(self.stage.sound().value(id, field), Some(to));
                        }
                    }
                    let when = dice.pick([When::Now, When::Now, When::Bar]).unwrap();
                    if !dice.one_in(3) {
                        self.undoes(same, person().at(when), counts);
                    }
                }
            }
        }
        self.presses = Some(dice);
    }

    /// An agent sets the song's tempo for later, and a person sets it too, to the same or to another. That's heard at once, and mostly
    /// undone again, some of it later.
    fn sets_a_tempo_that_waits(&mut self, counts: &mut Counts) {
        let Some(mut dice) = self.tempos.take() else {
            return;
        };
        if dice.one_in(4) {
            let tempos = self.stage.song().records().of(Kind::Tempo);
            let tempos: Vec<Id> = tempos.map(|(id, _)| id).collect();
            let id = dice.pick(tempos).unwrap();
            let [person, agent] = [0, 1].map(|n| By::new(&self.people[n], 0, 1));
            let bpm = dice.whole(40, 300) as f64;
            let later = dice.pick([When::Bar, When::FourBars]).unwrap();
            let set = |bpm: f64| Step::set(id, "bpm", bpm);
            let waits = self.asks(vec![set(bpm)], Ask::agent(agent).at(later), counts);
            let to = if dice.one_in(3) { bpm } else { bpm + 1.0 };
            let person = || Ask::person(person.clone());
            if let Some(turned) = self.asks(vec![set(to)], person(), counts) {
                let is_waiting = |stage: &Stage, number| {
                    let mut all = stage.waiting().into_iter();
                    all.any(|line| line.number == number)
                };
                if waits.is_some() && !is_waiting(&self.stage, turned) {
                    assert_eq!(self.stage.sound().value(id, "bpm"), Some(to.into()));
                    let what = "a person set a tempo that waits";
                    *counts.entry(what.into()).or_default() += 1;
                }
                let when = dice.pick([When::Now, When::Now, When::Bar]).unwrap();
                if !dice.one_in(3) {
                    self.undoes(turned, person().at(when), counts);
                }
            }
        }
        self.tempos = Some(dice);
        // A person's can bring forward an edit that moves bars.
        self.follows_the_bars(counts);
    }

    /// Puts bars into the whole song or takes some out, sometimes.
    fn moves_bars(&mut self, counts: &mut Counts) {
        let Some(mut dice) = self.bars.take() else {
            return;
        };
        if dice.one_in(4) {
            let n = dice.whole(0, 2) as usize;
            let by = By::new(&self.people[n], 0, 1);
            let ask = match n {
                0 => Ask::person(by),
                _ => Ask::agent(by),
            };
            let start = |song: &Song, bar| {
                let bar = BarBeat { bar, beat: 1.0 };
                time_map(song.records()).ticks_at_bar_beat(bar).unwrap()
            };
            let (bar, long, goes_in) = (dice.whole(1, 9), dice.whole(1, 3), dice.one_in(2));
            let made = self.stage.make_steps(|song| {
                let (at, until) = (start(song, bar), start(song, bar + long));
                let mut draft = song.draft();
                let done = match goes_in {
                    true => draft.insert_bars(at, Ticks(until.0 - at.0), &[]),
                    false => draft.remove_bars(at, until, &[]),
                };
                let (steps, outcome) = draft.done();
                done.is_ok().then_some((steps, outcome.moved_bars))
            });
            if let Some((steps, moved_bars)) = made {
                self.asks(steps, Ask { moved_bars, ..ask }, counts);
            }
        }
        self.bars = Some(dice);
        self.follows_the_bars(counts);
    }

    /// The song is in the loop wherever its bars are now, or goes there. After that there's none, so that what's chosen next is
    /// known here. `moved_bars.rs` has which bars they are.
    fn follows_the_bars(&mut self, counts: &mut Counts) {
        if !std::mem::take(&mut self.bars_moved) {
            return;
        }
        if let Some(now) = self.stage.looping().filter(|now| now.is_on) {
            let song = self.stage.now().song;
            let is_there = self.stage.course().goes_round() == Some((now.from, now.to))
                && song < now.to
                && song.0 >= now.from.0 - self.longest;
            if !is_there && !self.is_free {
                self.goes_there_by_the_next_bar();
            }
            *counts
                .entry("bars moved with a loop on".into())
                .or_default() += 1;
        }
        self.loops(Loops::Remove);
        self.chosen = None;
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

    /// The tracks after each thing that lands soon, as far ahead as loops are asked for.
    fn tracks_to_come(&self) -> Vec<Tracks> {
        let mut ahead = Stage::clone(&self.stage);
        let mut all = vec![];
        if !ahead.is_playing() {
            return all;
        }
        let until = self.played + RATE as i64;
        loop {
            let waiting = ahead.waiting();
            let lands = waiting.iter().filter_map(|w| w.lands);
            let Some(next) = lands.map(|at| at.sample).min().filter(|at| *at <= until) else {
                return all;
            };
            ahead.play_to(next.max(ahead.played()) + 1);
            all.push(tracks_of(ahead.sound()));
            if all.len() > 50 {
                return all;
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
            // The names are those of the tracks that sound where the loop begins. If it isn't clear which those are, none is given notes.
            let mut copies = std::mem::replace(&mut self.tracks_since, vec![tracks_of(sound)]);
            copies.push(tracks_of(sound));
            if asked.iter().any(|(_, ask)| matches!(ask.to, To::Song)) {
                copies.extend(self.tracks_to_come());
            }
            let named = |ask: &players::Ask| {
                let is_it = |tracks: &&Tracks| {
                    let names = tracks.iter().map(|(_, name)| name);
                    names.eq(ask.tracks.iter().map(|(name, _)| name))
                };
                let mut all = copies.iter().filter(is_it);
                let first = all.next()?;
                all.all(|other| other == first).then(|| first.clone())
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
                            let what = match named(&ask) {
                                Some(_) => "it's clear which tracks a loop names",
                                None => "it isn't clear which tracks a loop names",
                            };
                            *counts.entry(what.into()).or_default() += 1;
                            let mut tracks = named(&ask).unwrap_or_default();
                            tracks.retain(|(_, name)| is_clear(&ask, name));
                            Wants::Song(tracks)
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
                    let given = given.and_then(|by| by.given.first());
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
                        Ended::By(_) | Ended::TookBack(_) => "a player was stopped by someone",
                        Ended::TookOver(_) => "a player took over from another",
                        Ended::Failed { .. } => "a player failed",
                        Ended::DidntStart { .. } => "a player didn't start",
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
            let given = given.and_then(|by| by.given.first());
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
        let (Some(number), ask) = (self.some_change(), self.ask()) else {
            return;
        };
        self.undoes(number, ask, counts);
    }

    fn undoes(&mut self, number: u64, ask: Ask, counts: &mut Counts) {
        let listed = self.stage.waiting();
        let mut held = listed.clone();
        held.retain(|w| w.held);
        let (before, course) = (self.stage.sound().clone(), self.course());
        let Ok(asked) = self.stage.undo(number, ask.clone()) else {
            return;
        };
        let mut landed = asked.landed.iter().flat_map(|l| &l.edits);
        let is_back = self.taken_back.remove(&number);
        if is_back && asked.waiting.is_some() {
            // `comes_back_elsewhere` looks at the moment.
            assert!(*self.stage.sound() == before || asked.landed.is_some());
            self.beside.insert(asked.number);
            *counts
                .entry("cancelled, and brought back to wait".into())
                .or_default() += 1;
            return self.landed_now(asked.landed.as_ref(), counts);
        }
        if asked.waiting.is_some() || landed.any(|n| *n == asked.number) {
            return self.check_asked(&asked, &ask, counts);
        }
        // It still waited, over an older one that waits to set the same. So both only leave the queue, as with a cancel. The undo
        // was asked for no later moment than its own.
        let line = listed.iter().find(|w| w.number == number);
        let its = line.expect("it waited").lands;
        let now = self.stage.now().running;
        let asked_for = match ask.when.unwrap_or(When::Now) {
            When::Now => Ok(Some(now)),
            _ if !self.stage.is_playing() => Ok(Some(now)),
            when => course.moment(when, None, &before, &self.launched),
        };
        let is_now = asked_for == Ok(Some(now));
        let its = its.map(|at| at.running);
        assert!(is_now || its.is_none_or(|its| matches!(asked_for, Ok(Some(at)) if at <= its)));
        assert_eq!(self.change(asked.number).undoes, [number]);
        assert!(*self.stage.sound() == before || asked.landed.is_some());
        let news = self.stage.clone().take_news();
        self.note_new_moments(&held, &news, &course, &before);
        self.taken_back.insert(asked.number);
        self.gone.extend([number, asked.number]);
        self.when.push((self.played, asked.number));
        self.when.push((self.played, number));
        *counts
            .entry("undone before it was heard".into())
            .or_default() += 1;
        self.landed_now(asked.landed.as_ref(), counts);
    }

    /// It was cancelled, and a person brings it back at once. From there on everything is as if it had never been cancelled. In a copy
    /// of its own, and without dice, so the session stays what it was.
    fn comes_back_elsewhere(
        &self,
        uncancelled: &Stage,
        was: &Waiting,
        undo: u64,
        counts: &mut Counts,
    ) {
        let mut stage = Stage::clone(&*self.stage);
        // What waited only for the one that was cancelled lands without it.
        if was.held || *stage.sound() != *uncancelled.sound() {
            return;
        }
        let ask = Ask::person(By::new(&self.people[0], 0, 1));
        let asked = stage.undo(undo, ask).unwrap();
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let Some(line) = &asked.waiting else {
            return count("cancelled, and nobody would hear it come back");
        };
        // Nobody would hear it, so it could land right now, and it still needs another.
        if line.held {
            return count("cancelled, and it comes back and is held");
        }
        assert!(*stage.sound() == *uncancelled.sound(), "it's heard early");
        assert_eq!((line.lands, line.asked), (was.lands, was.asked));
        count("cancelled, and it comes back at its own moment");
        let mut other = uncancelled.clone();
        for stage in [&mut stage, &mut other] {
            stage.play();
            stage.play_to(self.played + 8 * 96_000);
        }
        let is_there = |stage: &Stage, number| stage.waiting().iter().any(|w| w.number == number);
        if is_there(&stage, asked.number) && !is_there(&other, was.number) {
            // It's made anew, on the song as it is now. So a swap that was asked for in between comes first.
            let all = made_on(&self.start, stage.song(), &self.gone);
            let mut on = all[&asked.number].iter();
            let still_waits = |n: u64| n > was.number && is_there(&stage, n);
            let is_for_a_newer = on.any(|on| {
                let by = on.node.map_or(0, |(_, by)| by);
                [on.copy, on.of_type, by].into_iter().any(still_waits)
            });
            assert!(is_for_a_newer, "#{} of {was:?}", asked.number);
            return count("cancelled, and it came back for what was swapped since");
        }
        assert!(
            is_there(&stage, asked.number) || !is_there(&other, was.number),
            "{was:?}"
        );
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
        let Some(waiting) = self.dice.pick(self.stage.waiting()) else {
            return;
        };
        let by = By::new(&self.dice.pick(self.people.clone()).unwrap(), 0, 1);
        self.cancels(waiting, by, counts);
    }

    fn cancels(&mut self, waiting: Waiting, by: By, counts: &mut Counts) {
        let mut held = self.stage.waiting();
        held.retain(|w| w.held);
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let (before, course) = (self.stage.sound().clone(), self.course());
        let uncancelled = Stage::clone(&*self.stage);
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
            // Without the cue that was to take the song back into the loop, it plays on where it is.
            let is_outside = |stage: &Stage| {
                let on = stage.looping().filter(|now| now.is_on);
                on.is_some_and(|now| stage.course().round() != Some((now.from, now.to)))
            };
            self.is_free |= is_outside(&uncancelled) && !is_outside(&self.stage);
            return;
        };
        assert_eq!(self.change(undo).undoes, [waiting.number]);
        assert_eq!(self.change(undo).by, by);
        self.taken_back.insert(undo);
        self.comes_back_elsewhere(&uncancelled, &waiting, undo, counts);
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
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
            // What a person's that lands was waiting for comes with it. So does what was due and only waited for some of that.
            let landed = { held.iter() }.filter(|w| !w.is_cue && edits.contains(&w.number));
            let landed: Vec<&Waiting> = landed.collect();
            let persons = |w: &&&Waiting| self.change(w.number).by.who == self.people[0];
            let brought = landed.iter().filter(persons).flat_map(|w| &w.needs);
            let mut brought: BTreeSet<u64> = brought.copied().collect();
            for line in &landed {
                let came = |n: &u64| brought.contains(n) && edits.contains(n);
                if !line.needs.is_empty() && line.needs.iter().all(came) {
                    brought.insert(line.number);
                }
            }
            let late =
                { landed.iter() }.find(|w| !at_once(&w.number) && !brought.contains(&w.number));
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
        self.undoes(turned, ask, counts);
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
        let now = ask.when == Some(When::Now) || (ask.person && ask.when.is_none());
        let when = ask.when;
        let about = about.unwrap_or(Id::MAIN);
        let launches = matches!(acts[..], [Act::Launch { .. } | Act::StartPlayer { .. }]);
        let at_once = now || !launches;
        let who = ask.by.who.clone();
        let was = self.was();
        let is_a_persons = ask.person;
        self.plays = self.stage.is_playing();
        let begins = !self.plays && matches!(acts[..], [Act::Play { from: None }]);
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
                // An agent's that still waited for its clip can give way to it.
                let mut others = landed.cues.clone();
                others.retain(|cue| *cue != asked.number);
                let others = Landed {
                    cues: others,
                    ..landed.clone()
                };
                if begins {
                    // Those were launched before it, and begin again with the rest.
                    self.landed_now(Some(&others), &mut Counts::new());
                    assert_eq!(self.stage.now().song, self.stage.play_marker());
                }
                self.does(&who, &acts, landed.at.running, &clips);
                // What else goes round now, so what waits for `loop` can have another moment. A track also begins afresh when its
                // player stops, and then the same clip still goes round.
                let players = matches!(acts[..], [Act::StartPlayer { .. } | Act::EndPlayer { .. }]);
                let changed = begins || !landed.afresh.is_empty();
                if changed && landed.edits.is_empty() && !players {
                    self.moved_right(&was);
                }
                if who == self.people[0] {
                    self.at_once = acts;
                }
                if !begins {
                    self.landed_now(Some(&others), &mut Counts::new());
                }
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
        // If the loop's bars have moved away already, what goes round are the old ones, and this is a jump past the loop.
        let is_in = self.stage.course().goes_round() == Some((start, end));
        self.is_free = !is_in || !self.stage.is_playing();
        if self.dice.one_in(2) {
            let bar = self.stage.time_map().bar_beat(start).bar;
            let ask = Ask::agent(By::new(&self.people[1], 0, 1)).at(When::AtBar(bar));
            let dice = &mut self.dice;
            let steps = self
                .stage
                .make_steps(|song| with_a_far_end(allowed(song, dice)));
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
            if let Told::Moved { from: None, to, .. } = news.what {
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
                match self.marks.take() {
                    Some(mut dice) => {
                        match dice.one_in(2) {
                            true => self.plays_at_the_marker(&mut dice, counts),
                            false => self.stage.play(),
                        }
                        self.marks = Some(dice);
                    }
                    None => self.stage.play(),
                }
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
        self.plays = self.stage.is_playing();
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

    /// Every line says what undid it, if that still counts. An undo counts unless a newer one that counts undid it.
    fn says_what_is_undone(&self, counts: &mut Counts) {
        let mut undone: BTreeMap<u64, &Change> = BTreeMap::new();
        for change in self.stage.song().since(0).rev() {
            if !undone.contains_key(&change.number) {
                for number in &change.undoes {
                    undone.entry(*number).or_insert(change);
                }
            }
        }
        for line in self.stage.waiting() {
            let undo = undone.get(&line.number).map(|undo| UndoneBy {
                number: undo.number,
                who: undo.by.who.clone(),
            });
            if undo.is_some() {
                *counts.entry("undone, and still waits".into()).or_default() += 1;
            }
            assert_eq!(line.undone_by, undo, "{line:?}");
        }
    }

    /// With nothing more asked, whatever lands by itself and wasn't in a person's list changes nothing. It only comes back
    /// into it when the song goes elsewhere or its bars move, so that an undo now lands before it (#1678).
    fn nothing_is_heard_of_what_is_hidden(&self, counts: &mut Counts) {
        // It plays on to the last thing that waits. That can be hours away, with every loop of a player in between. So here the
        // players are stopped first, and if one is still to start it isn't looked at.
        let starts = |act: &Act| matches!(act, Act::StartPlayer { .. });
        let waiting = self.stage.waiting();
        if waiting.iter().any(|line| line.acts.iter().any(starts)) {
            return;
        }
        let hidden = waiting.iter().map(|w| w.number);
        let hidden = hidden.filter(|n| self.stage.is_settled(*n));
        let mut hidden: BTreeSet<u64> = hidden.collect();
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
        let moments = |ahead: &Stage| {
            let all = ahead.waiting().into_iter();
            let all = all.map(|w| (w.number, w.lands.map(|at| at.running)));
            all.collect::<BTreeMap<u64, Option<Ticks>>>()
        };
        let mut turns = 0;
        while let Some(last) = ends(&ahead) {
            turns += 1;
            assert!(turns < 500, "it goes on for ever");
            if !ahead.is_playing() {
                ahead.play(); // a cue stopped it
            }
            let mut moments_were = moments(&ahead);
            while let Some(landed) = ahead.play_to_next(last + 32) {
                if !landed.edits.is_empty() && landed.edits.iter().all(|n| hidden.contains(n)) {
                    let differs = comes_to(&landed.facts);
                    let edits = &landed.edits;
                    assert!(
                        differs.is_empty(),
                        "{edits:?} should be in the list: {differs:?}"
                    );
                    *counts.entry("hidden, and not heard".into()).or_default() += 1;
                }
                let now = moments(&ahead);
                let listed = now.keys().copied();
                let listed = listed.filter(|n| hidden.contains(n) && !ahead.is_settled(*n));
                let back: Vec<u64> = listed.collect();
                for back in &back {
                    let mut newer = now.range(back..);
                    let moved = newer.any(|(n, at)| moments_were.get(n) != Some(at));
                    // Or it was left out because a newer one that lands before it sets the same, and only until then it's listed.
                    let sets = |n: u64| {
                        let facts = self.change(n).facts.iter();
                        facts.map(|fact| (fact.id(), field_of(fact)))
                    };
                    let its = now[back].unwrap_or(Ticks(i64::MAX));
                    let covers = |(n, at): (&u64, &Option<Ticks>)| {
                        let is_edit = self.stage.song().change(*n).is_some();
                        let is_first = n > back && at.is_some_and(|at| at <= its);
                        is_edit
                            && is_first
                            && sets(*n).any(|spot| sets(*back).any(|own| own == spot))
                    };
                    let is_covered = now.iter().any(covers);
                    assert!(moved || is_covered, "{back} came back by {landed:?}");
                    let what = match moved {
                        true => "hidden, and back after a moment moved",
                        false => "hidden, and back until a newer one lands",
                    };
                    *counts.entry(what.into()).or_default() += 1;
                }
                hidden.retain(|n| !back.contains(n));
                moments_were = now;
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
        for now in landed {
            let at = now.at.sample;
            self.when.extend(now.edits.iter().map(|n| (at, *n)));
            self.waited_for_their_swaps(&self.landed, &now.edits, counts);
            self.keeps_what_was_said(now, counts);
            let edits = now.edits.iter();
            edits.for_each(|n| assert!(self.landed.insert(*n), "it lands once"));
            let mut edits = now.edits.iter();
            self.bars_moved |= edits.any(|n| !self.change(*n).moved_bars.is_empty());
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
        self.tracks_since.push(tracks_of(self.stage.sound()));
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
                let is_late = matches!(line.asked, When::AtBar(_)) || is_after_the_end(line);
                assert!(is_late, "{line:?}");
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
            // Rule 1: no other one that's waiting would let a person's land. What's already undone doesn't count as making room. For
            // more of them together the stage only looks so many ways, so now and then it misses some. Those are counted, and
            // still land in the end.
            if line.who == self.people[0] && !self.beside.contains(&line.number) {
                assert!(!line.loading.is_empty(), "rule 1: {line:?}");
                let others = waiting.iter().filter(|w| !w.is_cue).map(|w| w.number);
                let others: Vec<u64> = others.filter(|n| *n != line.number).collect();
                let undone_by = |n: &u64| self.stage.song().undone_by(*n);
                for other in others.iter().filter(|n| undone_by(n).is_none()) {
                    let ready = self.is_ready(&self.landed, &[line.number, *other].into());
                    assert!(!ready, "#{other} would let it land: {line:?}");
                }
                for _ in 0..8 {
                    let some = others.iter().copied().filter(|_| !dice.one_in(3));
                    let mut group: BTreeSet<u64> = some.chain([line.number]).collect();
                    let whole = group.clone();
                    group.retain(|n| {
                        *n == line.number || undone_by(n).is_none_or(|undo| whole.contains(&undo))
                    });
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

    /// Recording goes on and off, in a copy of its own, while a hand turns some knobs and others go on with what they do. The throws are
    /// looked for ahead, so the session stays what it was.
    fn records_elsewhere(&self, counts: &mut Counts) {
        let mut stage = Stage::clone(&*self.stage);
        let mut dice = self.dice.clone();
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        let by = By::new(&self.people[0], 0, 1);
        let song = stage.sound();
        let knobs = song.of(Kind::Node).flat_map(|(node, record)| {
            let is = record.get("is").and_then(Value::text);
            let info = is.and_then(|is| song.nodes().get(is));
            let all = info.map_or(&[][..], |info| &info.settings);
            let all = all.iter().filter_map(|of| match of.holds {
                Hold::Number { low, high } => Some((of.id.to_string(), low, high)),
                _ => None,
            });
            all.map(move |(id, low, high)| (node, id, low, high))
        });
        let knobs: Vec<(Id, String, f64, f64)> = knobs.collect();
        stage.play();
        stage.starts_recording(&by.who);
        let (mut turned, mut held) = (BTreeSet::new(), None);
        for _ in 0..30 {
            match dice.whole(1, 10) {
                1..=4 => {
                    let one = held.take().or_else(|| dice.pick(knobs.clone()));
                    let Some((node, id, low, high)) = one else {
                        return;
                    };
                    let value = low + (high - low) * dice.whole(0, 100) as f64 / 100.0;
                    if stage.turns(node, &id, value.into(), &by.who) {
                        turned.insert((node, id.clone()));
                        held = Some((node, id, low, high));
                    }
                }
                5 | 6 => {
                    let Some((node, id, ..)) = held.take() else {
                        continue;
                    };
                    let is = stage.are_at(&[(node, id.clone())]);
                    let went = stage.lets_go_recording(&[(node, id.clone())], &by).unwrap();
                    if !went.held.is_empty() {
                        let here = stage.are_at(&[(node, id)]);
                        assert_eq!(here, is, "letting go is no jump");
                        count("a recorded knob was let go");
                    } else {
                        stage.holds(node, &id);
                    }
                }
                7 => {
                    let steps = stage.make_steps(|song| with_a_far_end(allowed(song, &mut dice)));
                    let agent = By::new(&self.people[1], 0, 1);
                    let _ = stage.edit(steps, Ask::agent(agent).at(When::Beat));
                }
                8 => {
                    let from = Some(Ticks(dice.whole(0, 40) * 480));
                    let ask = Ask::person(by.clone()).at(When::Now);
                    stage.cue("jump", vec![Act::Play { from }], ask).unwrap();
                }
                9 => match stage.recording() {
                    Some(_) => drop(stage.stops_recording(&by).unwrap()),
                    None => drop(stage.starts_recording(&by.who)),
                },
                _ => {
                    let last = stage.song().since(0).next_back().map(|one| one.number);
                    if let Some(last) = last.filter(|_| dice.one_in(3)) {
                        let _ = stage.undo(last, Ask::person(by.clone()));
                    }
                }
            }
            // It stays where it was left until something says that it's another's.
            let waits: Vec<(Id, String)> = stage
                .coming_back()
                .into_iter()
                .map(|one| (one.node, one.setting))
                .collect();
            let were = stage.are_at(&waits);
            let to = stage.played() + dice.whole(1, 60_000);
            let coming = stage.coming(to);
            let mut came = vec![];
            while let Some(landed) = stage.play_to_next(to) {
                came.push(landed);
            }
            // What a player will give isn't known before, so only what goes back is compared.
            let back = |landed: Vec<Landed>| -> Vec<(Ticks, Vec<(Id, String)>)> {
                let each = landed.into_iter().map(|mut one| {
                    one.settings.retain(|which| waits.contains(which));
                    (one.at.running, one.settings)
                });
                each.filter(|(_, settings)| !settings.is_empty()).collect()
            };
            assert_eq!(back(coming), back(came), "what was coming");
            let still = stage.coming_back();
            let is = stage.are_at(&waits);
            for ((which, was), is) in waits.iter().zip(were).zip(is) {
                let is_it = |one: &ComesBack| (one.node, &one.setting) == (which.0, &which.1);
                if still.iter().any(is_it) {
                    assert_eq!(is, was, "{which:?} waits");
                } else {
                    count("a recorded knob went back to its line");
                }
            }
            if stage.has_recorded() {
                stage.writes_recording(&by).unwrap();
                count("a recording was written");
            }
        }
        let _ = stage.stops_recording(&by).unwrap();
        stage.song().records().check().unwrap();
        stage.sound().check().unwrap();
    }

    /// "Keep as notes" for each player that has a full loop, in copies of their own.
    fn keeps_as_notes_elsewhere(&self, counts: &mut Counts) {
        for (player, _) in self.stage.players() {
            let Ok(kept) = self.stage.notes_to_keep(player) else {
                continue;
            };
            let mut stage = Stage::clone(&*self.stage);
            let steps = stage.make_steps(|song| {
                let mut draft = song.draft();
                draft.replace_notes(kept.clone()).unwrap();
                draft.done().0
            });
            let ask = Ask::person(By::new(&self.people[0], 0, 1)).at(When::Now);
            let Some(made) = stage.edit(steps, ask.ending(player)).unwrap() else {
                continue; // they're there already
            };
            let count = counts.entry("a player's notes were kept".into());
            *count.or_default() += 1;
            assert!(matches!(stage.player(player), PlayerIs::Ended { .. }));
            stage.song().records().check().unwrap();
            stage.sound().check().unwrap();
            let sounds = |note: &NewNote| (note.at, note.pitch, note.len, note.vel);
            let mut gave: Vec<_> = kept.notes.iter().map(sounds).collect();
            gave.sort_unstable();
            gave.dedup_by_key(|(at, pitch, ..)| (*at, *pitch));
            let song = stage.song().records();
            let written = translator::notes(song, kept.clip).unwrap();
            assert_eq!(written.len(), gave.len(), "{made:?}");
        }
    }

    /// "Stop agents", in a copy of its own, so the session stays what it was.
    fn all_agents_stop_elsewhere(&self, counts: &mut Counts) {
        let mut stage = Stage::clone(&*self.stage);
        let person = &self.people[0];
        let (before, waited) = (stage.song().records().clone(), stage.waiting());
        let (tracks, soloed) = (stage.tracks(), stage.soloed());
        let stopped = stage.stop_agents(By::new(person, 0, 1)).unwrap();
        let mut count = |what: &str| *counts.entry(what.into()).or_default() += 1;
        if !stopped.stays.is_empty() {
            count("agents stopped, and an edit stayed");
        }
        // A cut of a person's that only waited for one of these lands now.
        let landed = stopped.landed.as_ref();
        let landed: BTreeSet<u64> = landed.iter().flat_map(|l| l.edits.clone()).collect();
        for one in waited.iter().filter(|w| w.who == *person) {
            let still = stage.waiting().iter().any(|w| w.number == one.number);
            // What was to take the song back into the loop isn't needed once the loop's bars are under it again.
            let is_back =
                one.acts == [Act::Loop(Loops::On)] && stage.course().goes_round().is_some();
            assert!(still || is_back || landed.contains(&one.number), "{one:?}");
        }
        let undo = stopped.undo;
        for one in stage.waiting().iter().filter(|w| w.who != *person) {
            // What keeps the loop going is the stage's own.
            if one.is_cue {
                assert_eq!(one.acts, [Act::Loop(Loops::On)], "{one:?}");
                continue;
            }
            // With an edit of the same thing since, one can wait together with what undid it.
            let undone = stage.song().undone_by(one.number);
            let stays = stopped.stays.contains(&one.number);
            assert!(stays || undone.is_some(), "{one:?} of {stopped:?}");
        }
        if landed.is_empty() {
            assert_eq!(plain(stage.sound()), plain(self.stage.sound()));
            assert_eq!(stage.tracks(), tracks);
            assert_eq!(stage.soloed(), soloed);
        }
        let now = stage.now().running;
        for one in stage.settings() {
            let goes = matches!(one.line.by, Taker::Ramp { to, .. } if to.0 > now);
            assert!(!goes || one.line.who == *person, "{one:?}");
        }
        for (_, is) in stage.players() {
            let (PlayerIs::Running { by, .. } | PlayerIs::Starting { by }) = is else {
                continue;
            };
            assert_eq!(by, *person);
        }
        stage.sound().check().unwrap();
        if let Some(undo) = undo {
            count("agents stopped, with edits waiting");
            let mut again = stage.song().clone();
            again.undo(undo, By::new(person, 0, 1)).unwrap();
            assert!(*again.records() == before, "one undo brings all back");
        }
        // One that lands after all lands with what undid it, or later, and is never heard.
        let undone = stopped.undo.map_or(vec![], |undo| {
            stage.song().change(undo).unwrap().undoes.clone()
        });
        let mut undo_is_in = false;
        let mut lands = |all: &[Landed]| {
            for one in all {
                undo_is_in |= undo.is_some_and(|undo| one.edits.contains(&undo));
                let alone = one.edits.iter().find(|n| !undo_is_in && undone.contains(n));
                assert_eq!(alone, None, "it's heard: {one:?} of {stopped:?}");
            }
        };
        lands(stopped.landed.as_slice());
        // Rule 1: what a person does now is heard at once, also while a cancelled edit still waits with its undo. Or it waits for a
        // recording. The throws are looked for ahead, so the session stays what it was.
        let mut dice = self.dice.clone();
        let has_undone = stage.waiting().iter().any(|w| undone.contains(&w.number));
        for _ in 0..3 {
            let steps = stage.make_steps(|song| with_a_far_end(allowed(song, &mut dice)));
            let ask = Ask::person(By::new(person, 0, 1));
            let Ok(Some(asked)) = stage.edit(steps, ask) else {
                continue;
            };
            lands(asked.landed.as_slice());
            while stage.is_behind() {
                lands(stage.looks_on().as_slice());
            }
            let still = |w: &&Waiting| stage.waiting().iter().any(|line| line.number == w.number);
            if let Some(waiting) = asked.waiting.as_ref().filter(still) {
                assert!(
                    !waiting.loading.is_empty(),
                    "rule 1: {waiting:?} after {stopped:?}"
                );
                count("agents stopped, and then a person's waited for a recording");
            } else if has_undone {
                count("agents stopped, and a person's was heard while a cancelled one waited");
            }
        }
        // Without the song's end in the way, all that's left lands, and then the sound is the song.
        let by = || Ask::person(By::new(person, 0, 1)).at(When::Now);
        let no_loop = stage.cue("no loop", vec![Act::Loop(Loops::Remove)], by());
        lands(no_loop.unwrap().landed.as_slice());
        for _ in 0..50 {
            stage.play();
            while stage.is_behind() {
                lands(stage.looks_on().as_slice());
            }
            // The next can be months away, with every loop of a player in between.
            for (player, is) in stage.players() {
                if matches!(is, PlayerIs::Running { .. } | PlayerIs::Starting { .. }) {
                    let ended = stage.cue("ended", vec![Act::EndPlayer { player }], by());
                    lands(ended.unwrap().landed.as_slice());
                }
            }
            if let Some(file) = stage.waiting().iter().find_map(|w| w.loading.first()) {
                lands(stage.loaded(&[file]).as_slice());
                continue;
            }
            let waiting = stage.waiting();
            let next = waiting.iter().filter_map(|w| w.lands);
            let Some(next) = next.min_by_key(|at| at.running) else {
                break;
            };
            lands(&stage.play_to(next.sample + 32));
        }
        if stage.waiting().is_empty() {
            assert!(stage.sound() == stage.song().records());
            count("agents stopped, and all the rest landed");
        }
    }

    /// What one landing didn't get to. After that nobody's change is held that could land: `nothing_more_can_land` sees to that.
    fn looks_on(&mut self, counts: &mut Counts) {
        let mut rounds = 0;
        while self.stage.is_behind() {
            rounds += 1;
            assert!(rounds < 1000, "it looks on for ever");
            let landed = self.stage.looks_on();
            if landed.is_some() {
                *counts.entry("landed by looking on".into()).or_default() += 1;
            }
            self.landed_now(landed.as_ref(), counts);
        }
        if rounds > 0 {
            *counts.entry("looked on".into()).or_default() += 1;
        }
    }

    /// Loads every recording that the list says is loading.
    fn loads_all(&mut self, counts: &mut Counts) {
        while let Some(file) = self.stage.waiting().iter().find_map(|w| w.loading.first()) {
            self.loaded.insert(file.to_string());
            let landed = self.stage.loaded(&[file]);
            self.landed_now(landed.as_ref(), counts);
            self.looks_on(counts);
        }
    }

    /// Plays on until nothing is waiting. Then the sound is the song.
    fn finish(mut self, counts: &mut Counts) {
        self.nothing_waits_for_nothing(counts);
        self.loops(Loops::Remove);
        self.stage.play();
        self.loads_all(counts);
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
            self.looks_on(&mut Counts::new());
            // What lands can make another one need a recording.
            self.loads_all(&mut Counts::new());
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

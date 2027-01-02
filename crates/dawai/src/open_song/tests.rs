//! Whatever's done to an open song, what it plays is what landed. These look at the plan inside. What can be seen from
//! outside is in `tests/plays.rs`.
use super::*;
use common::{by, told};
use song::random::{Dice, allowed};
use song::{Fact, Who};
use stage::{Act, When};
use std::collections::BTreeMap;

#[path = "../../../translator/tests/common/mod.rs"]
mod common;
#[path = "versions/tests.rs"]
mod versions;

/// The plan is always the one a new translator makes, so nothing that landed was kept from it.
#[track_caller]
fn nothing_was_missed(open: &mut OpenSong, by: &str) {
    let moving = link::Dawai::moving(open);
    let kept = told(&open.plan(Ticks(0)).unwrap());
    let (sound, performed) = (open.stage.sound(), open.stage.performed(Ticks(0)));
    let mut new = Translator::default();
    // What a window is told comes from the same curves.
    assert_eq!(moving, open.stage.moving(&mut new), "missed by {by}");
    let new = new.plan(sound, &performed, &open.recordings);
    assert!(kept == told(&new.unwrap()), "missed by {by}");
}

/// Whether a landing has something the translator keeps.
fn matters(landed: &Landed) -> bool {
    let kept = |fact: &Fact| {
        matches!(
            fact.id().kind(),
            Kind::Note | Kind::Clip | Kind::Curve | Kind::Point
        )
    };
    landed.facts.iter().any(kept)
}

/// How often each way of landing something had notes or points in it.
type Counts = BTreeMap<&'static str, u64>;

/// From this many on, every way of landing something has to have been tried. Each session ends with a recording that a note waits
/// for, because by luck alone that's in one of six. Now it lands a note in nine of ten, and an undo does in two of three. With
/// fewer sessions it isn't asked.
/// `checks/deep/song-open-random-sessions` runs many more.
const FULL: u64 = 10;

/// Within so many steps of 2,000 samples there has to be one in which nothing lands. That's 8 seconds.
const STEPS: usize = 200;

fn session(seed: u64, counts: &mut Counts) {
    let mut dice = Dice::new(seed.wrapping_mul(0xd1342543de82ef95));
    let song = crate::test_song(seed as u32).unwrap();
    let mut open = OpenSong::new(song, Moves::Steps);
    let ask = |dice: &mut Dice| {
        let who = dice.pick(["person", "agent 1", "agent 2"]).unwrap();
        let ask = Ask {
            person: who == "person",
            ..Ask::person(By::new(&Who::new(who), 0, 1))
        };
        match dice.whole(1, 3) {
            1 => ask.at(When::Beat),
            2 => ask.at(When::Now),
            _ => ask,
        }
    };
    open.play().unwrap();
    for _ in 0..80 {
        let (way, landed) = match dice.whole(1, 20) {
            1..=8 => {
                let mut steps = open.make_steps(|song| allowed(song, &mut dice));
                for step in &mut steps {
                    // A song's name has rules of dawai's own, which these don't know.
                    if let Step::Set {
                        id: Id::SONG,
                        field,
                        to,
                    } = step
                        && field == "name"
                    {
                        *to = Some("Rain".into());
                    }
                }
                let asked = open.edit(steps, ask(&mut dice)).unwrap();
                ("an edit", asked.and_then(|asked| asked.landed))
            }
            9..=11 => {
                let newest = open.stage.song().since(0).next_back().unwrap().number as i64;
                let number = dice.whole((newest - 6).max(1), newest) as u64;
                match open.undo(number, ask(&mut dice)) {
                    Ok(asked) => ("an undo", asked.landed),
                    Err(_) => continue,
                }
            }
            12..=14 => {
                let waiting = open.stage.waiting();
                let Some(waiting) = dice.pick(waiting) else {
                    continue;
                };
                match open.cancel(waiting.number, ask(&mut dice).by) {
                    Ok(cancelled) => ("cancelling", cancelled.landed),
                    Err(_) => continue,
                }
            }
            15 | 16 => {
                let samples = open.stage.song().records().of(Kind::Sample);
                let files = samples.filter_map(|(_, s)| Some(s.get("file")?.text()?.to_string()));
                let Some(file) = dice.pick(files) else {
                    continue;
                };
                let sound = vec![[0.1; 2]; dice.whole(1, 2_000) as usize];
                (
                    "a recording that's loaded",
                    open.loaded(vec![(&file, RATE, sound)]),
                )
            }
            17 => {
                open.pause().unwrap();
                nothing_was_missed(&mut open, "pausing");
                open.play().unwrap();
                continue;
            }
            _ => {
                let much = dice.whole(1, 30_000) as usize;
                let landed = open.go_on(much, |_| {}).unwrap();
                nothing_was_missed(&mut open, "going on");
                if landed.iter().any(matters) {
                    *counts.entry("going on").or_default() += 1;
                }
                continue;
            }
        };
        nothing_was_missed(&mut open, way);
        everything_waits_its_turn(&open);
        if landed.is_some_and(|landed| matters(&landed)) {
            *counts.entry(way).or_default() += 1;
        }
    }
    if waits_for_a_recording(&mut open).is_some_and(|landed| matters(&landed)) {
        *counts.entry("a recording that's loaded").or_default() += 1;
    }
    // And the player has all of it soon after the last.
    for _ in 0..20 {
        open.go_on(2_000, |_| {}).unwrap();
        everything_waits_its_turn(&open);
    }
    // What lands in the last step can still be on its way to the player. So it's looked at after one in which nothing landed.
    let nothing_lands = (0..STEPS).any(|_| {
        let landed = open.go_on(2_000, |_| {}).unwrap();
        everything_waits_its_turn(&open);
        landed.is_empty()
    });
    assert!(nothing_lands, "seed {seed}: something lands all the time");
    assert!(!open.is_unheard(), "seed {seed}");
}

/// Plans never queue up, and none was refused.
#[track_caller]
fn everything_waits_its_turn(open: &OpenSong) {
    if let Some(heard) = &open.heard {
        assert!(heard.away.len() <= AWAY);
        assert_eq!(heard.refused, None);
    }
}

#[test]
fn whatever_makes_something_land_the_translator_is_told() {
    sessions(6, 2);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn whatever_makes_something_land_the_translator_is_told_in_full() {
    sessions(1, FULL);
}

fn sessions(from: u64, usual: u64) {
    let from_outside = |name, usual| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse::<u64>().expect("a number"))
    };
    let first = from_outside("DAWAI_SEED", from);
    let sessions = from_outside("DAWAI_SESSIONS", usual);
    let mut counts = Counts::new();
    for seed in first..first + sessions {
        println!("DAWAI_SEED={seed} DAWAI_SESSIONS=1");
        session(seed, &mut counts);
    }
    println!("{counts:?}");
    if sessions >= FULL {
        for way in [
            "an edit",
            "an undo",
            "a recording that's loaded",
            "going on",
        ] {
            assert!(counts.contains_key(way), "nothing landed by {way}");
        }
    }
}

/// Changes a note together with a new recording, so that it only lands once that's loaded. Nothing if there's no note.
fn waits_for_a_recording(open: &mut OpenSong) -> Option<Landed> {
    let (note, vel) = {
        let mut notes = open.stage.song().records().of(Kind::Note);
        let (id, note) = notes.next()?;
        (id, note.get("vel")?.whole()?)
    };
    let sample = open.make_steps(|song| song.new_id(Kind::Sample));
    let fields: [(&str, Value); 5] = [
        ("name", "Last".into()),
        ("file", "last.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    let other = if vel == 3 { 4 } else { 3 };
    let steps = vec![Step::make(sample, fields), Step::set(note, "vel", other)];
    let asked = open.edit(steps, Ask::person(by())).unwrap()?;
    assert_eq!(asked.landed, None, "it isn't loaded");
    nothing_was_missed(open, "an edit that waits");
    let landed = open.loaded(vec![("last.wav", RATE, vec![[0.1; 2]; 100])]);
    nothing_was_missed(open, "a recording that's loaded");
    everything_waits_its_turn(open);
    landed
}

/// The first note and the last, which are in clips of their own: the translator keeps the notes of each clip.
fn two_notes(open: &OpenSong) -> [Id; 2] {
    let records = open.stage.song().records();
    let notes: Vec<Id> = records.of(Kind::Note).map(|(id, _)| id).collect();
    [notes[0], notes[notes.len() - 1]]
}

#[test]
fn an_edit_and_its_undo_are_told() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let [note, _] = two_notes(&open);
    open.play().unwrap();
    let edit = vec![Step::set(note, "vel", 3)];
    let edit = open.edit(edit, Ask::person(by())).unwrap().unwrap();
    assert!(edit.landed.is_some());
    nothing_was_missed(&mut open, "an edit");
    let undo = open.undo(edit.number, Ask::person(by())).unwrap();
    assert!(undo.landed.is_some());
    nothing_was_missed(&mut open, "an undo");
}

#[test]
fn all_that_lands_in_one_step_is_told() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    open.play().unwrap();
    for (note, bar) in two_notes(&open).into_iter().zip([2, 3]) {
        let ask = Ask::agent(by()).at(When::AtBar(bar));
        open.edit(vec![Step::set(note, "vel", 3)], ask).unwrap();
    }
    let landed = open.go_on(8 * RATE as usize, |_| {}).unwrap();
    assert_eq!(landed.len(), 2, "each at its own bar");
    nothing_was_missed(&mut open, "going on");
}

/// A recording that finishes loading lets an edit land that waited for it, and what plays has to hear of that. dawai's random
/// sessions noticed this once, until a new rule changed what their seeds give (#469).
#[test]
fn what_a_loaded_recording_lets_land_is_told() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let [note, _] = two_notes(&open);
    open.play().unwrap();
    let kick = open.make_steps(|song| song.new_id(Kind::Sample));
    let fields: [(&str, Value); 5] = [
        ("name", "Kick".into()),
        ("file", "kick.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    let steps = vec![Step::make(kick, fields), Step::set(note, "vel", 3)];
    let asked = open.edit(steps, Ask::person(by())).unwrap().unwrap();
    assert_eq!(asked.landed, None, "it isn't loaded");
    nothing_was_missed(&mut open, "an edit that waits");
    let loaded = open.loaded(vec![("kick.wav", RATE, vec![[0.5; 2]; 100])]);
    assert!(matters(&loaded.expect("it was waited for")));
    nothing_was_missed(&mut open, "a recording that's loaded");
}

/// Nothing lands then, because no edit was waiting for it. But from then on it can be heard.
#[test]
fn a_recording_that_was_in_the_song_from_the_start_can_be_loaded() {
    let mut song = crate::test_song(1).unwrap();
    let track = song.records().of(Kind::Track).next().unwrap().0;
    let [node, kick] = [Kind::Node, Kind::Sample].map(|kind| song.new_id(kind));
    let sample: [(&str, Value); 5] = [
        ("name", "Kick".into()),
        ("file", "kick.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    let grains: [(&str, Value); 5] = [
        ("in", track.into()),
        ("is", "grains".into()),
        ("name", "Grains".into()),
        ("on", true.into()),
        ("set.sample", kick.into()),
    ];
    let steps = vec![Step::make(kick, sample), Step::make(node, grains)];
    song.edit(steps, by()).unwrap();
    let mut open = OpenSong::new(song, Moves::Steps);
    let before = told(&open.plan(Ticks(0)).unwrap());
    let kick = ("kick.wav", RATE, vec![[0.5; 2]; 100]);
    assert_eq!(open.loaded(vec![kick]), None);
    assert!(told(&open.plan(Ticks(0)).unwrap()) != before);
}

/// Cancelling seldom makes anything land, and then it's easily forgotten.
#[test]
fn what_lands_because_something_was_cancelled_is_told_too() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let louder = open.stage.song().records().of(Kind::Note).next().unwrap().0;
    let kick = open.make_steps(|song| song.new_id(Kind::Sample));
    let agent = |when| Ask::agent(by()).at(when);
    open.play().unwrap();
    open.go_on(100, |_| {}).unwrap();

    // A person's recording isn't loaded, so it waits. So does what renames it, which makes a note louder as well.
    let fields: [(&str, Value); 5] = [
        ("name", "Kick".into()),
        ("file", "kick.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 100i64.into()),
        ("channels", 1i64.into()),
    ];
    let person = Ask {
        person: true,
        ..agent(When::Now)
    };
    let brings = open.edit(vec![Step::make(kick, fields)], person);
    let brings = brings.unwrap().unwrap();
    let renames = vec![
        Step::set(kick, "name", "Kick again"),
        Step::set(louder, "vel", 3),
    ];
    let renames = open.edit(renames, agent(When::Now)).unwrap().unwrap();
    assert_eq!((brings.landed, renames.landed), (None, None));
    // That's undone at bar 20. So the recording can be taken back, and then there's nothing to load.
    open.undo(renames.number, agent(When::AtBar(20))).unwrap();
    let cancelled = open.cancel(brings.number, by()).unwrap();
    let landed = cancelled.landed.expect("something lands");
    assert!(matters(&landed), "{landed:?}");
    nothing_was_missed(&mut open, "cancelling");
}

/// With many edits held, one landing doesn't get to all of them. dawai looks on by itself, and what plays has to hear of what
/// lands then. #1354
#[test]
fn what_lands_by_looking_on_is_told() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let track = open
        .stage
        .song()
        .records()
        .of(Kind::Track)
        .next()
        .unwrap()
        .0;
    let louder = two_notes(&open)[0];
    let person = |open: &mut OpenSong, step| {
        let asked = open.edit(vec![step], Ask::person(by())).unwrap();
        asked.expect("it changes something")
    };
    let sample = |open: &mut OpenSong, file: &str| {
        let id = open.make_steps(|song| song.new_id(Kind::Sample));
        let fields: [(&str, Value); 5] = [
            ("name", "Take".into()),
            ("file", file.into()),
            ("rate", 48_000i64.into()),
            ("frames", 100i64.into()),
            ("channels", 1i64.into()),
        ];
        assert_eq!(person(open, Step::make(id, fields)).landed, None);
        id
    };
    let there = sample(&mut open, "there.wav");
    open.loaded(vec![("there.wav", RATE, vec![[0.5; 2]; 100])]);
    open.play().unwrap();
    open.go_on(100, |_| {}).unwrap();

    // Each could be helped by more than its recording, because its node has been given another name since. So each takes long.
    let mut held = vec![];
    for n in 0..40 {
        let take = sample(&mut open, &format!("{n}.wav"));
        let node = open.make_steps(|song| song.new_id(Kind::Node));
        let fields: [(&str, Value); 5] = [
            ("in", track.into()),
            ("is", "grains".into()),
            ("name", "Grains".into()),
            ("on", true.into()),
            ("set.sample", take.into()),
        ];
        let asked = person(&mut open, Step::make(node, fields));
        assert_eq!(asked.landed, None, "its recording isn't loaded");
        person(&mut open, Step::set(node, "name", "Other"));
        held.push((node, asked.number));
    }
    let rests = |open: &mut OpenSong| {
        let rounds = (0..10_000).take_while(|_| open.work_on_the_list());
        assert!(rounds.count() < 10_000, "it never rests");
        assert!(!open.stage.is_behind());
    };
    rests(&mut open);

    // The last of them can land with an agent's edit, that makes a note louder too.
    let (node, number) = held[39];
    let steps = vec![
        Step::set(node, "set.sample", there),
        Step::set(louder, "vel", 3),
    ];
    let helps = open.edit(steps, Ask::agent(by())).unwrap().unwrap();
    let waits = |open: &OpenSong, number| {
        open.stage
            .waiting()
            .iter()
            .any(|line| line.number == number)
    };
    assert!(open.stage.is_behind() && waits(&open, number) && waits(&open, helps.number));
    rests(&mut open);
    assert!(!waits(&open, number) && !waits(&open, helps.number));
    let vel = open.stage.sound().get(louder).unwrap().get("vel").unwrap();
    assert_eq!(vel.whole(), Some(3));
    nothing_was_missed(&mut open, "looking on");
}

/// An agent only hears of what became of its loop or its bar with its next call, so it's kept until then. The person sees it.
#[test]
fn what_became_of_an_agents_loop_and_bar_is_kept_for_it_and_told_once() {
    let ask = |who: &str| Ask::agent(By::new(&Who::new(who), 0, 1));
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let map = open.stage.time_map().clone();
    let bars = |first: i64, last: i64| {
        let start = |bar| map.ticks_at_bar_beat(time::BarBeat { bar, beat: 1.0 });
        let (from, to) = (start(first).unwrap(), start(last + 1).unwrap());
        vec![Act::Loop(stage::Loops::These { from, to })]
    };
    open.cue("loop", bars(1, 2), ask("a1").at(When::Now))
        .unwrap();
    open.play().unwrap();
    open.go_on(300_000, |_| {}).unwrap();
    let level = open.stage.sound().own_node(Id::MAIN, song::Part::Level);
    let louder = Step::set(level.unwrap(), "set.level", -3.0);
    let asked = open.edit(vec![louder], ask("a2").at(When::AtBar(1)));
    let waits = asked.unwrap().unwrap().number;
    let theirs = open.cue("loop", bars(5, 6), ask("a1").at(When::AtBar(1)));
    let theirs = theirs.unwrap().number;
    let person = Ask::person(By::new(&Who::new(Who::ANY_PERSON), 0, 1));
    open.cue("loop", bars(7, 8), person.at(When::Now)).unwrap();
    let mut told = |who: &str| open.told(&Who::new(who));
    let first = told("a1");
    assert!(
        matches!(&first[..], [(number, Told::OtherLoop { .. })] if *number == theirs),
        "{first:?}"
    );
    let second = told("a2");
    assert!(
        matches!(&second[..], [(number, Told::WentBy { bar: 1, .. })] if *number == waits),
        "{second:?}"
    );
    assert_eq!(
        (told("a1"), told("a2"), told(Who::ANY_PERSON)),
        (vec![], vec![], vec![])
    );
}

/// The line on a bar that went by says where it lands too, so there's no second one.
#[test]
fn a_move_after_its_bar_went_by_is_told_in_that_line() {
    let place = |bar: i64| stage::Place {
        running: Ticks(bar),
        song: Ticks(bar),
        sample: bar,
    };
    let to = |bar| Some(place(bar));
    let mut all = vec![(5, Told::WentBy { bar: 1, to: to(7) })];
    let moved = Told::Moved {
        from: to(7),
        to: to(20),
        was: Some(time::BarBeat { bar: 7, beat: 1.0 }),
        is: Some(time::BarBeat { bar: 20, beat: 1.0 }),
    };
    keep_the_move(&mut all, 5, moved);
    assert_eq!(all, [(5, Told::WentBy { bar: 1, to: to(20) })]);
}

/// No song that's valid is known to do this, so here it's only said that the player refused one.
#[test]
fn only_what_the_player_refused_waits_for_the_next_play() {
    let unheard = |open: &OpenSong| link::Dawai::playback(open).unheard;
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    open.play().unwrap();
    open.sounds_different(Ticks(0));
    assert!(open.is_unheard() && !unheard(&open));
    open.heard.as_mut().unwrap().refused = Some("too much".into());
    assert!(unheard(&open));
    assert_eq!(open.how_are_you().refused.as_deref(), Some("too much"));
    open.pause().unwrap();
    assert!(!unheard(&open));
    open.play().unwrap();
    assert!(!unheard(&open));
    assert_eq!(open.how_are_you().refused, None);
}

/// Its next `look` says which of its edits that is, until the song is played again. Nobody hears of another's.
#[test]
fn an_agent_is_told_what_the_player_refused() {
    let look = |open: &mut OpenSong, by: &str| {
        let who = Who::new(by);
        let fields = serde_json::Map::new();
        let mut call = tools::Call {
            by: &who,
            name: by,
            is_new: false,
            fields: &fields,
            here: &[],
            dawai: open,
        };
        tools::look(&mut call).unwrap()
    };
    let ask = |who: &str| Ask::agent(By::new(&Who::new(who), 0, 1));
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let level = open.stage.sound().own_node(Id::MAIN, song::Part::Level);
    let turns = |open: &mut OpenSong, by: &str, to: f64| {
        let louder = Step::set(level.unwrap(), "set.level", to);
        let asked = open.edit(vec![louder], ask(by).at(When::Now)).unwrap();
        // So that the player is ready for the next one.
        open.go_on(48_000, |_| {}).unwrap();
        asked.unwrap().number
    };
    open.play().unwrap();
    turns(&mut open, "a1", -4.0);
    assert!(!look(&mut open, "a1").contains("heard yet"));

    open.refuses = Some("too much");
    let first = turns(&mut open, "a1", -5.0);
    let line = format!(
        "#{first} isn't heard yet: dawai couldn't put it in while the song plays. It's in the song, and heard the next time Play is pressed. If the person is waiting to hear it, tell them so.\n\n"
    );
    let said = look(&mut open, "a1");
    assert!(said.starts_with(&line), "{said}");
    assert!(!look(&mut open, "a2").contains("heard yet"));
    // Not one that still waits for its bar, nor one that nobody could hear anyway.
    let sound = open.stage.sound();
    let mut tracks = sound.of(Kind::Track).map(|(id, _)| id);
    let track = tracks.find(|id| *id != Id::MAIN).unwrap();
    let other = sound.own_node(track, song::Part::Level);
    drop(tracks);
    let later = Step::set(other.unwrap(), "set.level", -9.0);
    let waits = open.edit(vec![later], ask("a1").at(When::AtBar(900)));
    let waits = waits.unwrap().unwrap().number;
    let name = Step::set(Id::SONG, "name", "Rain");
    open.edit(vec![name], ask("a1").at(When::Now)).unwrap();
    let second = turns(&mut open, "a1", -6.0);
    let said = look(&mut open, "a1");
    let both = format!("#{first} and #{second} aren't heard yet: dawai couldn't put them in");
    assert!(said.starts_with(&both), "{said}");
    open.cancel(waits, ask("a1").by).unwrap();

    // One that gets through brings along what was refused before it.
    open.refuses = None;
    turns(&mut open, "a2", -7.0);
    assert!(!look(&mut open, "a1").contains("heard yet"));
    // And so does another Play.
    open.refuses = Some("too much");
    turns(&mut open, "a1", -8.0);
    assert!(look(&mut open, "a1").contains("isn't heard yet"));
    open.pause().unwrap();
    open.refuses = None;
    assert!(!look(&mut open, "a1").contains("heard yet"));
    open.play().unwrap();
    assert!(!look(&mut open, "a1").contains("heard yet"));
}

/// An agent stops it, a person plays it again, and then dawai stops it because the player can't go on. That's nobody's stop.
#[test]
fn a_stop_by_itself_is_not_laid_on_who_stopped_it_before() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let person = || By::new(&Who::new("p1"), 0, 1);
    let agent = Who::new("a1");
    link::Dawai::play(&mut open, true, person()).unwrap();
    open.go_on(48_000, |_| {}).unwrap();
    let stop = Ask::agent(By::new(&agent, 0, 1)).at(When::Now);
    open.cue("stop", vec![Act::Stop], stop).unwrap();
    assert_eq!(link::Dawai::playback(&open).stopped_by, Some(agent));
    link::Dawai::play(&mut open, true, person()).unwrap();
    open.go_on(48_000, |_| {}).unwrap();
    open.refuses = Some("too much");
    assert!(open.jump(Ticks(960)).is_err());
    let now = link::Dawai::playback(&open);
    assert_eq!(
        (now.is_playing, now.by, now.stopped_by),
        (false, None, None)
    );
}

/// As when a knob is dragged: far more edits than the player can take.
#[test]
fn quick_edits_never_queue_up_and_the_last_one_is_heard() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let mut filters = open.stage.song().records().of(Kind::Node);
    let filter = filters.find(|(_, node)| node.get("is") == Some(&"filter".into()));
    let filter = filter.unwrap().0;
    drop(filters);
    open.play().unwrap();
    for i in 0..300 {
        let step = Step::set(filter, "set.cutoff", 300.0 + i as f64);
        open.edit(vec![step], Ask::person(by())).unwrap();
        everything_waits_its_turn(&open);
        // Some with nothing played in between, as when several come before the next wake-up.
        if i % 3 == 0 {
            open.go_on(100, |_| {}).unwrap();
        }
    }
    assert!(open.is_unheard());
    open.go_on(2_000, |_| {}).unwrap();
    assert!(!open.is_unheard());
    let mut heard = vec![];
    open.go_on(20_000, |piece| heard.extend_from_slice(piece))
        .unwrap();
    let mut whole = vec![];
    let render = open.to_render();
    render.run(|piece| whole.extend_from_slice(piece)).unwrap();
    // 100 pieces of 100 samples, and then 2,000.
    let pairs = heard.iter().zip(&whole[12_000..]).skip(10_000);
    let apart = pairs.fold(0.0, |most: f32, (a, b)| most.max((a[0] - b[0]).abs()));
    assert!(apart < 1e-3, "{apart} apart");
}

/// A song that plays, with a filter whose cutoff goes up and down all the time if it's `moved`.
fn with_a_filter(cutoff: f64, moved: bool) -> (OpenSong, Id) {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let mut filters = open.stage.song().records().of(Kind::Node);
    let filter = filters.find(|(_, node)| node.get("is") == Some(&"filter".into()));
    let filter = filter.unwrap().0;
    drop(filters);
    // Whatever moves it in this song goes.
    let curves = open.stage.song().records().naming_of(filter, Kind::Curve);
    let mut steps: Vec<Step> = curves.map(Step::Remove).collect();
    steps.push(Step::set(filter, "set.cutoff", cutoff));
    if moved {
        let curve = open.make_steps(|song| song.new_id(Kind::Curve));
        steps.push(Step::make(
            curve,
            [("node", filter.into()), ("setting", "cutoff".into())],
        ));
        for i in 0..64 {
            let point = open.make_steps(|song| song.new_id(Kind::Point));
            let fields = [
                ("in", curve.into()),
                ("at", Value::Time(Ticks(i * 240))),
                ("value", if i % 2 == 0 { 200.0 } else { 6_000.0 }.into()),
                ("then", "line".into()),
            ];
            steps.push(Step::make(point, fields));
        }
    }
    // By an agent, so that nobody's hand has the cutoff.
    open.edit(steps, Ask::agent(by()).at(When::Now)).unwrap();
    open.play().unwrap();
    (open, filter)
}

fn plays(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut heard = vec![];
    open.go_on(samples, |piece| heard.extend_from_slice(piece))
        .unwrap();
    heard
}

/// A hand begins from the one, and a ramp from the other. One is for this tick, and the other for the tick before.
#[test]
fn a_window_is_told_the_same_as_the_stage_says_also_after_the_curve_changed() {
    let (mut open, filter) = with_a_filter(1_000.0, true);
    let agrees = |open: &mut OpenSong| {
        let all = link::Dawai::moving(open);
        let is = all.iter().find(|one| one.node == filter).unwrap().is;
        let before = open.stage.is_at(filter, "cutoff").unwrap();
        assert!((is / before - 1.0).abs() < 0.03, "{is}, not {before}");
        is
    };
    for _ in 0..20 {
        plays(&mut open, 1_700);
        agrees(&mut open);
    }
    // Every point is at one value now, so nothing of the old ones is left.
    let sound = open.stage.sound();
    let curves = sound.naming_of(filter, Kind::Curve);
    let points = curves.flat_map(|curve| sound.naming_of(curve, Kind::Point));
    let set: Vec<Step> = points
        .map(|point| Step::set(point, "value", 3_000.0))
        .collect();
    let ask = Ask::agent(by()).at(When::Now);
    open.edit(set, ask).unwrap();
    let is = agrees(&mut open);
    assert!((is - 3_000.0).abs() < 0.01, "{is}");
}

/// Some bars of the song, on their own.
fn rendered(open: &OpenSong) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    let bars = What::Bars {
        from: Ticks(0),
        to: Ticks(4 * 3_840),
        tracks: vec![],
        only_these: false,
        launched: vec![],
        given: None,
    };
    let render = open.to_hear(bars);
    render
        .run(|piece| sound.extend_from_slice(piece))
        .expect("it's rendered");
    sound
}

/// The same song plays twice, and only in one of them everything on a track goes into a rack and out of it again.
#[test]
fn a_rack_is_never_heard_and_asks_for_no_new_plan() {
    let [(mut open, filter), (mut plain, _)] = [(); 2].map(|()| with_a_filter(1_000.0, true));
    let mut goes_on = |open: &mut OpenSong| {
        let heard = plays(open, 9_000);
        assert!(heard.iter().any(|both| both[0] != 0.0));
        assert!(heard == plays(&mut plain, 9_000), "it's heard");
    };
    goes_on(&mut open);
    let before = rendered(&open);
    let racks = |open: &OpenSong| open.stage.sound().of(Kind::Rack).count();
    let does = |open: &mut OpenSong, act: &dyn Fn(&mut song::SongDraft)| {
        // Every plan that's handed over moves on when there's room for another.
        let plans = |open: &OpenSong| {
            let heard = open.heard.as_ref().unwrap();
            (heard.missing, heard.free)
        };
        let before = plans(open);
        assert!(before.0.is_none());
        let steps = open.make_steps(|song| {
            let mut draft = song.draft();
            act(&mut draft);
            draft.done().0
        });
        // An agent's waits for the next bar, if any of it can be heard.
        open.edit(steps, Ask::agent(by())).unwrap();
        assert!(plans(open) == before, "it asks for a plan");
    };
    does(&mut open, &|draft| {
        let records = draft.records();
        let track = records.track_of(filter).unwrap();
        let on_it = records.naming_of(track, Kind::Node).filter(|id| {
            let node = records.get(*id).unwrap();
            let goes = node.get("own").is_none() && node.get("is") != Some(&"feed".into());
            goes && node.owner() == Some(track)
        });
        let on_it: Vec<Id> = on_it.collect();
        draft.group(&on_it, "Growl").unwrap();
    });
    assert_eq!(racks(&open), 1);
    goes_on(&mut open);
    assert!(rendered(&open) == before, "it's rendered another way");
    does(&mut open, &|draft| {
        let rack = draft.records().of(Kind::Rack).next().unwrap().0;
        draft.ungroup(rack).unwrap();
    });
    assert_eq!(racks(&open), 0);
    goes_on(&mut open);
    assert!(rendered(&open) == before, "it's rendered another way");
}

/// The same song plays twice, with a loud drive and a filter after its Notes box. In one of them the rack round both goes off and on again while it
/// plays, and in the other each of them does.
#[test]
fn a_whole_rack_goes_off_and_on_as_its_nodes_do() {
    let [(mut one, filter), (mut other, _)] = [(); 2].map(|()| with_a_filter(1_000.0, true));
    let does = |open: &mut OpenSong, act: &dyn Fn(&mut song::SongDraft)| {
        let steps = open.make_steps(|song| {
            let mut draft = song.draft();
            act(&mut draft);
            draft.done().0
        });
        open.edit(steps, Ask::agent(by()).at(When::Now)).unwrap();
    };
    let both = |records: &Records| {
        ["Loud", "Dark"].map(|name| {
            let mut nodes = records.of(Kind::Node).map(|(id, _)| id);
            nodes.find(|id| records.name(*id) == Some(name)).unwrap()
        })
    };
    let rack = |records: &Records| records.of(Kind::Rack).next().unwrap().0;
    for open in [&mut one, &mut other] {
        does(open, &|draft| {
            let around = draft.records().get(filter).unwrap().owner().unwrap();
            for (is, name, set, to) in [
                ("filter", "Dark", "cutoff", 500.0),
                ("drive", "Loud", "amount", 24.0),
            ] {
                let node = song::AddNode {
                    place: song::Place::After(around),
                    is: is.into(),
                    name: name.into(),
                    box_name: "Box".into(),
                    set: vec![(set.into(), to.into())],
                };
                draft.add_node(node).unwrap();
            }
            let both = both(draft.records());
            draft.group(&both, "Growl").unwrap();
        });
    }
    let plays_on = |one: &mut OpenSong, other: &mut OpenSong| {
        let heard = plays(one, 24_000);
        assert!(heard.iter().any(|both| both[0] != 0.0));
        assert!(heard == plays(other, 24_000), "it sounds different");
    };
    plays_on(&mut one, &mut other);
    let on = rendered(&one);
    does(&mut one, &|draft| {
        let rack = rack(draft.records());
        draft.switch_rack(rack, false).unwrap();
    });
    does(&mut other, &|draft| {
        for id in both(draft.records()) {
            draft.step(Step::set(id, "on", false)).unwrap();
        }
    });
    plays_on(&mut one, &mut other);
    let off = rendered(&one);
    assert!(off != on && off == rendered(&other));
    // Ungrouping it now changes nothing that's heard either, and that's undone here.
    let ungrouped = one.make_steps(|song| {
        let mut draft = song.draft();
        let rack = rack(draft.records());
        draft.ungroup(rack).unwrap();
        draft.done().0
    });
    let edit = one.edit(ungrouped, Ask::agent(by()).at(When::Now));
    let number = edit.unwrap().unwrap().number;
    plays_on(&mut one, &mut other);
    one.undo(number, Ask::agent(by()).at(When::Now)).unwrap();
    plays_on(&mut one, &mut other);
    does(&mut one, &|draft| {
        let rack = rack(draft.records());
        draft.switch_rack(rack, true).unwrap();
    });
    does(&mut other, &|draft| {
        for id in both(draft.records()) {
            draft.step(Step::set(id, "on", true)).unwrap();
        }
    });
    plays_on(&mut one, &mut other);
    assert!(rendered(&one) == on);
}

/// How far apart two sounds are at most.
fn apart(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    let pairs = a.iter().zip(b);
    pairs.fold(0.0, |most: f32, (a, b)| most.max((a[0] - b[0]).abs()))
}

#[test]
fn a_knob_that_a_curve_moves_is_heard_where_the_hand_has_it() {
    let (mut open, filter) = with_a_filter(1_000.0, true);
    let (mut still, _) = with_a_filter(700.0, false);
    let (mut curve, _) = with_a_filter(1_000.0, true);
    let drag = || Ask::person(by()).in_group("drag");
    let to = |x: f64| Step::set(filter, "set.cutoff", x);
    let all = |[a, b, c]: [&mut OpenSong; 3], samples| {
        [plays(a, samples), plays(b, samples), plays(c, samples)]
    };

    let [a, _, c] = all([&mut open, &mut still, &mut curve], 9_600);
    assert_eq!(apart(&a, &c), 0.0);
    open.hand_turns(vec![to(500.0)], drag()).unwrap();
    open.hand_turns(vec![to(700.0)], drag()).unwrap();
    assert!(!open.is_unheard(), "it needs no other plan");
    // It takes a moment until the filter has forgotten what it was at.
    all([&mut open, &mut still, &mut curve], 9_600);
    let [a, b, c] = all([&mut open, &mut still, &mut curve], 9_600);
    assert!(apart(&a, &b) < 1e-3 && apart(&a, &c) > 1e-2);

    // Let go, it stays, and not even a moment is different.
    let asked = open.hand_lets_go(vec![to(700.0)], drag()).unwrap().unwrap();
    let [a, b, _] = all([&mut open, &mut still, &mut curve], 24_000);
    assert!(apart(&a, &b) < 1e-3);
    open.undo(asked.number, Ask::person(by())).unwrap();
    all([&mut open, &mut still, &mut curve], 24_000);
    let [a, _, c] = all([&mut open, &mut still, &mut curve], 24_000);
    assert!(apart(&a, &c) < 1e-3);
}

#[test]
fn a_hand_whose_knob_someone_else_took_does_nothing_when_it_lets_go() {
    let (mut open, filter) = with_a_filter(1_000.0, false);
    let drag = |name| Ask::person(by()).in_group(name);
    let to = |x: f64| Step::set(filter, "set.cutoff", x);
    let stored = |open: &OpenSong| open.stage.song().records().value(filter, "set.cutoff");
    open.hand_turns(vec![to(500.0)], drag("one")).unwrap();
    open.hand_turns(vec![to(700.0)], drag("two")).unwrap();
    assert_eq!(
        open.hand_lets_go(vec![to(500.0)], drag("one")).unwrap(),
        None
    );
    open.hand_gives_up(&[(filter, "set.cutoff".into())], &drag("one"));
    assert_eq!(stored(&open), Some(1_000.0.into()));
    // Someone types a value while the other one holds still.
    let types = |open: &mut OpenSong, x| open.edit(vec![to(x)], Ask::person(by())).unwrap();
    let typed = types(&mut open, 300.0).unwrap();
    assert_eq!(
        open.hand_lets_go(vec![to(700.0)], drag("two")).unwrap(),
        None
    );
    assert_eq!(stored(&open), Some(300.0.into()));
    let newest = open.stage.song().since(typed.number).count();
    assert_eq!(newest, 0, "nothing was added");
    // One that moves again has it again. And the song is about to close with that hand still on the knob.
    open.hand_turns(vec![to(500.0)], drag("three")).unwrap();
    types(&mut open, 400.0).unwrap();
    open.hand_turns(vec![to(600.0)], drag("three")).unwrap();
    open.all_let_go();
    assert_eq!(stored(&open), Some(600.0.into()));
}

/// The song closes with a hand on two knobs.
#[test]
fn a_drag_of_several_that_dawai_ends_is_one_change() {
    let (mut open, filter) = with_a_filter(1_000.0, false);
    let all = [("set.cutoff", 500.0), ("set.resonance", 20.0)];
    let to = all.map(|(field, x)| Step::set(filter, field, x));
    let drag = Ask::person(by()).in_group("drag");
    open.hand_turns(to.to_vec(), drag).unwrap();
    let before = open.stage.song().since(0).count();
    open.all_let_go();
    let changes: Vec<_> = open.stage.song().since(0).skip(before).collect();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].facts.len(), 2);

    // The one it comes to first is a new track that nobody heard yet, and it's gone again. The other keeps what the hand did.
    // With something that's heard, or it wouldn't wait.
    let new = |open: &mut OpenSong, name: &str, field: &'static str, x: f64| {
        let (track, mut steps) = open.make_steps(|song| song.new_track(name, 1, 100.0));
        steps.push(Step::set(filter, field, x));
        let ask = Ask::agent(by()).at(When::AtBar(900));
        let made = open.edit(steps, ask).unwrap().unwrap().number;
        let records = open.stage.song().records();
        (made, records.own_node(track, song::Part::Level).unwrap())
    };
    let (made, first) = new(&mut open, "New", "set.cutoff", 400.0);
    let (_, second) = new(&mut open, "Newer", "set.resonance", 30.0);
    assert!(first < second && open.stage.sound().get(first).is_none());
    let to = [first, second].map(|id| Step::set(id, "set.level", -20.0));
    let drag = Ask::person(by()).in_group("another");
    open.hand_turns(to.to_vec(), drag).unwrap();
    open.undo(made, Ask::agent(by())).unwrap();
    assert!(open.stage.song().records().get(first).is_none());
    open.all_let_go();
    let is = open.stage.song().records().value(second, "set.level");
    assert_eq!(is, Some((-20.0).into()));
}

/// Nothing that a hand does is refused today, so the refusal is one of another edit.
#[test]
fn a_recorded_turn_that_is_refused_leaves_the_setting_and_says_why() {
    let (mut open, filter) = with_a_filter(1_000.0, false);
    let drag = || Ask::person(by()).in_group("drag");
    let to = |x: f64| Step::set(filter, "set.cutoff", x);
    open.records(true, by()).unwrap();
    open.hand_turns(vec![to(700.0)], drag()).unwrap();
    plays(&mut open, 4_000);
    let no_such = vec![Step::set(filter, "set.nothing", 1.0)];
    let refused = open.edit(no_such, drag()).unwrap_err();
    let why = refused.to_string();
    let who = by().who;
    let went = open.were_let_go(&[(filter, "cutoff".into())], &who, Err(refused));
    let says = went.unwrap_err().to_string();
    let begins = "what you just turned wasn't recorded, because ";
    let says = says.strip_prefix(begins).unwrap();
    assert!(why.ends_with(says), "{says}, and not {why}");
    assert_eq!(open.stage.hand_on(filter, "cutoff"), None);
    plays(&mut open, 4_000);
    let is = open.stage.is_at(filter, "cutoff").unwrap();
    assert!((is - 700.0).abs() < 0.1, "{is}");
    let stored = open.stage.song().records().value(filter, "set.cutoff");
    assert_eq!(stored, Some(1_000.0.into()));
    // And recording goes on.
    open.hand_turns(vec![to(500.0)], drag()).unwrap();
    plays(&mut open, 4_000);
    assert!(
        open.hand_lets_go(vec![to(500.0)], drag())
            .unwrap()
            .is_some()
    );
    assert_eq!(open.records(false, by()).unwrap().recorded.len(), 1);
}

/// The same with several in one drag: all stay where the hand left them.
#[test]
fn a_recorded_turn_of_several_that_is_refused_leaves_all_of_them_and_says_why() {
    let (mut open, filter) = with_a_filter(1_000.0, false);
    let drag = || Ask::person(by()).in_group("drag");
    let all = [
        ("cutoff", "set.cutoff", 700.0),
        ("resonance", "set.resonance", 30.0),
    ];
    let to = all.map(|(_, field, x)| Step::set(filter, field, x));
    let before = all.map(|(_, field, _)| open.stage.song().records().value(filter, field));
    open.records(true, by()).unwrap();
    open.hand_turns(to.to_vec(), drag()).unwrap();
    plays(&mut open, 4_000);
    let no_such = vec![Step::set(filter, "set.nothing", 1.0)];
    let refused = open.edit(no_such, drag()).unwrap_err();
    let held = all.map(|(name, _, _)| (filter, name.to_string()));
    let went = open.were_let_go(&held, &by().who, Err(refused));
    let says = went.unwrap_err().to_string();
    let begins = "what you just turned wasn't recorded, because ";
    assert!(says.starts_with(begins), "{says}");
    plays(&mut open, 4_000);
    for ((name, field, x), before) in all.into_iter().zip(before) {
        assert_eq!(open.stage.hand_on(filter, name), None);
        let is = open.stage.is_at(filter, name).unwrap();
        assert!((f64::from(is) - x).abs() < 0.1, "{name}: {is}");
        let stored = open.stage.song().records().value(filter, field);
        assert_eq!(stored, before, "{name}");
    }
}

/// A multiply's amount is in percent, and a drive's in decibels: far louder at the same number.
#[test]
fn a_hand_that_holds_still_while_its_node_is_swapped_leaves_the_new_one_alone() {
    let (mut open, node) = with_a_filter(1_000.0, false);
    let swap = |open: &mut OpenSong, is: &str| {
        let ask = Ask::agent(by()).at(When::Now);
        // What the one before had stays behind, as with an agent's swap.
        let was = open.stage.song().records().get(node).unwrap();
        let stored = was.fields().map(|(field, _)| field.to_string());
        let stored = stored.filter(|field| field.starts_with("set."));
        let mut steps: Vec<Step> = stored.map(|field| Step::clear(node, field)).collect();
        steps.push(Step::set(node, "is", is));
        open.edit(steps, ask).unwrap().unwrap().number
    };
    let amount = |open: &OpenSong| {
        let amount = open.stage.song().records().value(node, "set.amount");
        amount.unwrap().number().unwrap()
    };
    let to = |x: f64| Step::set(node, "set.amount", x);
    let drag = |name| Ask::person(by()).in_group(name);
    swap(&mut open, "drive");
    let own = amount(&open);
    swap(&mut open, "multiply");

    open.hand_turns(vec![to(30.0)], drag("one")).unwrap();
    let to_drive = swap(&mut open, "drive");
    assert_eq!(
        open.hand_lets_go(vec![to(30.0)], drag("one")).unwrap(),
        None
    );
    assert_eq!(amount(&open), own);
    assert_eq!(open.stage.settings(), []);
    // The same when the window goes away, and when the song closes.
    open.undo(to_drive, Ask::person(by())).unwrap();
    open.hand_turns(vec![to(30.0)], drag("two")).unwrap();
    let to_drive = swap(&mut open, "drive");
    open.all_let_go();
    assert_eq!(amount(&open), own);
    // Once the swap is undone the number fits again, and so does one from after it.
    open.undo(to_drive, Ask::person(by())).unwrap();
    open.hand_turns(vec![to(30.0)], drag("three")).unwrap();
    let to_drive = swap(&mut open, "drive");
    open.undo(to_drive, Ask::person(by())).unwrap();
    open.hand_lets_go(vec![to(30.0)], drag("three")).unwrap();
    assert_eq!(amount(&open), 30.0);
    open.hand_turns(vec![to(40.0)], drag("four")).unwrap();
    swap(&mut open, "drive");
    open.hand_turns(vec![to(6.0)], drag("four")).unwrap();
    open.hand_lets_go(vec![to(6.0)], drag("four")).unwrap();
    assert_eq!(amount(&open), 6.0);

    // In a drag of several it drops out, also if that goes on in the old numbers. The other one is the change.
    let level = open.stage.song().records();
    let level = level.own_node(Id::MAIN, song::Part::Level).unwrap();
    let both = |x: f64| vec![to(x), Step::set(level, "set.level", -x)];
    let is_level = |open: &OpenSong| open.stage.song().records().value(level, "set.level");
    swap(&mut open, "multiply");
    open.hand_turns(both(30.0), drag("five")).unwrap();
    let to_drive = swap(&mut open, "drive");
    let held = open.stage.is_at(node, "amount");
    open.hand_turns(both(20.0), drag("five")).unwrap();
    assert_eq!(open.stage.is_at(node, "amount"), held);
    // With nothing else to move it's done, and does nothing. Named twice, so that it's no drag of one.
    open.hand_turns(vec![to(10.0), to(10.0)], drag("five"))
        .unwrap();
    assert_eq!(open.stage.is_at(node, "amount"), held);
    let went = open.hand_lets_go(both(20.0), drag("five")).unwrap();
    let went = open.stage.song().change(went.unwrap().number).unwrap();
    assert_eq!(went.facts.len(), 1);
    assert_eq!(amount(&open), own);
    assert_eq!(is_level(&open), Some((-20.0).into()));
    assert_eq!(open.stage.settings(), []);
    // The swap is undone while the hand is down, and the number fits again.
    open.undo(to_drive, Ask::person(by())).unwrap();
    open.hand_turns(both(30.0), drag("six")).unwrap();
    let to_drive = swap(&mut open, "drive");
    open.hand_turns(both(25.0), drag("six")).unwrap();
    open.undo(to_drive, Ask::person(by())).unwrap();
    open.hand_turns(both(20.0), drag("six")).unwrap();
    open.hand_lets_go(both(20.0), drag("six")).unwrap();
    assert_eq!(amount(&open), 20.0);
}

/// A song that plays with its final mix's limiter off, so what its level does is all that's between two of these.
fn with_a_level(curve: bool, steps: impl FnOnce(&OpenSong) -> Vec<Step>) -> (OpenSong, Id) {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let level = open.stage.song().records();
    let level = level.own_node(Id::MAIN, song::Part::Level).unwrap();
    let (limiter, _) = open.stage.song().records().final_mix_louder().unwrap();
    let mut steps = steps(&open);
    steps.push(Step::set(limiter, "on", false));
    if curve {
        let id = open.make_steps(|song| song.new_id(Kind::Curve));
        let fields = [("node", level.into()), ("setting", "level".into())];
        steps.push(Step::make(id, fields));
        for i in 0..8 {
            let point = open.make_steps(|song| song.new_id(Kind::Point));
            let fields = [
                ("in", id.into()),
                ("at", Ticks::from_quarters(f64::from(i)).into()),
                ("value", if i % 2 == 0 { -30.0 } else { -2.0 }.into()),
                ("then", "line".into()),
            ];
            steps.push(Step::make(point, fields));
        }
    }
    open.edit(steps, Ask::agent(by()).at(When::Now)).unwrap();
    open.play().unwrap();
    (open, level)
}

/// Every way a level is taken and given back, right on Master, where a jump would be loudest.
#[test]
fn a_level_that_is_taken_or_given_back_never_jumps() {
    let (mut open, level) = with_a_level(true, |_| vec![]);
    let (mut still, _) = with_a_level(false, |_| vec![]);
    // By how much the level multiplies the sound, wherever there's enough of it to tell, and the most that goes on in one sample.
    let (mut last, mut steepest, mut told) = (None, 0f32, 0);
    let mut goes_on = |open: &mut OpenSong| {
        let (a, b) = (plays(open, 7_200), plays(&mut still, 7_200));
        for (a, b) in a.iter().zip(&b) {
            last = last.map(|(is, ago)| (is, ago + 1.0));
            if b[0].abs() > 0.02 {
                let now = a[0] / b[0];
                if let Some((is, ago)) = last {
                    steepest = steepest.max((now - is) / ago);
                    steepest = steepest.max((is - now) / ago);
                }
                last = Some((now, 0f32));
                told += 1;
            }
        }
        last.unwrap().0
    };
    let drag = |name| Ask::person(by()).in_group(name);
    let to = |x: f64| Step::set(level, "set.level", x);
    let is = |now: f32, db: f32| (now / 10f32.powf(db / 20.0) - 1.0).abs() < 0.01;
    let does = |open: &mut OpenSong, act| {
        open.cue("Try", vec![act], Ask::agent(by()).at(When::Now))
            .unwrap()
    };
    let back = || Act::GiveBack {
        node: level,
        setting: "level".into(),
    };
    let by_curve = |open: &OpenSong| open.stage.settings().is_empty();

    goes_on(&mut open);
    // A hand takes it from the curve, and lets go.
    open.hand_turns(vec![to(-40.0)], drag("one")).unwrap();
    assert!(is(goes_on(&mut open), -40.0));
    open.hand_turns(vec![to(0.0)], drag("one")).unwrap();
    assert!(is(goes_on(&mut open), 0.0));
    open.hand_lets_go(vec![to(0.0)], drag("one")).unwrap();
    assert!(is(goes_on(&mut open), 0.0));
    does(&mut open, back());
    goes_on(&mut open);
    assert!(by_curve(&open));
    // A ramp takes it from the curve, a hand from the ramp on its way, and undone it's where the ramp was.
    let over = stage::Long::Ticks(Ticks::from_quarters(1.0));
    let ramp = |to| Act::Ramp {
        node: level,
        setting: "level".into(),
        to,
        over,
    };
    does(&mut open, ramp(-50.0));
    goes_on(&mut open);
    let was = open.stage.is_at(level, "level").unwrap();
    open.hand_turns(vec![to(0.0)], drag("two")).unwrap();
    assert!(is(goes_on(&mut open), 0.0));
    let let_go = open
        .hand_lets_go(vec![to(-1.0)], drag("two"))
        .unwrap()
        .unwrap();
    assert!(is(goes_on(&mut open), -1.0));
    open.undo(let_go.number, Ask::person(by())).unwrap();
    let now = goes_on(&mut open);
    assert!(was < -10.0 && is(now, was), "{now}, not {was} dB");
    does(&mut open, back());
    goes_on(&mut open);
    assert!(by_curve(&open));
    // And one that has arrived is given back.
    does(&mut open, ramp(0.0));
    for _ in 0..5 {
        goes_on(&mut open);
    }
    does(&mut open, back());
    goes_on(&mut open);
    assert!(by_curve(&open));

    assert!(told > 50_000, "{told}");
    // All the way in 5 ms is 0.0042 a sample.
    assert!(steepest < 0.02, "{steepest} in one sample");
}

/// The song stands right on a bar line, and still nothing begins until it plays.
#[test]
fn a_persons_ramp_while_paused_waits_for_play_and_its_end_doesnt() {
    let mut open = OpenSong::new(crate::test_song(1).unwrap(), Moves::Steps);
    let level = open.stage.sound().own_node(Id::MAIN, song::Part::Level);
    let (node, setting) = (level.unwrap(), "level".to_string());
    let ramp = Act::Ramp {
        node,
        setting: setting.clone(),
        to: -20.0,
        over: stage::Long::Bars(4),
    };
    let asked = open.performs("Ramp", vec![ramp], None, by()).unwrap();
    assert_eq!(asked.landed, None);
    let waiting = open.stage.waiting();
    assert_eq!(waiting.len(), 1);
    assert!(waiting[0].number == asked.number && !waiting[0].held);
    assert_eq!(open.stage.settings(), []);

    open.play().unwrap();
    plays(&mut open, 9_600);
    assert_eq!(open.stage.waiting(), []);
    let taken = open.stage.settings();
    assert!(taken.len() == 1 && taken[0].node == node && taken[0].is_moving);

    open.pause().unwrap();
    let end = Act::EndRamp { node, setting };
    let asked = open.performs("Stop it", vec![end], None, by()).unwrap();
    assert!(asked.landed.is_some());
}

/// What the player had to say goes with it when another takes its place.
#[test]
fn a_clip_that_nobody_has_looked_at_yet_is_counted_when_the_player_goes() {
    use link::Dawai;
    let loud = |open: &OpenSong| {
        let nodes = open.stage.song().records().of(Kind::Node);
        let saws = nodes.filter(|(_, node)| node.get("is") == Some(&"saw".into()));
        saws.map(|(saw, _)| Step::set(saw, "set.level", 6.0))
            .collect()
    };
    for way in ["plays on", "is let go", "another"] {
        let (mut open, level) = with_a_level(false, loud);
        plays(&mut open, 9_600);
        let quiet = vec![Step::set(level, "set.level", -40.0)];
        open.edit(quiet, Ask::agent(by()).at(When::Now)).unwrap();
        plays(&mut open, 9_600);
        assert_eq!(open.clipped(), 0, "nobody has looked");
        open.pause().unwrap();
        if way == "is let go" {
            open.drops_its_player();
        }
        open.jump(Ticks(0)).unwrap();
        if way == "another" {
            open.start(Ticks(0), open.stage.now().running).unwrap();
        }
        open.play().unwrap();
        plays(&mut open, 9_600);
        open.levels();
        assert_eq!(open.clipped(), 1, "the player: {way}");
        // Heard at its own level again, each look that finds a clip counts.
        open.edit(
            vec![Step::set(level, "set.level", 0.0)],
            Ask::agent(by()).at(When::Now),
        )
        .unwrap();
        plays(&mut open, 9_600);
        open.levels();
        assert_eq!(open.clipped(), 2);
        open.levels();
        assert_eq!(open.clipped(), 2, "nothing was played since");
    }
}

/// An agent's saved rack has a line in History, which is no change: undo passes over it. It's there again with the song.
#[test]
fn a_saved_rack_has_a_line_that_undo_passes_over() {
    let folder = std::env::temp_dir().join(format!("dawai-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let song = folder.join("Song.dawai");
    let made = song::saving::make(&song, translator::nodes()).unwrap();
    let mut open = OpenSong::opened(made, Moves::Steps, You::nobody());
    let moss = Who::new("a7");
    open.joins(&moss, "Moss");
    let you = open.you.who.clone();
    let person = || Ask::person(By::new(&you, 0, 1));
    let named = vec![Step::set(Id::SONG, "name", "One")];
    let number = open.edit(named, person()).unwrap().unwrap().number;
    open.a_rack_was_saved(&moss, "Growl 2");
    let song_is = |open: &OpenSong| open.stage.song().since(0).count();
    assert_eq!((open.newest(), song_is(&open)), (number, 1));
    assert_eq!(open.stage.song().next_undo(&you).0, Some(number));
    open.undo(number, person()).unwrap();
    assert_eq!(song_is(&open), 2);

    let line = |open: &OpenSong| {
        let lines: Vec<_> = open.beside.lines().map(|(_, line)| line.clone()).collect();
        let [line] = &lines[..] else {
            panic!("it's one: {lines:?}");
        };
        line.clone()
    };
    let before = line(&open);
    assert_eq!(
        (before.after, before.name.as_deref()),
        (number, Some("Moss"))
    );
    assert_eq!(before.did, Did::SavedRack("Growl 2".into()));
    open.close().unwrap();
    let opened = song::saving::open(&song, translator::nodes()).unwrap();
    let mut open = OpenSong::opened(opened, Moves::Steps, You::nobody());
    assert_eq!(line(&open), before);
    open.close().unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
}

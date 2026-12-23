//! Whatever's done to an open song, what it plays is what landed. These look at the plan inside. What can be seen from
//! outside is in `tests/plays.rs`.
use super::*;
use common::{by, told};
use song::random::{Dice, allowed};
use song::{Fact, Who};
use stage::When;
use std::collections::BTreeMap;

#[path = "../../../translator/tests/common/mod.rs"]
mod common;

/// The plan is always the one a new translator makes, so nothing that landed was kept from it.
#[track_caller]
fn nothing_was_missed(open: &mut OpenSong, by: &str) {
    let kept = told(&open.plan().unwrap());
    let sound = open.stage.sound();
    let new = Translator::default().plan(sound, &Playing::new(), &open.recordings);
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

/// About a second's worth. `checks/deep/song-open-random-sessions` runs many more.
const USUAL: u64 = 6;

fn session(seed: u64, counts: &mut Counts) {
    let mut dice = Dice::new(seed.wrapping_mul(0xd1342543de82ef95));
    let song = crate::test_song(seed as u32).unwrap();
    let mut open = OpenSong::new(song, Moves::Steps);
    let ask = |dice: &mut Dice| {
        let who = dice.pick(["person", "agent 1", "agent 2"]).unwrap();
        let ask = Ask {
            by: By::new(&Who::new(who), 0, 1),
            person: who == "person",
            when: None,
            group: None,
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
                let steps = open.make_steps(|song| allowed(song, &mut dice));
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
                ("a recording that's loaded", open.loaded(&file, RATE, sound))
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
        if landed.is_some_and(|landed| matters(&landed)) {
            *counts.entry(way).or_default() += 1;
        }
    }
}

#[test]
fn whatever_makes_something_land_the_translator_is_told() {
    let from_outside = |name, usual| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse::<u64>().expect("a number"))
    };
    let first = from_outside("DAWAI_SEED", 1);
    let sessions = from_outside("DAWAI_SESSIONS", USUAL);
    let mut counts = Counts::new();
    for seed in first..first + sessions {
        println!("DAWAI_SEED={seed} DAWAI_SESSIONS=1");
        session(seed, &mut counts);
    }
    println!("{counts:?}");
    if first == 1 && sessions >= USUAL {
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

//! Opening a version: what agents have waiting goes, players go on, and only what has to begins afresh.
use crate::common::by;
use crate::common::movers::{BAR, SAMPLES, Tried, cutoff, time, tried};
use crate::{agent, edit, nothing, person, waits};
use song::{By, Id, Kind, Records, Step};
use stage::{Opening, Opens, Told, When};

fn opens(t: &mut Tried, song: &Records) -> Opening {
    let opens = Opens {
        song,
        title: "opened Version 1",
        kept_in: 2,
    };
    let dawais: By = by("d1");
    let went = t.stage.opens_version(opens, person(When::Now), dawais);
    went.unwrap().unwrap()
}

/// The tracks that began afresh as this was opened, or undone.
fn afresh<'a>(landed: impl IntoIterator<Item = &'a stage::Landed>) -> Vec<Id> {
    let all = landed.into_iter().flat_map(|one| one.afresh.clone());
    all.collect()
}

/// The only note on this track.
fn note(t: &Tried, which: usize) -> Id {
    let mut all = t.stage.sound().naming_of(t.clips[which], Kind::Note);
    all.next().unwrap()
}

#[test]
fn what_agents_have_waiting_is_taken_out_for_good() {
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    t.plays_on(1.5, |_, _| cutoff(500.0));
    let version = t.stage.song().records().clone();
    t.edits(Step::set(t.tracks[1], "name", "Kit"));
    let before = t.stage.song().records().clone();
    let theirs = Step::set(note(&t, 1), "pitch", 40i64);
    let waiting = edit(&mut t.stage, theirs, agent("a2", When::AtBar(5)));
    let start = t.starts(1);
    let cue = t.stage.cue("it", vec![start], agent("a2", When::AtBar(6)));
    let cue = cue.unwrap().number;
    t.stage.take_news();
    assert_eq!(waits(&t.stage), [waiting, cue].into());

    let opened = opens(&mut t, &version);
    assert_eq!(opened.waiting, None);
    assert!(*t.stage.song().records() == version);
    assert!(*t.stage.sound() == version);
    assert_eq!(waits(&t.stage), [cue].into());
    let news = t.stage.take_news();
    let told: Vec<_> = news.iter().map(|one| (one.number, &one.what)).collect();
    let by_them = by("p1").who;
    let what = Told::VersionOpened {
        by: by_them,
        kept_in: 2,
    };
    assert_eq!(told, [(waiting, &what)]);
    assert!(t.runs(0), "a player plays on");

    t.undoes(opened.number);
    assert!(*t.stage.song().records() == before);
    t.plays_on(5.5, nothing);
    assert!(*t.stage.sound() == before);
}

#[test]
fn only_a_track_with_another_held_note_begins_afresh() {
    let mut t = tried(false);
    t.plays_on(0.25, nothing);
    let version = t.stage.song().records().clone();
    // One track gets another note, and the other only another setting.
    let other = note(&t, 1);
    t.edits(Step::set(t.filter, "set.cutoff", 3_000.0));
    t.edits(Step::Remove(other));
    assert!(t.stage.played() < SAMPLES);

    let opened = opens(&mut t, &version);
    assert_eq!(afresh(&opened.landed), [t.tracks[1]]);
    let undone = t.stage.undo(opened.number, person(When::Now)).unwrap();
    assert_eq!(afresh(&undone.landed), [t.tracks[1]]);
    let again = t.stage.undo(undone.number, person(When::Now)).unwrap();
    assert_eq!(afresh(&again.landed), [t.tracks[1]]);

    // An edit that does the same never begins one.
    let other = t.stage.edit(vec![Step::Remove(other)], person(When::Now));
    assert_eq!(afresh(&other.unwrap().unwrap().landed), []);
}

/// An agent's opening: it's heard at bar 5, and the music goes on as it was until then.
fn opens_at_5(t: &mut Tried, song: &Records, who: &str, kept_in: u64) -> Opening {
    let opens = Opens {
        song,
        title: "opened Version 1",
        kept_in,
    };
    let ask = agent(who, When::AtBar(5));
    let went = t.stage.opens_version(opens, ask, by("d1"));
    went.unwrap().unwrap()
}

/// Two versions: one as it is at first, and one without the second track's note and with another cutoff on the first. That note is
/// held across bar 5.
fn two(t: &mut Tried) -> [Records; 2] {
    t.edits(Step::set(t.clips[1], "loop", time(8 * BAR)));
    t.edits(Step::set(note(t, 1), "len", time(6 * BAR)));
    let first = t.stage.song().records().clone();
    t.edits(Step::set(t.filter, "set.cutoff", 3_000.0));
    t.edits(Step::Remove(note(t, 1)));
    [first, t.stage.song().records().clone()]
}

#[test]
fn an_agents_opening_waits_for_its_bar() {
    let mut t = tried(false);
    t.cue(vec![t.starts(0)]);
    t.plays_on(0.25, |_, _| cutoff(500.0));
    let [first, second] = two(&mut t);
    let opened = opens_at_5(&mut t, &first, "a1", 2);
    assert_eq!(
        (opened.waiting.is_some(), &opened.landed[..]),
        (true, &[][..])
    );
    assert_eq!(waits(&t.stage), [opened.number].into());
    assert!(*t.stage.song().records() == first);
    assert!(*t.stage.sound() == second);
    t.plays_on(3.9, |_, _| cutoff(500.0));
    assert!(*t.stage.sound() == second);
    let landed = t.plays_on(4.1, |_, _| cutoff(500.0));
    assert!(*t.stage.sound() == first);
    assert_eq!(afresh(&landed), [t.tracks[1]]);
    assert!(t.runs(0), "a player plays on");
    t.undoes(opened.number);
    assert!(*t.stage.sound() == second);
}

#[test]
fn undone_before_its_bar_nothing_is_heard() {
    let mut t = tried(false);
    t.plays_on(0.25, nothing);
    let [first, second] = two(&mut t);
    let opened = opens_at_5(&mut t, &first, "a1", 2);
    let undone = t.stage.undo(opened.number, agent("a1", When::Now));
    undone.unwrap();
    assert!(*t.stage.song().records() == second);
    let landed = t.plays_on(4.5, nothing);
    assert!(*t.stage.sound() == second);
    assert_eq!(afresh(&landed), []);
}

#[test]
fn a_persons_change_to_what_it_changes_brings_all_of_it() {
    let mut t = tried(false);
    t.plays_on(0.25, nothing);
    let [first, _] = two(&mut t);
    opens_at_5(&mut t, &first, "a1", 2);
    // Something else first: that leaves it waiting.
    let opening = waits(&t.stage);
    t.edits(Step::set(t.tracks[0], "name", "Low"));
    assert_eq!(waits(&t.stage), opening);
    // Nor does any track begin afresh, not even the one whose held note it changes.
    let other = vec![Step::set(note(&t, 0), "pitch", 41i64)];
    let asked = t.stage.edit(other, person(When::Now)).unwrap().unwrap();
    assert!(asked.landed.is_some());
    assert_eq!(afresh(&asked.landed), []);
    assert_eq!(waits(&t.stage), opening);
    let back = t.stage.song().records();
    let back = back.naming_of(t.clips[1], Kind::Note).next().unwrap();
    let ask = person(When::Now);
    let asked = t.stage.edit(vec![Step::set(back, "pitch", 40i64)], ask);
    assert_eq!(waits(&t.stage), [].into());
    let landed = asked.unwrap().unwrap().landed;
    assert_eq!(afresh(&landed), [t.tracks[1]]);
    assert!(t.stage.sound() == t.stage.song().records());
}

#[test]
fn a_second_opening_takes_the_first_one_out() {
    let mut t = tried(false);
    t.plays_on(0.25, nothing);
    let [first, second] = two(&mut t);
    t.edits(Step::set(t.filter, "set.resonance", 30.0));
    let third = t.stage.song().records().clone();
    let one = opens_at_5(&mut t, &first, "a1", 3);
    t.stage.take_news();
    let two = opens_at_5(&mut t, &second, "a2", 3);
    assert_eq!(waits(&t.stage), [two.number].into());
    let news: Vec<u64> = t.stage.take_news().iter().map(|one| one.number).collect();
    assert_eq!((news, two.own), (vec![one.number], vec![]));
    // Of its own it's told at once, and not in the news.
    let two_again = opens_at_5(&mut t, &first, "a2", 3);
    assert_eq!(two_again.own, [two.number]);
    assert!(t.stage.take_news().is_empty());
    let two = opens_at_5(&mut t, &second, "a2", 3);
    assert!(*t.stage.sound() == third);
    // Once more the same does nothing, and it still lands then.
    let again = Opens {
        song: &second,
        title: "opened Version 2",
        kept_in: 2,
    };
    let again = { &mut t.stage }.opens_version(again, agent("a1", When::Now), by("d1"));
    assert_eq!(again, Ok(None));
    assert_eq!(waits(&t.stage), [two.number].into());
    t.plays_on(4.5, nothing);
    assert!(*t.stage.sound() == second);
    t.undoes(two.number);
    assert!(t.stage.sound() == t.stage.song().records());
}

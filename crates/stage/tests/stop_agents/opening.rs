//! Opening a version: what agents have waiting goes, players go on, and only what has to begins afresh.
use crate::common::by;
use crate::common::movers::{SAMPLES, Tried, cutoff, tried};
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

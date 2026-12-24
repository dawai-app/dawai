use super::*;
use crate::test_song::{Small, by, small, who};
use song::Step;

const CUTOFF: &str = "set.cutoff";

struct Told {
    song: Small,
    seen: Seen,
}

fn told() -> Told {
    let song = small();
    let seen = Seen::from_now(song.made.song());
    Told { song, seen }
}

impl Told {
    fn news(&self) -> Vec<u64> {
        let news = self.seen.news(self.song.made.song(), &who("me"));
        news.iter().map(|change| change.number).collect()
    }

    fn unseen(&self, id: Id, field: &str) -> Option<u64> {
        let change = self
            .seen
            .unseen(self.song.made.song(), &who("me"), id, field);
        change.map(|change| change.number)
    }

    fn unseen_in(&self, id: Id) -> Option<u64> {
        let change = self.seen.unseen_in(self.song.made.song(), &who("me"), id);
        change.map(|change| change.number)
    }
}

#[test]
fn a_new_agent_has_seen_everything_so_far() {
    let mut told = told();
    assert!(told.news().is_empty());
    let filter = told.song.filter;
    assert_eq!(told.unseen(filter, CUTOFF), None);
    assert_eq!(told.unseen_in(told.song.bass), None);
    let one = told.song.made.set(filter, CUTOFF, 400.0, "Robin");
    assert_eq!(told.news(), [one]);
    assert_eq!(told.unseen(filter, CUTOFF), Some(one));
    // Another setting of the same node, and another track, are as they were.
    assert_eq!(told.unseen(filter, "set.kind"), None);
    assert_eq!(told.unseen_in(told.song.bass), Some(one));
    assert_eq!(told.unseen_in(told.song.energy), None);
}

#[test]
fn its_own_changes_are_never_news() {
    let mut told = told();
    let filter = told.song.filter;
    let robin = told.song.made.set(filter, CUTOFF, 400.0, "Robin");
    told.song.made.set(filter, CUTOFF, 500.0, "me");
    assert_eq!(told.news(), [robin]);
    assert_eq!(told.unseen(filter, CUTOFF), None);
}

#[test]
fn listing_counts_up_to_the_last_one_listed() {
    let mut told = told();
    let (filter, answer) = (told.song.filter, told.song.answer);
    let first = told.song.made.set(filter, CUTOFF, 400.0, "Robin");
    let second = told.song.made.set(answer, "name", "Hook", "Robin");
    told.seen.has_listed(first);
    assert_eq!(told.news(), [second]);
    assert_eq!(told.unseen(filter, CUTOFF), None);
    assert_eq!(told.unseen(answer, "name"), Some(second));
    told.seen.has_listed_all(told.song.made.song());
    assert!(told.news().is_empty());
    assert_eq!(told.unseen(answer, "name"), None);
}

#[test]
fn showing_one_thing_never_hides_another() {
    let mut told = told();
    let (filter, answer) = (told.song.filter, told.song.answer);
    let first = told.song.made.set(filter, CUTOFF, 400.0, "Robin");
    let second = told.song.made.set(answer, "name", "Hook", "Robin");
    let shown = Shown {
        records: vec![answer],
        fields: vec![(filter, "set.kind".into())],
    };
    told.seen.has_shown(told.song.made.song(), shown);
    assert_eq!(told.unseen(answer, "name"), None);
    assert_eq!(told.unseen(filter, CUTOFF), Some(first));
    // It's still told of both.
    assert_eq!(told.news(), [first, second]);
    let shown = Shown {
        records: vec![],
        fields: vec![(filter, CUTOFF.into())],
    };
    told.seen.has_shown(told.song.made.song(), shown);
    assert_eq!(told.unseen(filter, CUTOFF), None);
    // And if it changes again after that, it isn't seen.
    let third = told.song.made.set(filter, CUTOFF, 600.0, "Robin");
    assert_eq!(told.unseen(filter, CUTOFF), Some(third));
}

#[test]
fn taking_something_away_counts_what_others_put_in_it() {
    let mut told = told();
    let answer = told.song.answer;
    let note = told.song.made.note(answer, 6.0, 48); // by Robin
    let made = told.song.made.song().made_by(note).unwrap().number;
    assert_eq!(told.unseen(answer, "name"), None);
    assert_eq!(told.unseen_in(answer), Some(made));
    // Seeing the clip's own line isn't enough. The note has to have been shown.
    let show = |told: &mut Told, id| {
        let records = vec![id];
        let shown = Shown {
            records,
            ..Shown::default()
        };
        told.seen.has_shown(told.song.made.song(), shown);
    };
    show(&mut told, answer);
    assert_eq!(told.unseen_in(answer), Some(made));
    show(&mut told, note);
    assert_eq!(told.unseen_in(answer), None);
}

#[test]
fn two_agents_each_see_what_the_other_did() {
    let mut told = told();
    let other = Seen::from_now(told.song.made.song());
    let filter = told.song.filter;
    let mine = told.song.made.set(filter, CUTOFF, 400.0, "me");
    let theirs = told.song.made.set(filter, "set.kind", "High", "other");
    let song = told.song.made.song();
    let numbers = |changes: Vec<&Change>| changes.iter().map(|c| c.number).collect::<Vec<_>>();
    assert_eq!(told.news(), [theirs]);
    assert_eq!(numbers(other.news(song, &who("other"))), [mine]);
}

#[test]
fn an_agent_that_comes_back_after_a_restart_misses_nothing() {
    let mut told = told();
    let (kept, forgotten) = told.seen.to_keep().unwrap();
    let filter = told.song.filter;
    // The thing was shown before the restart, but only the number is kept.
    let shown = Shown {
        records: vec![filter],
        ..Shown::default()
    };
    let before = told.song.made.set(filter, CUTOFF, 400.0, "Robin");
    told.seen.has_shown(told.song.made.song(), shown);
    assert_eq!(told.unseen(filter, CUTOFF), None);
    told.seen = Seen::kept(kept, forgotten);
    let after = told
        .song
        .made
        .set(told.song.answer, "name", "Hook", "Robin");
    assert_eq!(told.news(), [before, after]);
    assert_eq!(told.unseen(filter, CUTOFF), Some(before));
}

#[test]
fn an_undo_by_someone_else_is_news_too() {
    let mut told = told();
    let filter = told.song.filter;
    let mine = told.song.made.set(filter, CUTOFF, 400.0, "me");
    let ask = stage::Ask::person(by("Robin"));
    let undo = told.song.made.stage.undo(mine, ask).unwrap().number;
    assert_eq!(told.news(), [undo]);
    assert_eq!(told.unseen(filter, CUTOFF), Some(undo));
    told.song
        .made
        .edit(vec![Step::set(filter, CUTOFF, 90.0)], "me");
    assert_eq!(told.unseen(filter, CUTOFF), None);
}

/// A node stays when the slice it plays goes, but its setting is emptied.
#[test]
fn whoever_removes_a_slice_is_told_what_plays_it() {
    let mut told = told();
    let made = &mut told.song.made;
    let sample = [
        ("name", "break".into()),
        ("file", "a.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 1_000i64.into()),
        ("channels", 2i64.into()),
    ];
    let sample = made.make(Kind::Sample, sample);
    let slice = [
        ("in", sample.into()),
        ("list", "slices".into()),
        ("set.at", 500i64.into()),
    ];
    let slice = made.make(Kind::Entry, slice);
    let sampler = made.node(told.song.bass, "sampler", "Hit");
    told.seen.has_listed_all(told.song.made.song());
    let plays = told.song.made.set(sampler, "set.recording", slice, "Robin");
    let song = told.song.made.song();
    let unseen = told.seen.unseen_in(song, &who("me"), slice);
    assert_eq!(unseen.map(|change| change.number), Some(plays));
}

#[test]
fn what_was_forgotten_counts_as_seen_only_once_its_shown() {
    let mut told = told();
    let (filter, answer) = (told.song.filter, told.song.answer);
    told.song.made.set(filter, "set.kind", "High", "me");
    let old = told.song.made.set(filter, CUTOFF, 400.0, "Robin");
    let name = told.song.made.set(answer, "name", "Hook", "Robin");
    told.seen = Seen::forgotten(told.song.made.song());
    // Nobody knows what of it would be news, and its own is its own.
    assert!(told.news().is_empty());
    assert_eq!(told.unseen(filter, "set.kind"), None);
    let both = |told: &Told| (told.unseen(filter, CUTOFF), told.unseen(answer, "name"));
    assert_eq!(both(&told), (Some(old), Some(name)));

    // What's listed from now on says nothing about what was before.
    let new = told.song.made.set(told.song.bass, "name", "Low", "Robin");
    assert_eq!(told.news(), [new]);
    told.seen.has_listed_all(told.song.made.song());
    assert_eq!(told.unseen(told.song.bass, "name"), None);
    assert_eq!(both(&told), (Some(old), Some(name)));

    // Nor does it after another restart. It's kept once the agent was told that dawai doesn't know.
    assert_eq!(told.seen.to_keep(), None);
    told.seen.has_said_forgotten();
    let (listed, forgotten) = told.seen.to_keep().unwrap();
    told.seen = Seen::kept(listed, forgotten);
    assert!(!told.seen.has_to_say_forgotten() && told.news().is_empty());
    assert_eq!(told.unseen(told.song.bass, "name"), None);
    assert_eq!(both(&told), (Some(old), Some(name)));

    // One is shown whole, and the other only named. Neither says anything about the other one.
    let shown = Shown {
        records: vec![filter],
        ..Shown::default()
    };
    told.seen.has_shown(told.song.made.song(), shown);
    assert_eq!(both(&told), (None, Some(name)));
    let song = told.song.made.song();
    told.seen.has_named(song, answer, Some("name"), name);
    assert_eq!(both(&told), (None, None));

    // That stays so when more is listed, and a newer change is still a change.
    let newer = told.song.made.set(answer, "name", "Riff", "Robin");
    assert_eq!(both(&told), (None, Some(newer)));
    told.seen.has_listed_all(told.song.made.song());
    assert_eq!(both(&told), (None, None));
}

/// Someone cuts, moves, removes and undoes, and the agent looks now and then. A number is only fine if it means the slice
/// that it meant at that look.
#[test]
fn a_number_is_fine_for_as_long_as_it_means_the_same_slice() {
    let mut told = told();
    let sample = [
        ("name", "break".into()),
        ("file", "a.wav".into()),
        ("rate", 48_000i64.into()),
        ("frames", 1_000i64.into()),
        ("channels", 2i64.into()),
    ];
    let sample = told.song.made.make(Kind::Sample, sample);
    // One to begin with, so that no undo takes the sample itself away.
    let slice = [
        ("in", sample.into()),
        ("list", "slices".into()),
        ("set.at", 5i64.into()),
    ];
    told.song.made.make(Kind::Entry, slice);
    let mut dice = song::random::Dice::new(7);
    let (mut saw, mut fine, mut moved) = (vec![], 0, 0);
    for _ in 0..400 {
        let now = crate::about::slices(told.song.made.song().records(), sample);
        // Never two in one place.
        let records = told.song.made.song().records();
        let taken: Vec<_> = now.iter().map(|id| records.value(*id, "set.at")).collect();
        let place: i64 = dice.whole(0, 40) * 10;
        let is_free = !taken.contains(&Some(place.into()));
        let one = dice.pick(now.iter().copied());
        let made = &mut told.song.made;
        match (dice.whole(1, 6), one) {
            (1, Some(one)) => {
                made.edit(vec![Step::Remove(one)], "Robin");
            }
            (2, Some(one)) if is_free => {
                made.set(one, "set.at", place, "Robin");
            }
            (3, _) => {
                let newest = newest(made.song());
                let _ = made.stage.undo(newest, stage::Ask::person(by("Robin")));
            }
            (4, _) => {
                told.seen.has_listed_all(made.song());
                saw = now;
            }
            _ if is_free && now.len() < 12 => {
                let slice = [
                    ("in", sample.into()),
                    ("list", "slices".into()),
                    ("set.at", place.into()),
                ];
                made.make(Kind::Entry, slice);
            }
            _ => {}
        }
        let song = told.song.made.song();
        if saw.is_empty() {
            continue;
        }
        let now = crate::about::slices(song.records(), sample);
        for (n, slice) in now.into_iter().enumerate() {
            let one = Numbered {
                sample,
                number: n + 1,
                slice,
            };
            let is_fine = told.seen.renumbered(song, &who("me"), one).is_empty();
            assert_eq!(
                is_fine,
                saw.get(n) == Some(&slice),
                "{one:?}, and it saw {saw:?}"
            );
            *if is_fine { &mut fine } else { &mut moved } += 1;
        }
    }
    assert!(
        fine > 50 && moved > 50,
        "{fine} were fine, and {moved} weren't"
    );
}

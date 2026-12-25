//! Several edits on top of a song that others go on changing: an agent's private try.
use song::random::{Dice, allowed};
use song::*;
use std::collections::BTreeSet;

mod common;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

fn slices(edits: &[Vec<Step>]) -> Vec<&[Step]> {
    edits.iter().map(|steps| &steps[..]).collect()
}

fn row(song: &mut Song, name: &str) -> (Id, Step) {
    let id = song.new_id(Kind::Row);
    let fields = [
        ("name", name.into()),
        ("order", (id.number() as f64).into()),
    ];
    (id, Step::make(id, fields))
}

/// What came up in the sessions, so that a test can ask for it.
#[derive(Debug, Default)]
struct Counts {
    applied: usize,
    left_out: usize,
    already_gone: usize,
    not_as_one: usize,
}

/// An agent puts edits in a try while others work on the song. Nothing of the try is in the song until all of it is made, and
/// then it's what one edit of the same steps gives.
fn session(seed: u64, counts: &mut Counts) {
    let mut dice = Dice::new(seed.wrapping_mul(0xd134_2543_de82_ef95));
    let mut song = Song::new(common::all_nodes());
    for _ in 0..25 {
        let steps = allowed(&mut song, &mut dice);
        song.edit(steps, by("person")).unwrap();
    }
    let mut edits: Vec<Vec<Step>> = vec![];
    let mut gone: BTreeSet<Id> = BTreeSet::new();
    for turn in 0..12 {
        let said = format!("seed {seed}, turn {turn}");
        if dice.one_in(3) {
            let steps = allowed(&mut song, &mut dice);
            let before: Vec<Id> = song.records().iter().map(|(id, _)| id).collect();
            song.edit(steps, by("person")).unwrap();
            let lost = before.into_iter();
            gone.extend(lost.filter(|id| song.records().get(*id).is_none()));
        }
        let was = song.records().clone();
        let newest = song.next_number();
        let (fit, new) = song.on_top(&slices(&edits), |song| allowed(song, &mut dice));
        assert!(was == *song.records(), "{said}");
        if let Some(new) = new {
            let all = [fit.steps, new.clone()].concat();
            let (together, _) = song.on_top(&[&all], |_| ());
            match together.left_out.is_empty() {
                true => edits.push(new),
                false => counts.not_as_one += 1,
            }
        }
        let (fit, then) = song.on_top(&slices(&edits), |song| song.records().clone());
        assert!(was == *song.records(), "{said}");
        assert!(song.records().lookups_are_right(), "{said}");
        assert_eq!(song.next_number(), newest, "{said}: a try takes no number");
        let Some(then) = then else {
            assert!(fit.not_together.is_some(), "{said}");
            continue;
        };
        then.check().unwrap_or_else(|no| panic!("{said}: {no}"));
        let back = gone.iter().find(|id| then.get(**id).is_some());
        assert_eq!(back, None, "{said}: it came back");
        counts.left_out += fit.left_out.len();
        let given: usize = edits.iter().map(Vec::len).sum();
        if fit.left_out.is_empty() {
            counts.already_gone += given - fit.steps.len();
            // The same as making the steps, by hand and with the song's own edit.
            let steps = edits.concat().into_iter();
            let made: BTreeSet<Id> = { edits.iter().flatten() }
                .filter_map(|step| match step {
                    Step::Make { id, .. } => Some(*id),
                    _ => None,
                })
                .collect();
            let steps = steps.filter(|step| {
                !matches!(step, Step::Remove(id) if was.get(*id).is_none() && !made.contains(id))
            });
            let mut copy = song.clone();
            copy.edit(steps.collect(), by("agent")).unwrap();
            assert!(then == *copy.records(), "{said}");
        }
    }
    let (fit, _) = song.on_top(&slices(&edits), |_| ());
    if fit.left_out.is_empty() && fit.not_together.is_none() && !fit.is_nothing {
        let before = song.records().clone();
        let number = song.edit(fit.steps, by("agent")).unwrap().unwrap();
        song.undo(number, by("agent")).unwrap();
        assert!(before == *song.records(), "seed {seed}: one undo");
        counts.applied += 1;
    }
}

fn sessions(count: u64) {
    let mut counts = Counts::default();
    for seed in 1..=count {
        session(seed, &mut counts);
    }
    println!("{counts:?}");
    let Counts {
        applied,
        left_out,
        already_gone,
        ..
    } = counts;
    assert!(applied > 0 && left_out > 0, "{counts:?}");
    assert!(count < 500 || already_gone > 0, "{counts:?}");
}

#[test]
fn a_try_is_never_in_the_song_and_goes_in_as_one_edit() {
    sessions(30);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_try_is_never_in_the_song_and_goes_in_as_one_edit_in_full() {
    sessions(500);
}

#[test]
fn an_edit_that_no_longer_fits_is_left_out_whole_with_what_hangs_on_it() {
    let mut song = Song::new(common::nodes());
    let [(one, make_one), (_, make_two), (_, make_three)] =
        ["One", "Two", "Three"].map(|name| row(&mut song, name));
    song.edit(vec![make_one], by("person")).unwrap();
    let new = song.new_id(Kind::Track);
    let track = |name: &str| {
        let fields = [
            ("name", name.into()),
            ("colour", 1i64.into()),
            ("order", 1.0.into()),
        ];
        Step::make(new, fields)
    };
    let edits = vec![
        // Its first step would still fit.
        vec![track("New"), Step::set(one, "name", "Uno")],
        vec![make_two],
        vec![Step::set(new, "name", "Newer")],
        vec![make_three],
    ];
    assert!(song.on_top(&slices(&edits), |_| ()).0.left_out.is_empty());

    song.edit(vec![Step::Remove(one)], by("person")).unwrap();
    let names = |song: &mut Song| -> Vec<String> {
        let rows = song.records().of(Kind::Row).map(|(id, _)| id);
        let all = rows.chain(song.records().of(Kind::Track).map(|(id, _)| id));
        all.filter_map(|id| song.records().name(id).map(String::from))
            .collect()
    };
    let without = names(&mut song);
    let (fit, there) = song.on_top(&slices(&edits), names);
    let left: Vec<_> = { fit.left_out.iter() }
        .map(|out| (out.edit, out.hangs_on))
        .collect();
    assert_eq!(left, [(0, None), (2, Some(0))]);
    let there = there.unwrap();
    assert_eq!(there.len(), without.len() + 2, "{there:?}");
    assert!(!there.contains(&"New".to_string()), "{there:?}");
}

#[test]
fn taking_away_what_is_gone_already_is_done() {
    let mut song = Song::new(common::nodes());
    let (one, make_one) = row(&mut song, "One");
    let (two, make_two) = row(&mut song, "Two");
    song.edit(vec![make_one], by("person")).unwrap();
    let edits = vec![vec![Step::Remove(one), make_two]];
    song.edit(vec![Step::Remove(one)], by("person")).unwrap();
    let (fit, there) = song.on_top(&slices(&edits), |song| song.records().get(two).is_some());
    assert!(fit.left_out.is_empty() && there == Some(true));
    assert_eq!(fit.steps.len(), 1);
}

#[test]
fn the_song_is_put_back_even_if_the_work_on_top_goes_wrong() {
    let mut song = Song::new(common::nodes());
    let (_, make) = row(&mut song, "One");
    let before = song.records().clone();
    let work = std::panic::AssertUnwindSafe(|| song.on_top(&[&[make]], |_| panic!("on purpose")));
    assert!(std::panic::catch_unwind(work).is_err());
    assert!(before == *song.records());
}

/// An edit takes a send away once it goes nowhere. In one change with the next edit, it never does.
#[test]
fn edits_are_worked_out_as_one_change() {
    let mut song = Song::new(common::nodes_with_a_final_mix());
    let (from, make_from) = song.new_track("From", 1, 1.0);
    let (to, make_to) = song.new_track("To", 1, 2.0);
    let send = song.new_id(Kind::Node);
    let fields = [
        ("in", from.into()),
        ("is", "sender".into()),
        ("name", "Send".into()),
        ("on", true.into()),
    ];
    let make_send = Step::make(send, fields);
    let mut cable = |from: Id, to: Id, into: Option<&'static str>| {
        let id = song.new_id(Kind::Cable);
        let into = into.map(|into| ("into", into.into()));
        let ends = [("from", from.into()), ("to", to.into())];
        (id, Step::make(id, ends.into_iter().chain(into)))
    };
    let (first, goes) = cable(send, to, None);
    let (_, again) = cable(send, to, None);
    let all = [make_from, make_to, vec![make_send, goes]].concat();
    song.edit(all, by("person")).unwrap();
    let there = |song: &mut Song| song.records().get(send).is_some();
    let edits = [vec![Step::Remove(first)], vec![again]];
    assert_eq!(song.on_top(&slices(&edits[..1]), there).1, Some(false));
    let (fit, there) = song.on_top(&slices(&edits), there);
    assert!(fit.left_out.is_empty(), "{:?}", fit.left_out);
    assert_eq!(there, Some(true));
}

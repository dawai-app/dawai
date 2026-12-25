//! The words for drags by two people, with steps cancelled, undone and brought back at random. They're worked out a second
//! way here: from what the setting really was before and after each change, and never from what `song` says about a group.
//!
//! `DRAGS_SEED=1000 DRAGS_SONGS=3000` for others.
use song::random::Dice;
use song::*;
use std::collections::HashMap;

mod common;
use common::{by, make};

const FIELD: &str = "set.speed";

/// The first changes behind an undo, oldest first, and whether they're back.
fn behind(song: &Song, number: u64) -> (bool, Vec<u64>) {
    let undoes = &song.change(number).unwrap().undoes;
    if let [one] = undoes[..]
        && !song.change(one).unwrap().undoes.is_empty()
    {
        let (is_back, all) = behind(song, one);
        return (!is_back, all);
    }
    let mut all = undoes.clone();
    all.sort();
    (false, all)
}

#[test]
fn drags_are_told_from_where_to_where() {
    let (mut joined, mut back, mut there_and_back, mut told, mut later) = (0, 0, 0, 0, 0);
    let asked = |name: &str, usual: u64| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse().expect("a number"))
    };
    let first = asked("DRAGS_SEED", 0);
    for seed in first..first + asked("DRAGS_SONGS", 300) {
        let mut dice = Dice::new(seed.wrapping_mul(0xd1342543de82ef95));
        let mut song = Song::new(common::nodes());
        let [bass, wob] = [Kind::Track, Kind::Node].map(|kind| song.new_id(kind));
        let steps = vec![
            make(bass, "name=Bass colour=1 order=1.0"),
            make(wob, &format!("in={bass} is=wobbler name=Filter on=yes")),
        ];
        song.edit(steps, by("anna")).unwrap();
        let speed = |song: &Song| match song.records().value(wob, FIELD) {
            Some(Value::Number(x)) => x,
            other => panic!("{other:?}"),
        };
        let mut was_is: HashMap<u64, (f64, f64)> = HashMap::new();
        let mut done: Vec<u64> = vec![];
        let mut said: Vec<(u64, Option<String>)> = vec![];
        for turn in 0..30 {
            let who = if dice.one_in(6) { "bob" } else { "anna" };
            let was = speed(&song);
            let some = dice.pick(done.iter().copied().rev().take(6));
            let went = match (dice.whole(1, 10), some) {
                (1..=2, Some(some)) => song.undo(some, by(who)).ok(),
                (3, Some(some)) => song.cancel(some, by(who)).ok(),
                _ => {
                    let to = dice.pick([700.0, 800.0, 900.0, 1000.0]).unwrap();
                    let steps = vec![Step::set(wob, FIELD, to)];
                    song.edit_group("drag", steps, by(who)).unwrap()
                }
            };
            let Some(number) = went else { continue };
            let is = speed(&song);
            was_is.insert(number, (was, is));
            done.push(number);
            let case = format!("seed {seed}, turn {turn}, change {number}");
            let plain = |text: &str| text.replace('\u{a0}', " ");
            let from_to =
                |from: f64, to: f64| format!("changed Bass Speed from {from} Hz to {to} Hz");
            let change = song.change(number).unwrap();
            if change.undoes.is_empty() {
                let first = change.group.as_ref().unwrap().first;
                let mine = |n: &u64| {
                    let group = song.change(*n).unwrap().group.as_ref();
                    group.is_some_and(|g| g.first == first) && song.undone_by(*n).is_none()
                };
                let live: Vec<u64> = done.iter().copied().filter(mine).collect();
                let from = was_is[&live[0]].0;
                let expected = (live.len() > 1 && from != is).then(|| from_to(from, is));
                told += usize::from(expected.is_some());
                let together = song.group_in_words(change).map(|text| plain(&text));
                assert_eq!(together, expected, "{case}");
                said.push((number, together));
                continue;
            }
            let (is_back, all) = behind(&song, number);
            let (from, to) = (was_is[&all[0]].0, was_is[all.last().unwrap()].1);
            // Where it is now is the one end or the other, whatever the words say.
            assert_eq!(is, if is_back { to } else { from }, "{case}");
            let last = plain(&song.change(*all.last().unwrap()).unwrap().title);
            let words = match all.len() {
                1 => last,
                _ if from != to => from_to(from, to),
                n => format!("{n} changes, the last: {last}"),
            };
            joined += usize::from(all.len() > 1 && from != to);
            there_and_back += usize::from(all.len() > 1 && from == to);
            back += usize::from(is_back);
            let did = if is_back { "brought back" } else { "undid" };
            // "undid 2 changes, the last: ..." has its colon later.
            let title = match all.len() > 1 && from == to {
                true => format!("{did} {words}"),
                false => format!("{did}: {words}"),
            };
            assert_eq!(plain(&change.title), title, "{case}");
            let undid = song.undid(change).unwrap();
            assert_eq!((undid.is_back, undid.changes), (is_back, all), "{case}");
        }
        // Later they can still be told as they were then, whoever has set it since. Not once a step was brought back, which
        // counts again as if it had never been undone.
        let undoes = |n: &u64| song.change(*n).unwrap().undoes.clone();
        let brought_back = done
            .iter()
            .any(|n| undoes(n).iter().any(|n| !undoes(n).is_empty()));
        for (number, words) in said.iter().filter(|_| !brought_back) {
            let change = song.change(*number).unwrap();
            let then = song.group_in_words_then(change);
            let then = then.map(|text| text.replace('\u{a0}', " "));
            assert_eq!(&then, words, "seed {seed}, change {number}, at the end");
            later += usize::from(then.is_some() && song.group_in_words(change).is_none());
        }
    }
    // Or it could pass without having tried them.
    let all = [joined, back, there_and_back, told, later];
    assert!(all.iter().all(|n| *n > 5), "{all:?}");
}

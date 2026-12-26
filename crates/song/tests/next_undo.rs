//! What Undo and Redo do for one person while others work too, against the plainest way to say it: a list of what they
//! did, with a marker in it. Undo steps back over the last thing before the marker, and Redo over the first one after it.
use song::random::Dice;
use song::*;
use std::collections::BTreeSet;

mod common;

fn by(who: &str) -> By {
    By::new(&Who::new(who), 0, 1)
}

/// Each edit adds a row of its own, so nothing anyone does is ever in the way of an undo.
fn add(song: &mut Song, who: &str, group: Option<&str>) -> (u64, Id) {
    let row = song.new_id(Kind::Row);
    let fields = [
        ("name", "Row".into()),
        ("order", (row.number() as f64).into()),
    ];
    let steps = vec![Step::make(row, fields)];
    let made = match group {
        Some(group) => song.edit_group(group, steps, by(who)),
        None => song.edit(steps, by(who)),
    };
    (made.unwrap().unwrap(), row)
}

/// One thing that was done.
#[derive(Clone, Debug, Default)]
struct Did {
    adds: Vec<Id>,
    /// From taking back what someone else did.
    removes: Vec<Id>,
    group: Option<&'static str>,
}

#[derive(Default)]
struct List {
    all: Vec<Did>,
    marker: usize,
}

impl List {
    fn new(&mut self, did: Did) {
        self.all.truncate(self.marker);
        self.all.push(did);
        self.marker += 1;
    }
}

fn session(seed: u64, seen: &mut BTreeSet<&'static str>) {
    let mut dice = Dice::new(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut song = Song::new(common::nodes());
    let start: BTreeSet<Id> = song.records().of(Kind::Row).map(|(id, _)| id).collect();
    let mut there = start;
    let mut list = List::default();
    let mut theirs: Vec<(u64, Id)> = vec![];
    for step in 0..60 {
        let said = format!("seed {seed}, step {step}");
        let (undo, redo) = song.next_undo(&Who::new("p1"));
        assert_eq!(undo.is_some(), list.marker > 0, "undo, {said}");
        assert_eq!(redo.is_some(), list.marker < list.all.len(), "redo, {said}");
        if step % 20 == 19 {
            // One after the other they're all that's before the marker, and none comes twice.
            let p1 = Who::new("p1");
            let steps = std::iter::successors(undo, |number| song.undo_before(&p1, *number));
            assert_eq!(steps.count(), list.marker, "before, {said}");
        }
        match dice.whole(1, 12) {
            1..=3 => {
                let (_, row) = add(&mut song, "p1", None);
                there.insert(row);
                list.new(Did {
                    adds: vec![row],
                    ..Did::default()
                });
            }
            4 | 5 => {
                let group = dice.pick(["one", "two"]).unwrap();
                // Undoing a group ends it. Until then a later edit goes in with the rest, and is the newest of it.
                let open = list.all[..list.marker]
                    .iter()
                    .rposition(|d| d.group == Some(group));
                let goes_on = song.group(&Who::new("p1"), group).is_some();
                let (_, row) = add(&mut song, "p1", Some(group));
                there.insert(row);
                let mut did = match open.filter(|_| goes_on) {
                    Some(at) => {
                        seen.insert("a group that goes on");
                        list.marker -= 1;
                        list.all.remove(at)
                    }
                    None => Did {
                        group: Some(group),
                        ..Did::default()
                    },
                };
                did.adds.push(row);
                list.new(did);
            }
            6 | 7 => {
                let Some(number) = undo else { continue };
                song.undo(number, by("p1")).unwrap();
                list.marker -= 1;
                let did = &list.all[list.marker];
                there.retain(|row| !did.adds.contains(row));
                there.extend(&did.removes);
                seen.insert("an undo");
            }
            8 | 9 => {
                let Some(number) = redo else { continue };
                song.undo(number, by("p1")).unwrap();
                let did = &list.all[list.marker];
                there.extend(&did.adds);
                there.retain(|row| !did.removes.contains(row));
                list.marker += 1;
                seen.insert("a redo");
            }
            10 | 11 => {
                let (number, row) = add(&mut song, "a1", None);
                there.insert(row);
                theirs.push((number, row));
            }
            _ => {
                let Some((number, row)) = theirs.pop() else {
                    continue;
                };
                match dice.one_in(2) {
                    true => song.undo(number, by("p1")).unwrap(),
                    false => song.cancel(number, by("p1")).unwrap(),
                };
                there.remove(&row);
                list.new(Did {
                    removes: vec![row],
                    ..Did::default()
                });
                seen.insert("taking back someone else's");
            }
        }
        let now: BTreeSet<Id> = song.records().of(Kind::Row).map(|(id, _)| id).collect();
        assert!(now == there, "what's there, {said}");
    }
}

#[test]
fn undo_and_redo_follow_what_this_person_did() {
    let mut seen = BTreeSet::new();
    for seed in 1..=300 {
        session(seed, &mut seen);
    }
    assert_eq!(seen.len(), 4, "{seen:?}");
}

#[test]
fn what_someone_else_took_back_is_passed_over() {
    let mut song = Song::new(common::nodes());
    let p1 = Who::new("p1");
    let (first, _) = add(&mut song, "p1", None);
    let (second, _) = add(&mut song, "p1", None);
    let undone = song.undo(second, by("a1")).unwrap();
    assert_eq!(song.next_undo(&p1), (Some(first), None));
    // It's theirs to redo, not this person's.
    assert_eq!(song.next_undo(&Who::new("a1")), (Some(undone), None));
    song.undo(undone, by("a1")).unwrap();
    assert_eq!(song.next_undo(&p1), (Some(second), None));
    assert_eq!(song.next_undo(&Who::new("nobody")), (None, None));

    // Something new was done after an undo, so there's nothing to redo, even once someone has taken the new thing back.
    let mut song = Song::new(common::nodes());
    let (first, _) = add(&mut song, "p1", None);
    song.undo(first, by("p1")).unwrap();
    let (new, _) = add(&mut song, "p1", None);
    song.undo(new, by("a1")).unwrap();
    assert_eq!(song.next_undo(&p1), (None, None));
}

/// `p1` is what every person was called once. So whoever has the song open goes on where that one was, and nobody else does.
#[test]
fn what_any_person_did_is_yours() {
    let mut song = Song::new(common::nodes());
    let (you, anna) = (Who::new("p5e"), Who::new("p7a"));
    let (first, _) = add(&mut song, "p1", None);
    let (second, _) = add(&mut song, "p1", None);
    let undone = song.undo(second, by("p1")).unwrap();
    let (hers, _) = add(&mut song, "p7a", None);
    assert_eq!(song.next_undo(&you), (Some(first), Some(undone)));
    assert_eq!(song.next_undo(&anna), (Some(hers), None));
    assert_eq!(song.next_undo(&Who::new("a1")), (None, None));

    let back = song.undo(first, by("p5e")).unwrap();
    assert_eq!(song.next_undo(&you), (None, Some(back)));
    let again = song.undo(back, by("p5e")).unwrap();
    assert_eq!(song.next_undo(&you), (Some(again), Some(undone)));
}

/// For after a refusal: the next undo is the one before, whatever is in between.
#[test]
fn before_a_change_is_the_persons_own_one_before_it() {
    let mut song = Song::new(common::nodes());
    let p1 = Who::new("p1");
    let (first, _) = add(&mut song, "p1", None);
    let (agents, _) = add(&mut song, "a1", None);
    let (undone, _) = add(&mut song, "p1", None);
    let back = song.undo(undone, by("p1")).unwrap();
    let (drag, _) = add(&mut song, "p1", Some("drag"));
    let (between, _) = add(&mut song, "p1", None);
    let (dragged, _) = add(&mut song, "p1", Some("drag"));
    add(&mut song, "a1", None);
    let (last, _) = add(&mut song, "p1", None);

    assert_eq!(song.next_undo(&p1).0, Some(last));
    assert_eq!(song.undo_before(&p1, last), Some(dragged));
    // The rest of that group goes with it, so it isn't tried again.
    assert_eq!(song.undo_before(&p1, dragged), Some(between));
    assert_eq!(song.undo_before(&p1, between), Some(first));
    assert_eq!(song.undo_before(&p1, drag), Some(first));
    assert_eq!(song.undo_before(&p1, first), None);

    // An agent's change, what a redo takes back, and one that isn't there.
    assert_eq!(song.undo_before(&p1, agents), None);
    assert_eq!(song.undo_before(&p1, back), None);
    assert_eq!(song.undo_before(&p1, 99), None);
    // Undone and done again, it's one step: its redo.
    let undone = song.undo(last, by("p1")).unwrap();
    let last = song.undo(undone, by("p1")).unwrap();
    assert_eq!(song.next_undo(&p1).0, Some(last));
    assert_eq!(song.undo_before(&p1, last), Some(dragged));
    // Somebody took it back meanwhile: still the one before it.
    song.undo(last, by("a1")).unwrap();
    assert_eq!(song.undo_before(&p1, last), Some(dragged));
}

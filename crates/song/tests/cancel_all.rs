//! Many changes cancelled in one, as "Stop agents" does, against the plain way: one after the other, the newest first.
use common::{all_nodes, by};
use song::random::{Dice, allowed};
use song::*;

mod common;

fn row(song: &mut Song, who: &str) -> (Id, u64) {
    let row = song.new_id(Kind::Row);
    let fields = [("name", "Row".into()), ("order", 1.0.into())];
    let made = song.edit(vec![Step::make(row, fields)], by(who));
    (row, made.unwrap().unwrap())
}

fn named(song: &mut Song, row: Id, name: &str, who: &str) -> u64 {
    let step = Step::set(row, "name", name);
    song.edit(vec![step], by(who)).unwrap().unwrap()
}

fn name(song: &Song, row: Id) -> Option<&str> {
    song.records().name(row)
}

#[test]
fn what_a_persons_edit_needs_stays_and_so_does_what_that_needs() {
    let mut song = Song::new(all_nodes());
    let (track, steps) = song.new_track("Bass", 1, 1.0);
    let made = song.edit(steps, by("agent")).unwrap().unwrap();
    let clip = song.new_id(Kind::Clip);
    let time = |ticks| Value::Time(time::Ticks(ticks));
    let fields = [
        ("in", track.into()),
        ("name", "Beat".into()),
        ("loop", time(3_840)),
        ("from", time(0)),
        ("at", time(0)),
        ("for", time(3_840)),
    ];
    let clips = song.edit(vec![Step::make(clip, fields)], by("agent"));
    let clips = clips.unwrap().unwrap();
    let (free, frees) = row(&mut song, "agent");
    let note = song.new_id(Kind::Note);
    let fields = [
        ("in", clip.into()),
        ("at", time(0)),
        ("pitch", 36i64.into()),
        ("len", time(240)),
        ("vel", 100i64.into()),
    ];
    let mine = song.edit(vec![Step::make(note, fields)], by("person"));
    mine.unwrap();
    let before = song.records().clone();

    let all = song
        .cancel_all(&[made, clips, frees], by("person"))
        .unwrap();
    assert_eq!((all.cancelled, all.stay), (vec![frees], vec![made, clips]));
    assert!(song.records().get(note).is_some() && song.records().get(free).is_none());
    song.undo(all.undo.unwrap(), by("person")).unwrap();
    assert!(before == *song.records(), "one undo brings it all back");

    // With nothing to cancel, there's no change.
    let last = song.since(0).next_back().unwrap().number;
    let none = song.cancel_all(&[made, clips], by("person")).unwrap();
    assert_eq!((none.undo, none.stay), (None, vec![made, clips]));
    assert_eq!(song.since(0).next_back().unwrap().number, last);
}

#[test]
fn an_undo_among_them_is_cancelled_too() {
    let mut song = Song::new(all_nodes());
    let (it, _) = row(&mut song, "person");
    let mine = named(&mut song, it, "Mine", "person");
    // An agent took the person's back, named it itself, took that back, and did it again.
    let back = song.undo(mine, by("agent")).unwrap();
    let theirs = named(&mut song, it, "Theirs", "agent");
    let undo = song.undo(theirs, by("agent")).unwrap();
    let redo = song.undo(undo, by("agent")).unwrap();
    assert_eq!(name(&song, it), Some("Theirs"));
    let four = [back, theirs, undo, redo];
    let all = song.cancel_all(&four, by("person")).unwrap();
    assert_eq!(name(&song, it), Some("Mine"));
    assert!(all.stay.is_empty());
    song.undo(all.undo.unwrap(), by("person")).unwrap();
    assert_eq!(name(&song, it), Some("Theirs"));
}

#[test]
fn together_is_the_same_as_one_after_the_other() {
    let (mut whole, mut some_stay, mut undos) = (0, 0, 0);
    for seed in 0..300 {
        let mut dice = Dice::new(seed);
        let mut song = Song::new(all_nodes());
        let mut theirs = vec![];
        for _ in 0..dice.whole(3, 25) {
            let who = dice.pick(["person", "agent", "agent"]).unwrap();
            let made = match (theirs.clone(), dice.one_in(5)) {
                (all, true) if !all.is_empty() => {
                    let number = dice.pick(all).unwrap();
                    let made = song.undo(number, by(who)).ok();
                    undos += usize::from(made.is_some() && who == "agent");
                    made
                }
                _ => {
                    let steps = allowed(&mut song, &mut dice);
                    song.edit(steps, by(who)).unwrap()
                }
            };
            theirs.extend(made.filter(|_| who == "agent"));
        }
        let before = song.clone();
        let stood: Vec<u64> = { theirs.iter().copied() }
            .filter(|number| before.undone_by(*number).is_none())
            .collect();

        let mut one_by_one = song.clone();
        for number in stood.iter().rev() {
            // One that an earlier step of this has brought to an end is done.
            if one_by_one.undone_by(*number).is_none() {
                let _ = one_by_one.cancel(*number, by("person"));
            }
        }
        let all = song.cancel_all(&theirs, by("person")).unwrap();
        assert!(
            *one_by_one.records() == *song.records(),
            "seed {seed}: {all:?}"
        );
        assert!(song.records().lookups_are_right(), "seed {seed}");
        for number in &all.stay {
            assert!(song.undone_by(*number).is_none(), "seed {seed}");
            let alone = song.clone().cancel(*number, by("person"));
            assert!(alone.is_err(), "seed {seed}: #{number} needn't have stayed");
        }
        whole += usize::from(all.stay.is_empty() && all.cancelled.len() > 2);
        some_stay += usize::from(!all.stay.is_empty() && all.undo.is_some());
        let Some(undo) = all.undo else {
            assert!(*before.records() == *song.records());
            continue;
        };
        assert_eq!(song.change(undo).unwrap().undoes.len(), all.cancelled.len());
        song.undo(undo, by("person")).unwrap();
        assert!(*before.records() == *song.records(), "seed {seed}");
    }
    println!("{whole} whole, {some_stay} in part, {undos} undos");
    assert!(whole > 20 && some_stay > 20 && undos > 20);
}

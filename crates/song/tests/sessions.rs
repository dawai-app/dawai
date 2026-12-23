//! Random sessions by a person and two agents, checked against a slower, simpler way to work out
//! what undo should do.
//!
//! `SONG_SESSIONS=100000` for more of them, `SONG_SEED=123` to start from one that failed.
use song::random::{Dice, allowed, refused};
use song::*;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

mod common;

/// What happened, to be sure the sessions really did everything.
type Counts = BTreeMap<String, u64>;

#[test]
fn undo_returns_exactly_what_was_there() {
    let from_outside = |name, usual| {
        let given = std::env::var(name).ok();
        given.map_or(usual, |n| n.parse::<u64>().expect("a number"))
    };
    let first = from_outside("SONG_SEED", 1);
    let end = first + from_outside("SONG_SESSIONS", 400);
    let (next, total) = (AtomicU64::new(first), Mutex::new(Counts::new()));
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut counts = Counts::new();
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= end {
                        break;
                    }
                    let run = AssertUnwindSafe(|| Session::new(seed).run(&mut counts));
                    if catch_unwind(run).is_err() {
                        panic!("run it again with: SONG_SEED={seed} SONG_SESSIONS=1 cargo test -p song --test sessions");
                    }
                }
                let mut total = total.lock().unwrap();
                for (what, n) in counts {
                    *total.entry(what).or_default() += n;
                }
            });
        }
    });
    let total = total.into_inner().unwrap();
    for (what, n) in &total {
        println!("{n:10}  {what}");
    }
    if end - first >= 100 {
        let seen = |what: &str| total.keys().any(|k| k.starts_with(what));
        for kind in KINDS {
            assert!(seen(&format!("made a {}", kind.name)) || kind.kind == Kind::Song);
        }
        let ways = total.keys().filter(|k| k.starts_with("refused: ")).count();
        assert_eq!(ways, 18, "every way to be wrong was tried");
        for what in [
            "undone",
            "undone a group",
            "undo refused: changed",
            "undo refused: done",
        ] {
            assert!(total.contains_key(what), "no session had: {what}");
        }
    }
}

/// A field, or without one, whether a record is there.
type Spot = (Id, Option<String>);

struct Session {
    dice: Dice,
    song: Song,
    /// The song after each change. The first is before any.
    states: Vec<Records>,
    people: Vec<(Who, Option<Group>)>,
}

impl Session {
    fn new(seed: u64) -> Session {
        let song = Song::new(common::nodes());
        Session {
            // Seeds one apart would otherwise share most of their numbers.
            dice: Dice::new(seed.wrapping_mul(0xd1342543de82ef95)),
            states: vec![song.records().clone()],
            song,
            people: ["person", "agent 1", "agent 2"]
                .map(|id| (Who::new(id), None))
                .to_vec(),
        }
    }

    fn run(mut self, counts: &mut Counts) {
        let mut count = |what: String| *counts.entry(what).or_default() += 1;
        for turn in 0..120 {
            let by = self.somebody(turn);
            let done = self.states.len() as i64 - 1;
            match self.dice.whole(1, 20) {
                1..=5 if done > 0 => {
                    // Mostly something recent.
                    let oldest = if self.dice.one_in(3) {
                        1
                    } else {
                        (done - 8).max(1)
                    };
                    let number = self.dice.whole(oldest, done) as u64;
                    count(self.undo(number, by));
                }
                6 | 7 if done > 0 => self.back_and_forth(done as u64),
                8..=11 => {
                    let wrong = refused(&mut self.song, &mut self.dice);
                    let refusal = self.song.edit(wrong.steps.clone(), by).unwrap_err();
                    assert_eq!(refusal.id, Some(wrong.id), "{refusal}\n{wrong:?}");
                    if wrong.field.is_some() {
                        assert_eq!(refusal.field, wrong.field, "{refusal}\n{wrong:?}");
                    }
                    self.nothing_changed();
                    count(format!("refused: {}", wrong.how));
                }
                _ => {
                    let steps = allowed(&mut self.song, &mut self.dice);
                    let result = self.song.edit(steps.clone(), by);
                    let number = result.unwrap_or_else(|refusal| panic!("{refusal}\n{steps:?}"));
                    if number.is_none() {
                        self.nothing_changed();
                        continue;
                    }
                    self.note_state();
                    for fact in &self.song.change(self.newest()).unwrap().facts {
                        match fact {
                            Fact::Made(id, _) => count(format!("made a {}", id.kind())),
                            Fact::Gone(id, _) => count(format!("removed a {}", id.kind())),
                            Fact::Set { id, .. } => count(format!("changed a {}", id.kind())),
                        }
                    }
                }
            }
            if turn % 10 == 0 {
                self.check_everything();
            }
        }
        self.check_everything();
        // Doing what each change did, one after the other, gives the same song.
        let mut copy = Records::new(common::nodes());
        for change in self.song.since(0) {
            copy.apply(change.facts.clone()).unwrap();
        }
        assert!(copy == *self.song.records());
    }

    fn somebody(&mut self, turn: i64) -> By {
        let n = self.dice.whole(0, 2) as usize;
        match self.dice.whole(1, 10) {
            1 => self.people[n].1 = Some(self.song.new_group()),
            2 | 3 => self.people[n].1 = None,
            _ => {}
        }
        let (who, group) = &self.people[n];
        By {
            group: *group,
            ..By::new(who, turn, turn)
        }
    }

    fn newest(&self) -> u64 {
        self.states.len() as u64 - 1
    }

    fn note_state(&mut self) {
        self.states.push(self.song.records().clone());
        let newest = self.song.since(0).next_back().unwrap().number;
        assert_eq!(newest, self.newest(), "numbers go up by one");
    }

    fn nothing_changed(&self) {
        assert!(self.song.records() == self.states.last().unwrap());
        assert_eq!(self.song.since(self.newest()).count(), 0);
    }

    /// Undoing what was just done gives exactly what was there. Undoing that brings it back.
    fn back_and_forth(&mut self, number: u64) {
        let by = By::new(&self.people[0].0, 0, 0);
        if self.group(number).len() > 1 {
            return;
        }
        let undo = self.song.undo(number, by.clone()).unwrap();
        self.note_state();
        assert!(self.states[undo as usize] == self.states[number as usize - 1]);
        let redo = self.song.undo(undo, by).unwrap();
        self.note_state();
        assert!(self.states[redo as usize] == self.states[number as usize]);
        assert_eq!(self.song.undone_by(number), None);
    }

    fn undo(&mut self, number: u64, by: By) -> String {
        let undone = self.to_undo(number);
        let in_the_way = self.in_the_way(&undone);
        match self.song.undo(number, by) {
            Ok(_) => {
                assert!(!undone.is_empty(), "{number} was undone already");
                let must: Vec<_> = in_the_way.iter().filter(|(_, must)| **must).collect();
                assert!(must.is_empty(), "undoing {undone:?} lost {must:?}");
                let expected = self.without(&undone);
                self.note_state();
                self.is_exactly(&expected);
                let group = if undone.len() > 1 { " a group" } else { "" };
                format!("undone{group}")
            }
            Err(refusal) => {
                self.nothing_changed();
                let why = match refusal.in_the_way {
                    _ if undone.is_empty() => {
                        assert!(refusal.wrong.contains("already undone"), "{refusal}");
                        "done"
                    }
                    Some(change) => {
                        assert!(in_the_way.contains_key(&change), "{refusal}\n{undone:?}");
                        "changed"
                    }
                    None => {
                        let must: Vec<_> = in_the_way.iter().filter(|(_, m)| **m).collect();
                        assert!(must.is_empty(), "{refusal}, but really {must:?}");
                        "it wouldn't be valid"
                    }
                };
                format!("undo refused: {why}")
            }
        }
    }

    /// Whether a change counts: nothing that counts has undone it. Worked out from nothing.
    fn counts(&self) -> Vec<bool> {
        let mut counts = vec![true; self.states.len()];
        for n in (1..self.states.len()).rev() {
            // Everything newer is settled by now.
            if counts[n] {
                for undone in &self.song.change(n as u64).unwrap().undoes {
                    counts[*undone as usize] = false;
                }
            }
        }
        counts
    }

    fn group(&self, number: u64) -> Vec<u64> {
        let group = self.song.change(number).unwrap().by.group;
        let same = self.song.since(0).filter(|c| c.by.group == group);
        match group {
            Some(_) => same.map(|c| c.number).collect(),
            None => vec![number],
        }
    }

    /// What undoing this one has to undo. An undo in the group brings back what it undid, so if
    /// that's in the group too, it goes as well.
    fn to_undo(&self, number: u64) -> BTreeSet<u64> {
        let (counts, group) = (self.counts(), self.group(number));
        let mut all = BTreeSet::new();
        for n in group.iter().rev() {
            let brought_back = all
                .iter()
                .any(|u| self.song.change(*u).unwrap().undoes.contains(n));
            if counts[*n as usize] || brought_back {
                all.insert(*n);
            }
        }
        all
    }

    fn spots(&self, number: u64) -> BTreeSet<Spot> {
        let facts = self.song.change(number).unwrap().facts.iter();
        let spots = facts.map(|fact| match fact {
            Fact::Set { id, field, .. } => (*id, Some(field.to_string())),
            Fact::Made(id, _) | Fact::Gone(id, _) => (*id, None),
        });
        spots.collect()
    }

    /// The changes since that still count and could stop this undo, and whether they must.
    fn in_the_way(&self, undone: &BTreeSet<u64>) -> BTreeMap<u64, bool> {
        let counts = self.counts();
        let mut all = BTreeMap::new();
        for old in undone {
            let spots = self.spots(*old);
            let later = self.song.since(*old);
            for new in later.filter(|c| counts[c.number as usize] && !undone.contains(&c.number)) {
                let same = self.spots(new.number).iter().any(|(id, field)| {
                    spots
                        .iter()
                        .any(|(i, f)| i == id && (f == field || f.is_none() || field.is_none()))
                });
                let uses = new.facts.iter().any(|fact| {
                    let names =
                        |value: &Value| value.id().is_some_and(|i| spots.contains(&(i, None)));
                    match fact {
                        Fact::Made(_, record) => record.fields().any(|(_, value)| names(value)),
                        Fact::Set { now, .. } => now.as_ref().is_some_and(names),
                        Fact::Gone(..) => false,
                    }
                });
                if same || uses {
                    let must = same && new.undoes.is_empty();
                    *all.entry(new.number).or_default() |= must;
                }
            }
        }
        all
    }

    /// The song now, with everything these changes touched as it was before the first of them.
    fn without(&self, undone: &BTreeSet<u64>) -> BTreeMap<Id, BTreeMap<String, Value>> {
        let mut first: BTreeMap<Spot, u64> = BTreeMap::new();
        for number in undone {
            for spot in self.spots(*number) {
                first.entry(spot).or_insert(*number);
            }
        }
        let before = |number: u64| &self.states[number as usize - 1];
        let mut song = plain(self.states.last().unwrap());
        for ((id, field), number) in &first {
            // Whether it's there comes first in the order, before its fields.
            match field {
                None => match before(*number).get(*id) {
                    Some(record) => drop(song.insert(*id, fields(record))),
                    None => drop(song.remove(id)),
                },
                Some(field) => {
                    let was = before(*number).get(*id).and_then(|r| r.get(field));
                    match (song.get_mut(id), was) {
                        (Some(record), Some(was)) => {
                            record.insert(field.clone(), was.clone());
                        }
                        (Some(record), None) => {
                            record.remove(field);
                        }
                        (None, _) => {}
                    }
                }
            }
        }
        song
    }

    fn is_exactly(&self, expected: &BTreeMap<Id, BTreeMap<String, Value>>) {
        let now = plain(self.song.records());
        if now == *expected {
            return;
        }
        for id in now.keys().chain(expected.keys()) {
            assert_eq!(now.get(id), expected.get(id), "{id}");
        }
    }

    /// Everything that's kept up to date along the way is the same when worked out from nothing.
    fn check_everything(&self) {
        let song = &self.song;
        song.records().check().unwrap();
        assert!(song.records().names_are_right());
        let mut set: BTreeMap<Spot, u64> = BTreeMap::new();
        let (mut made, mut first_made) = (BTreeMap::new(), BTreeMap::new());
        for change in song.since(0) {
            for fact in &change.facts {
                match fact {
                    Fact::Set { id, field, .. } => {
                        set.insert((*id, Some(field.to_string())), change.number);
                    }
                    Fact::Made(id, _) => {
                        made.insert(*id, change.number);
                        first_made.entry(*id).or_insert(change.number);
                    }
                    Fact::Gone(..) => {}
                }
            }
        }
        for (id, record) in song.records().iter() {
            assert_eq!(song.made_by(id).map(|c| c.number), made.get(&id).copied());
            for (field, _) in record.fields() {
                let field = field.to_string();
                let last = song.last_changed(id, &field).map(|c| c.number);
                let expected = set.get(&(id, Some(field.clone())));
                let expected = expected.or(first_made.get(&id)).copied();
                assert_eq!(last, expected, "{id}.{field}");
            }
        }
        let counts = self.counts();
        for (n, counts) in counts.iter().enumerate().skip(1) {
            assert_eq!(song.undone_by(n as u64).is_none(), *counts, "change {n}");
        }
        let (who, half) = (&self.people[0].0, self.newest() / 2);
        let others = song
            .since(0)
            .filter(|c| c.number > half && c.by.who != *who);
        assert!(song.others_since(who, half).eq(others));
    }
}

fn fields(record: &Record) -> BTreeMap<String, Value> {
    let fields = record.fields();
    fields.map(|(f, v)| (f.to_string(), v.clone())).collect()
}

fn plain(records: &Records) -> BTreeMap<Id, BTreeMap<String, Value>> {
    let all = records.iter();
    all.map(|(id, record)| (id, fields(record))).collect()
}

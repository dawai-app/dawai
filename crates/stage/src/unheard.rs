//! Which lines of the list nobody has to wait for, because nothing will be heard of them.
use crate::Stage;
use song::{Fact, Field, Id};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use time::Ticks;

/// What will be heard of everything that's waiting, as things are now. It's worked out for the whole list at once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unheard {
    never: BTreeSet<u64>,
    settled: BTreeSet<u64>,
    nothing: BTreeSet<u64>,
}

impl Unheard {
    /// Nobody will ever hear this edit, because it's undone before it lands, or as it does. If that isn't sure, it's
    /// not said: one that waits for a recording can land before it's undone.
    pub fn is_never_heard(&self, number: u64) -> bool {
        self.never.contains(&number)
    }

    /// This edit has nothing left to do when it lands. It was heard early, such as when a person brought it back, or
    /// someone has changed the same things since.
    pub fn is_settled(&self, number: u64) -> bool {
        self.settled.contains(&number)
    }

    /// Nothing will be heard of this line: it's one of those two, or an undo that only sets what's sounding already. A
    /// person has nothing to wait for then.
    pub fn comes_to_nothing(&self, number: u64) -> bool {
        self.is_never_heard(number) || self.is_settled(number) || self.nothing.contains(&number)
    }
}

/// When something that's waiting lands, if nothing else is asked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lands {
    At(Ticks),
    /// The song doesn't get there.
    Nowhere,
    /// It's held, and what it waits for can come at any time.
    Unknown,
}

/// What the lines that will be heard are going to change.
#[derive(Default)]
struct Touched {
    /// Without a field: the record is made or removed.
    spots: HashSet<(Id, Option<Field>)>,
    ids: HashSet<Id>,
}

impl Touched {
    fn add(&mut self, fact: &Fact) {
        let field = match fact {
            Fact::Set { field, .. } => Some(*field),
            _ => None,
        };
        self.spots.insert((fact.id(), field));
        self.ids.insert(fact.id());
    }

    fn has(&self, fact: &Fact) -> bool {
        let id = fact.id();
        match fact {
            Fact::Set { field, .. } => {
                self.spots.contains(&(id, None)) || self.spots.contains(&(id, Some(*field)))
            }
            _ => self.ids.contains(&id),
        }
    }
}

impl Stage {
    /// Which lines of [`Stage::waiting`] nobody will hear anything of.
    pub fn unheard(&self) -> Unheard {
        let mut unheard = Unheard::default();
        let Some(oldest) = self.queue.keys().next() else {
            return unheard;
        };
        let mut undone_by: HashMap<u64, Vec<u64>> = HashMap::new();
        for change in self.song.since(*oldest) {
            for undone in &change.undoes {
                undone_by.entry(*undone).or_default().push(change.number);
            }
        }
        // Each only counts on older ones.
        let mut lands = BTreeMap::new();
        for number in self.queue.keys() {
            lands.insert(*number, self.when_it_lands(*number, &lands));
        }
        let mut touched = Touched::default();
        for (number, item) in &self.queue {
            if item.cue.is_some() {
                continue;
            }
            if self.is_off_whenever_it_counts(*number, &undone_by, &lands) {
                unheard.never.insert(*number);
            }
            if self.landing.is_settled(*number) {
                unheard.settled.insert(*number);
            }
            if self.takes_back_nothing(*number, &touched) {
                unheard.nothing.insert(*number);
            }
            if !unheard.comes_to_nothing(*number) {
                let facts = self.landing.still_to_do(*number);
                facts.for_each(|fact| touched.add(fact));
            }
        }
        unheard
    }

    /// `lands` has every older one.
    fn when_it_lands(&self, number: u64, lands: &BTreeMap<u64, Lands>) -> Lands {
        let item = &self.queue[&number];
        // What was removed can only be put back once the removal has landed.
        let mut after = self.landing.puts_back_what_they_remove(number);
        if item.due {
            let behind = self.everything_behind(number);
            // Until it's worked out what it waits for, that's taken to be what it undoes.
            let needs: Vec<u64> = if self.unlisted.contains(&number) {
                self.change(number).undoes.clone()
            } else {
                item.lacks.changes.clone()
            };
            let needs = needs.into_iter().filter(|n| self.queue.contains_key(n));
            after.extend(needs);
            let is_its_own = after.iter().all(|n| behind.contains(n));
            if after.is_empty() || !is_its_own || !item.lacks.files.is_empty() {
                return Lands::Unknown;
            }
        }
        if !item.due && item.moment.is_none() {
            return Lands::Nowhere;
        }
        let mut latest = item.moment.filter(|_| !item.due);
        for older in after {
            match lands.get(&older) {
                Some(Lands::At(at)) => latest = latest.max(Some(*at)),
                _ => return Lands::Unknown,
            }
        }
        latest.map_or(Lands::Unknown, Lands::At)
    }

    /// What it undoes, what that undid, and so on.
    fn everything_behind(&self, number: u64) -> BTreeSet<u64> {
        let (mut behind, mut left) = (BTreeSet::new(), vec![number]);
        while let Some(change) = left.pop().and_then(|number| self.song.change(number)) {
            let new = change
                .undoes
                .iter()
                .filter(|undone| behind.insert(**undone));
            left.extend(new.collect::<Vec<_>>());
        }
        behind
    }

    /// The edit, its undo, the undo of that, and so on: each of them turns it off or on again. At every moment the newest
    /// that has landed counts.
    fn is_off_whenever_it_counts(
        &self,
        number: u64,
        undone_by: &HashMap<u64, Vec<u64>>,
        lands: &BTreeMap<u64, Lands>,
    ) -> bool {
        if self.song.undone_by(number).is_none() {
            return false;
        }
        let (mut turns, mut left) = (BTreeSet::from([number]), vec![number]);
        while let Some(turn) = left.pop() {
            let undoes = undone_by.get(&turn).into_iter().flatten();
            left.extend(undoes.filter(|undo| turns.insert(**undo)));
        }
        // One that was cancelled and what cancelled it are next to each other, so the others stay on or off.
        turns.retain(|turn| !self.never_landed.contains(turn));
        let mut moments = vec![];
        for (turn, number) in turns.iter().enumerate() {
            let is_on = turn % 2 == 0;
            match (self.queue.get(number), lands.get(number)) {
                // A held one that turns it on could land before that.
                (Some(item), _) if item.due && is_on => return false,
                (_, Some(Lands::Unknown)) => return false,
                (_, Some(Lands::Nowhere)) => {}
                (_, Some(Lands::At(at))) => moments.push((*at, turn)),
                // It isn't waiting any more. An undo can land and leave what it undid in the list.
                (_, None) => moments.push((Ticks(i64::MIN), turn)),
            }
        }
        let newest = |now: Ticks| {
            let landed = moments.iter().filter(|(at, _)| *at <= now);
            landed.map(|(_, turn)| *turn).max()
        };
        let is_off = |(at, _): &(Ticks, usize)| newest(*at).is_some_and(|turn| turn % 2 == 1);
        !moments.is_empty() && moments.iter().all(is_off)
    }

    /// Whether it's an undo, and everything it would set is what's sounding already. Not if an older one that will be
    /// heard is going to change the same thing: it may land first. That can keep a line too many, never one too few.
    fn takes_back_nothing(&self, number: u64, touched: &Touched) -> bool {
        let is_undo = !self.change(number).undoes.is_empty();
        is_undo
            && !self
                .landing
                .still_to_do(number)
                .any(|fact| touched.has(fact))
            && self
                .landing
                .would_change_nothing(number, &self.everything_behind(number))
    }
}

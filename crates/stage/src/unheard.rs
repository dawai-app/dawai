//! Which lines of the list nobody has to wait for, because nothing will be heard of them.
use crate::landing::ByRecord;
use crate::moments::{can_move, moves_moments};
use crate::stage::Item;
use crate::{Stage, When};
use song::{Fact, Field, Id};
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
struct Lands {
    /// Not before this.
    from: Ticks,
    /// At the latest. `None` if that isn't known, such as for one that waits for a recording, for an undo that a rule
    /// could refuse, or if the moments can move before that.
    to: Option<Ticks>,
}

/// What's known about everything that's waiting.
#[derive(Default)]
struct Coming {
    /// `None` if the song doesn't get there.
    lands: BTreeMap<u64, Option<Lands>>,
    /// The older ones that each can't land without, and what those can't, and so on.
    needs: BTreeMap<u64, BTreeSet<u64>>,
    /// What undid each change since the oldest that's waiting.
    undone_by: HashMap<u64, Vec<u64>>,
    /// Those of which it isn't known when they land for another reason than that the moments can move.
    unsure: BTreeSet<u64>,
    /// A launch can bring some of it forward by itself.
    is_brought: bool,
}

/// What the lines that will be heard are going to change, and which of them do. Without a field: the record is made or
/// removed.
#[derive(Default)]
struct Touched {
    spots: HashMap<(Id, Option<Field>), Vec<u64>>,
    ids: HashMap<Id, Vec<u64>>,
}

impl Touched {
    fn add(&mut self, number: u64, fact: &Fact) {
        let field = match fact {
            Fact::Set { field, .. } => Some(*field),
            _ => None,
        };
        let id = fact.id();
        self.spots.entry((id, field)).or_default().push(number);
        self.ids.entry(id).or_default().push(number);
    }

    /// Whether any but these changes the same thing.
    fn has(&self, fact: &Fact, but: &BTreeSet<u64>) -> bool {
        let id = fact.id();
        let (one, other) = match fact {
            Fact::Set { field, .. } => (
                self.spots.get(&(id, None)),
                self.spots.get(&(id, Some(*field))),
            ),
            _ => (self.ids.get(&id), None),
        };
        let mut all = one.into_iter().chain(other).flatten();
        all.any(|number| !but.contains(number))
    }
}

impl Stage {
    /// Which lines of [`Stage::waiting`] nobody will hear anything of.
    pub fn unheard(&self) -> Unheard {
        let mut unheard = Unheard::default();
        let Some(oldest) = self.queue.keys().next() else {
            return unheard;
        };
        let mut coming = Coming::default();
        for change in self.song.since(*oldest) {
            for undone in &change.undoes {
                let by = coming.undone_by.entry(*undone).or_default();
                by.push(change.number);
            }
        }
        let (all, files) = (self.landing.by_record(), self.landing.files_to_come());
        let moving = all.iter().filter(|(id, _)| moves_moments(**id));
        let moving = moving.flat_map(|(id, all)| all.iter().map(|number| (*number, Some(*id))));
        // Going to another place can bring anything forward that comes after it.
        let jumps = self.queue.iter().filter(|(_, item)| item.jumps());
        let moving = moving.chain(jumps.map(|(number, _)| (*number, None)));
        let mut moving: Vec<(Ticks, u64, Option<Id>)> = moving
            .filter_map(|(number, id)| Some((self.own_moment(&self.queue[&number])?, number, id)))
            .collect();
        moving.sort();
        // A launch brings forward what makes its clip, and a start what makes its player, with all that needs. Which that is isn't looked at here.
        let launches = self.queue.values().filter(|item| {
            let mut all = item.begins();
            all.any(|id| self.maker(id).is_some())
        });
        let brought = launches.filter_map(|item| self.own_moment(item)).min();
        let other_loops = self.queue.values().filter(|item| item.changes_loops());
        let other_loops = other_loops.filter_map(|item| self.own_moment(item)).min();
        coming.is_brought = brought.is_some();
        // Each only counts on older ones.
        for number in self.queue.keys() {
            let after = self.landing.comes_after(*number, &all);
            let waits = files.get(number).is_some_and(|files| !files.is_empty());
            let own = self.own_moments(*number, &moving, brought, other_loops);
            // Also of one that the song doesn't get to now: something can still bring it there.
            let is_unsure = self.is_unsure(*number, &after, waits, &all);
            if is_unsure {
                coming.unsure.insert(*number);
            }
            let lands = own
                .and_then(|own| self.when_it_lands(*number, own, &after, is_unsure, &coming.lands));
            let mut needs = after.clone();
            for older in after {
                needs.extend(coming.needs.get(&older).into_iter().flatten());
            }
            coming.lands.insert(*number, lands);
            coming.needs.insert(*number, needs);
        }
        let mut touched = Touched::default();
        for (number, item) in &self.queue {
            if item.cue.is_some() {
                continue;
            }
            if self.is_off_whenever_it_counts(*number, &coming) {
                unheard.never.insert(*number);
            }
            if self.landing.is_settled(*number) {
                unheard.settled.insert(*number);
            }
            if self.takes_back_nothing(*number, &coming, &touched) {
                unheard.nothing.insert(*number);
            }
            if !unheard.comes_to_nothing(*number) {
                let facts = self.landing.still_to_do(*number);
                facts.for_each(|fact| touched.add(*number, fact));
            }
        }
        unheard
    }

    /// The moment it has by itself, whatever it waits for.
    fn own_moment(&self, item: &Item) -> Option<Ticks> {
        if item.due {
            Some(self.now().running)
        } else {
            item.moment
        }
    }

    /// The same, but as early and as late as it can become. When a new signature or tempo lands first, or the song jumps,
    /// it's worked out again.
    /// `brought`: when something can be brought forward to. `other_loops`: when a track can come to play something else.
    fn own_moments(
        &self,
        number: u64,
        moving: &[(Ticks, u64, Option<Id>)],
        brought: Option<Ticks>,
        other_loops: Option<Ticks>,
    ) -> Option<Lands> {
        let item = &self.queue[&number];
        let own = self.own_moment(item);
        let can_move = |(_, other, id): &&(Ticks, u64, Option<Id>)| {
            *other != number && !item.due && id.is_none_or(|id| can_move(item.asked, id))
        };
        let first = moving.iter().find(can_move).map(|(at, ..)| *at);
        let by_loop = !item.due && item.asked == When::Loop;
        let first = first
            .into_iter()
            .chain(other_loops.filter(|_| by_loop))
            .min();
        let lands = match first {
            Some(first) if own.is_none_or(|own| own > first) => Some(Lands {
                from: first,
                to: None,
            }),
            _ => own.map(|own| Lands {
                from: own,
                to: Some(own),
            }),
        };
        match (lands, brought) {
            (Some(lands), Some(brought)) => Some(Lands {
                from: lands.from.min(brought),
                ..lands
            }),
            (None, Some(from)) => Some(Lands { from, to: None }),
            (lands, None) => lands,
        }
    }

    /// `lands` has every older one. `None` if the song doesn't get there.
    fn when_it_lands(
        &self,
        number: u64,
        own: Lands,
        after: &BTreeSet<u64>,
        is_unsure: bool,
        lands: &BTreeMap<u64, Option<Lands>>,
    ) -> Option<Lands> {
        let mut from = own.from;
        for older in after {
            from = from.max((*lands.get(older)?)?.from);
        }
        let needs = self.waits_for(number, after);
        let latest = |needs: &BTreeSet<u64>| {
            let each = needs.iter().map(|n| (*lands.get(n)?)?.to);
            let each = each.collect::<Option<Vec<Ticks>>>()?;
            each.into_iter().chain([own.to?]).max()
        };
        let to = (!is_unsure).then(|| latest(&needs)).flatten();
        Some(Lands { from, to })
    }

    /// Those it lands with at the earliest. `after`: what it can't land before.
    fn waits_for(&self, number: u64, after: &BTreeSet<u64>) -> BTreeSet<u64> {
        let (item, mut needs) = (&self.queue[&number], after.clone());
        if item.due {
            // Until it's worked out what it waits for, that's taken to be what it undoes and what it can't land before.
            let more = if self.unlisted.contains(&number) {
                self.change(number).undoes.clone()
            } else {
                item.lacks.changes.clone()
            };
            needs.extend(more.iter().filter(|n| self.queue.contains_key(n)));
        }
        needs
    }

    /// Whether nobody knows when it lands, even if its moment stays where it is.
    fn is_unsure(
        &self,
        number: u64,
        after: &BTreeSet<u64>,
        can_be_late: bool,
        all: &ByRecord,
    ) -> bool {
        let item = &self.queue[&number];
        let is_undo = item.cue.is_none() && !self.change(number).undoes.is_empty();
        let could_be_refused = || {
            let behind = self.everything_behind(number);
            is_undo && self.landing.could_be_refused(number, &behind, all)
        };
        can_be_late
            || !item.lacks.files.is_empty()
            || item.due && self.waits_for(number, after).is_empty()
            || could_be_refused()
    }

    /// Whether this undo lands no later than an older one, wherever the song goes until then. So it is if both asked for the same
    /// moment, as when one was cancelled: whatever moves the one moves the other as far.
    fn lands_in_time_for(&self, undo: u64, older: u64, coming: &Coming) -> bool {
        let [this, that] = [undo, older].map(|number| self.queue.get(&number));
        let (Some(this), Some(that)) = (this, that) else {
            return false;
        };
        let asks = |item: &Item| (item.asked, item.missed, item.next_time, item.moment);
        let mut needs = coming.needs[&undo].iter();
        asks(this) == asks(that)
            && !this.due
            && !that.due
            && !coming.is_brought
            && !coming.unsure.contains(&undo)
            && needs.all(|need| *need == older || coming.needs[&older].contains(need))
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
    /// that has landed counts. If it isn't known when one lands, that's taken as what keeps the edit in the list.
    fn is_off_whenever_it_counts(&self, number: u64, coming: &Coming) -> bool {
        if self.song.undone_by(number).is_none() {
            return false;
        }
        let (mut turns, mut left) = (BTreeSet::from([number]), vec![number]);
        while let Some(turn) = left.pop() {
            let undoes = coming.undone_by.get(&turn).into_iter().flatten();
            left.extend(undoes.filter(|undo| turns.insert(**undo)));
        }
        // One that was cancelled and what cancelled it are next to each other, so the others stay on or off.
        turns.retain(|turn| !self.never_landed.contains(turn));
        let mut moments = vec![];
        // What turns it on, of those before, and when that can be at the earliest.
        let mut turns_on: Vec<(u64, Ticks)> = vec![];
        for (turn, number) in turns.iter().enumerate() {
            let is_on = turn % 2 == 0;
            let at = match coming.lands.get(number) {
                // It isn't waiting any more. An undo can land and leave what it undid in the list.
                None => Ticks(i64::MIN),
                Some(None) => continue,
                Some(Some(lands)) if is_on => lands.from,
                Some(Some(Lands { to: Some(to), .. })) => *to,
                // Nobody knows when. But it's in time if it moves together with all of those.
                Some(Some(_)) => {
                    let mut on = turns_on.iter();
                    let in_time = on.all(|(on, _)| self.lands_in_time_for(*number, *on, coming));
                    match turns_on.iter().map(|(_, at)| *at).min() {
                        Some(first) if in_time => first,
                        _ => return false,
                    }
                }
            };
            if is_on {
                turns_on.push((*number, at));
            }
            moments.push((at, turn));
        }
        let newest = |now: Ticks| {
            let landed = moments.iter().filter(|(at, _)| *at <= now);
            landed.map(|(_, turn)| *turn).max()
        };
        let is_off = |(at, _): &(Ticks, usize)| newest(*at).is_some_and(|turn| turn % 2 == 1);
        if moments.is_empty() {
            // The song gets to none of them now. If it does later, the newest has to be there in time.
            let newest = turns.last().filter(|_| turns.len() % 2 == 0);
            let mut on = turns.iter().step_by(2);
            return newest
                .is_some_and(|undo| on.all(|older| self.lands_in_time_for(*undo, *older, coming)));
        }
        moments.iter().all(is_off)
    }

    /// Whether it's an undo, and changes nothing: neither what's sounding, nor what comes with those it can't land
    /// without. Not if another older one that will be heard is going to change the same thing: it may land first. That
    /// can keep a line too many.
    fn takes_back_nothing(&self, number: u64, coming: &Coming, touched: &Touched) -> bool {
        if self.change(number).undoes.is_empty() {
            return false;
        }
        let behind = self.everything_behind(number);
        let mut beside = coming.needs[&number].clone();
        beside.retain(|older| !behind.contains(older));
        let mut facts = self.landing.still_to_do(number);
        !facts.any(|fact| touched.has(fact, &beside))
            && self.landing.would_add_nothing(number, &behind, &beside)
    }
}

//! Who changed what, and whether a change can still be undone.
use crate::records::Draft;
use crate::sentence::Sides;
use crate::value::Field;
use crate::{Cause, Change, Fact, Id, Kind, Records, Refusal, Value, Why};
use std::collections::HashMap;
use std::sync::Arc;

/// Every change, and for each record and field, the newest one to touch it.
#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    /// What was done up to this change isn't known any more. 0 if everything is.
    after: u64,
    changes: Vec<Logged>,
    traces: HashMap<Id, Trace>,
    /// The change that undid each one, for as long as it's undone.
    undone_by: HashMap<u64, u64>,
    /// The changes in each group, by the number of its first.
    groups: HashMap<u64, Vec<u64>>,
}

#[derive(Clone, Debug)]
struct Logged {
    /// Shared, so that handing it over to be saved costs nothing.
    change: Arc<Change>,
    /// One for each of its facts.
    links: Vec<Link>,
}

/// One fact in the history, in the order they were done. Change 0 is before the history: the song as it was then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
    change: u64,
    fact: usize,
}

/// How a fact hangs together with others about the same thing.
#[derive(Clone, Copy, Debug)]
struct Link {
    /// The one that touched it before.
    before: Place,
    /// The one this turned round, if it's part of an undo.
    undid: Option<Place>,
}

/// The newest fact about each thing. "The same thing" is one field, or whether the record is there.
#[derive(Clone, Debug, Default)]
struct Trace {
    there: Place,
    /// Only fields changed since the record was made. The others come from what made it.
    fields: Vec<(Field, Place)>,
}

/// How far back something goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Reached {
    place: Place,
    /// Whether the undo that's being done is what puts it back to that.
    by_undo: bool,
}

/// The same for a field, and for whether its record is there.
struct Back {
    set: Reached,
    there: Reached,
}

impl History {
    pub fn after(change: u64) -> History {
        History {
            after: change,
            ..History::default()
        }
    }

    /// The last change that isn't in it.
    pub fn starts_after(&self) -> u64 {
        self.after
    }

    pub fn change(&self, number: u64) -> Option<&Change> {
        self.logged(number).map(|l| &*l.change)
    }

    fn logged(&self, number: u64) -> Option<&Logged> {
        let found = self
            .changes
            .binary_search_by_key(&number, |l| l.change.number);
        found.ok().map(|n| &self.changes[n])
    }

    /// Every change after this number, oldest first.
    pub fn since(&self, number: u64) -> impl DoubleEndedIterator<Item = &Arc<Change>> {
        let from = self.changes.partition_point(|l| l.change.number <= number);
        self.changes[from..].iter().map(|l| &l.change)
    }

    pub fn was_ever_there(&self, id: Id) -> bool {
        self.traces.contains_key(&id)
    }

    pub fn last_there(&self, id: Id) -> u64 {
        self.traces.get(&id).map_or(0, |t| t.there.change)
    }

    /// The change that put these fields as they are, and which field that was. No field if they're as
    /// they were when it was made. A change that has been undone doesn't count, and nor does its undo.
    /// Nothing if they're from before the history, or if undoing these changes is what would put them
    /// as they'd be.
    ///
    /// With `taken_back` these changes aren't being undone: they're gone, as if they had been undone before. Then whatever
    /// put there what they had changed is still the one to name.
    pub fn put_there(
        &self,
        id: Id,
        fields: &[Field],
        undoing: &[u64],
        taken_back: bool,
    ) -> Option<(Option<Field>, u64)> {
        let trace = self.traces.get(&id)?;
        let oldest = undoing.iter().min().copied().unwrap_or(0);
        let oldest = if taken_back { 0 } else { oldest };
        let back = |field: Option<Field>| {
            let set = field.and_then(|field| trace.field(field));
            self.back_from(set.unwrap_or_default(), trace.there, undoing, oldest)
        };
        let mut all: Vec<_> = fields.iter().map(|f| (Some(*f), back(Some(*f)))).collect();
        if all.is_empty() {
            all.push((None, back(None)));
        }
        // What only brought it back has no say if one of these fields was put back since to what it was before that.
        let there = all.iter().map(|(_, back)| back.there).min()?;
        let mut newest = (None, 0);
        // If it's there because of the undo itself, nobody else made it so.
        if !(there.by_undo && there.place.change < oldest) {
            newest.1 = there.place.change;
        }
        let mut by_itself = false;
        for (field, Back { set, .. }) in &all {
            // A field that nobody has set is as it was made. Bringing the whole thing back doesn't
            // count as putting back its fields.
            if set.by_undo && set.place.max(there.place).change < oldest {
                by_itself = true;
            } else if set.place.change > newest.1 {
                newest = (*field, set.place.change);
            }
        }
        if newest.1 <= oldest {
            // None of the fields was set since. So it's what brought it back, which can have given it other values.
            let last = all.iter().map(|(_, back)| back.there.place.change).max()?;
            if last > oldest {
                newest = (None, last);
            }
        }
        // If the undo puts a field back, what's older isn't to blame. What came after it still is.
        Some(newest).filter(|(_, change)| *change > if by_itself { oldest } else { 0 })
    }

    /// What really set a field, and what really made its record, from the newest fact about each. An undo only put back
    /// what was there just before what it undid. So both go on from there, and what came in between has no say, even if
    /// it brought the record back. The changes being undone are left out.
    fn back_from(&self, set: Place, there: Place, undoing: &[u64], oldest: u64) -> Back {
        let from = |place| Reached {
            place,
            by_undo: false,
        };
        let (mut set, mut there) = (from(set), from(there));
        loop {
            let newest = if set.place > there.place {
                &mut set
            } else {
                &mut there
            };
            let Some(link) = self.link(newest.place) else {
                break;
            };
            if undoing.contains(&newest.place.change) {
                *newest = Reached {
                    place: link.before,
                    by_undo: true,
                };
                continue;
            }
            // An undo made since then counts, if what it undid is from before.
            let since = newest.place.change > oldest;
            let Some(undid) = link.undid.filter(|u| !(since && u.change < oldest)) else {
                break;
            };
            for reached in [&mut set.place, &mut there.place] {
                while *reached >= undid {
                    *reached = self.link(*reached).map_or(Place::default(), |l| l.before);
                }
            }
        }
        Back { set, there }
    }

    /// The change that last gave this field its value. If a group that was started again brought the record back, that's it: it
    /// can have another value then. An undo that brings it back leaves it as it was, so that doesn't count.
    pub fn last_changed(&self, id: Id, field: Field) -> u64 {
        let Some(trace) = self.traces.get(&id) else {
            return 0;
        };
        let set = trace.field(field).map_or(0, |place| place.change);
        set.max(self.first_made(trace.there).change)
    }

    /// What really made a record, if this only brought it back.
    fn first_made(&self, mut place: Place) -> Place {
        while let Some(undid) = self.link(place).and_then(|l| l.undid) {
            place = self.link(undid).map_or(Place::default(), |l| l.before);
        }
        place
    }

    fn link(&self, place: Place) -> Option<Link> {
        Some(self.logged(place.change)?.links[place.fact])
    }

    /// The last change there is.
    pub fn newest(&self) -> Option<u64> {
        self.changes.last().map(|logged| logged.change.number)
    }

    pub fn undone_by(&self, number: u64) -> Option<u64> {
        self.undone_by.get(&number).copied()
    }

    /// Adds a change that has just been done.
    pub fn add(&mut self, change: Arc<Change>) {
        let number = change.number;
        // An undo's facts are those of what it undoes, turned round, from the last to the first.
        let mut undone = Vec::new();
        for undoes in &change.undoes {
            let facts = self.change(*undoes).map_or(0, |c| c.facts.len());
            let places = (0..facts).rev().map(|fact| Place {
                change: *undoes,
                fact,
            });
            undone.extend(places);
        }
        let mut links = Vec::with_capacity(change.facts.len());
        for (n, fact) in change.facts.iter().enumerate() {
            let trace = self.traces.entry(fact.id()).or_default();
            let newest = match fact {
                Fact::Set { field, .. } => trace.field_mut(*field),
                Fact::Made(..) | Fact::Gone(..) => &mut trace.there,
            };
            links.push(Link {
                before: *newest,
                undid: undone.get(n).copied(),
            });
            *newest = Place {
                change: number,
                fact: n,
            };
        }
        // The newest first, as they were undone: one can be the undo of another that's undone here too, and that one's own undoing
        // is what counts in the end.
        for undoes in &change.undoes {
            self.undone_by.insert(*undoes, number);
            self.no_longer_counts(*undoes);
        }
        if let Some(group) = &change.group {
            self.groups.entry(group.first).or_default().push(number);
        }
        self.changes.push(Logged { change, links });
    }

    /// When an undo is undone, what it undid counts again. If that was an undo too, what that one
    /// undid is undone again, and so on.
    fn no_longer_counts(&mut self, undo: u64) {
        let mut next = vec![(undo, false)];
        while let Some((number, counts)) = next.pop() {
            for undone in self.change(number).map_or(vec![], |c| c.undoes.clone()) {
                if counts {
                    self.undone_by.insert(undone, number);
                } else {
                    self.undone_by.remove(&undone);
                }
                next.push((undone, !counts));
            }
        }
    }

    /// What undoing this change undoes: itself, or everything in its group.
    pub fn with_its_group(&self, number: u64) -> &[u64] {
        let group = self.change(number).and_then(|c| c.group.as_ref());
        match group {
            Some(group) => &self.groups[&group.first],
            None => &[],
        }
    }

    /// Whether every change of this group is still here. They're counted from 1.
    pub fn has_all_of(&self, first: u64) -> bool {
        let group = self.groups.get(&first).map_or(&[][..], |all| all);
        let place = |number: &u64| Some(self.change(*number)?.group.as_ref()?.place);
        (1..).zip(group).all(|(n, number)| place(number) == Some(n))
    }

    /// Undoes these changes, except any that are undone already. Refuses if someone has changed the
    /// same thing since. Returns the ones it undid, newest first.
    pub fn undo(&self, draft: &mut Draft, targets: &[u64]) -> Result<Vec<u64>, Refusal> {
        let (mut undoes, mut standing) = (vec![], Standing::new(self));
        let mut looked_at = None;
        for number in targets.iter().rev() {
            let logged = self.logged(*number).ok_or_else(|| self.missing(*number))?;
            if let Some(group) = &logged.change.group
                && looked_at != Some(group.first)
            {
                // Once for all of it: a group can have thousands.
                looked_at = Some(group.first);
                if !self.has_all_of(group.first) {
                    let wrong = format!("change {number} is in a group that's partly too old");
                    return Err(Refusal::new(wrong, TOO_OLD).why(Why::NotThere));
                }
            }
            if standing.has(*number) {
                standing.is_undone(*number);
                undoes.push(*number);
            }
        }
        if undoes.is_empty() {
            let number = targets.last().copied().unwrap_or(0);
            let by = self.undone_by(number).unwrap_or(0);
            let wrong = format!("change {number} is already undone, by change {by}");
            let fix = format!("To bring it back, undo change {by}");
            let cause = self.cause(None, None, by);
            let refusal = Refusal::new(wrong, fix).why(Why::AlreadyUndone);
            return Err(refusal.caused_by(vec![cause]));
        }
        self.turns_back(draft, &mut Undoing::new(self), &undoes)?;
        Ok(undoes)
    }

    /// Turns round all that these changes did. They come newest first, and none is undone.
    fn turns_back(
        &self,
        draft: &mut Draft,
        undoing: &mut Undoing,
        undoes: &[u64],
    ) -> Result<(), Refusal> {
        let (mut facts, mut clashes) = (vec![], vec![]);
        for number in undoes {
            let logged = self.logged(*number).ok_or_else(|| self.missing(*number))?;
            for (n, fact) in logged.change.facts.iter().enumerate().rev() {
                let place = Place {
                    change: *number,
                    fact: n,
                };
                clashes.extend(undoing.clash(draft.records, place, fact));
                undoing.step_back(fact, logged.links[n].before);
                facts.push((place, fact));
            }
        }
        self.refuse(draft.records, clashes)?;
        for (_, fact) in &facts {
            draft.put((*fact).clone().reversed())?;
        }
        self.refuse(draft.records, undoing.left_behind(draft.records, &facts))?;
        self.refuse(
            draft.records,
            undoing.in_another_unit(draft.records, &facts),
        )?;
        self.refuse(draft.records, undoing.needs(draft.records, &facts))
    }

    /// Those of these changes that aren't undone, if the newest is undone first. One that's undone by another of them counts
    /// too, because it's back once that is.
    pub fn standing(&self, targets: &[u64]) -> Vec<u64> {
        let mut standing = Standing::new(self);
        let mut all: Vec<u64> = { targets.iter().rev().copied() }
            .filter(|number| {
                let stands = standing.has(*number);
                if stands {
                    standing.is_undone(*number);
                }
                stands
            })
            .collect();
        all.reverse();
        all
    }

    /// Which of these can be undone, if each that can't is left as it is: the newest first, each on top of those before. So
    /// whatever one that stays stands on stays too. The records are as they were afterwards.
    pub fn those_that_can(&self, records: &mut Records, targets: &[u64]) -> Vec<u64> {
        let (mut undoing, mut standing) = (Undoing::new(self), Standing::new(self));
        let (mut can, mut done) = (vec![], vec![]);
        for number in targets.iter().rev() {
            let Some(change) = self.change(*number).filter(|_| standing.has(*number)) else {
                continue;
            };
            let before = undoing.known_of(&change.facts);
            let went = records.change(|draft| self.turns_back(draft, &mut undoing, &[*number]));
            match went {
                Ok(facts) => {
                    done.extend(facts);
                    standing.is_undone(*number);
                    can.push(*number);
                }
                Err(_) => undoing.knows_again(before),
            }
        }
        records.put_back(done);
        can.reverse();
        can
    }

    fn missing(&self, number: u64) -> Refusal {
        let refusal = if (1..=self.after).contains(&number) {
            Refusal::new(format!("change {number} is too old to undo"), TOO_OLD)
        } else {
            let fix = "Look at the history for the changes there are";
            Refusal::new(format!("{number} isn't a change to the song"), fix)
        };
        refusal.why(Why::NotThere)
    }

    /// Refuses if there are any clashes. The words are about the first, and the data about all.
    fn refuse(&self, records: &Records, clashes: Vec<Clash>) -> Result<(), Refusal> {
        let Some(first) = clashes.first() else {
            return Ok(());
        };
        let change = first.change;
        let did = match first.why {
            Why::GoneSince if first.cause != first.id => {
                let (id, kind) = (first.cause, first.cause.kind());
                match self.called(records, id, change) {
                    Some(name) if !name.is_empty() => {
                        format!("removed the {} {name:?} ({id})", kind.called())
                    }
                    _ => format!("removed the {} {id}", kind.called()),
                }
            }
            Why::GoneSince => "removed it".into(),
            Why::AddedToSince => format!("made {} use it", first.cause),
            _ => "changed it".to_string(),
        };
        let wrong = format!("change {change} has {did} since");
        let fix = format!("{UNDO_CHANGE}{change} first");
        let refusal = Refusal::new(wrong, fix).why(first.why);
        let refusal = match first.field {
            Some(field) => refusal.at(first.id, field),
            None => refusal.on(first.id),
        };
        let mut causes: Vec<Cause> = vec![];
        for clash in clashes {
            let field = match clash.why {
                Why::ChangedSince => clash.field,
                Why::AddedToSince => clash.uses,
                _ => None,
            };
            let cause = self.cause(Some(clash.cause), field, clash.change);
            if !causes.contains(&cause) {
                causes.push(cause);
            }
        }
        Err(refusal.caused_by(causes))
    }

    /// The name something has, or had before this change removed it.
    fn called(&self, records: &Records, id: Id, change: u64) -> Option<String> {
        let facts = self.change(change).map_or(&[][..], |c| &c.facts);
        let sides = Sides::new(records, facts);
        let name = sides.get(sides.there(id), id)?.get("name")?.text();
        name.map(str::to_string)
    }

    /// A change that's behind a refusal, and the thing it did that to. The song names it, once everything is
    /// back as it was.
    fn cause(&self, id: Option<Id>, field: Option<Field>, change: u64) -> Cause {
        let done = self.change(change);
        Cause {
            id,
            name: None,
            field: field.map(|field| field.to_string()),
            change: done.map(|c| c.number),
            who: done.map(|c| c.by.who.clone()),
        }
    }
}

/// Something done since that stops an undo.
struct Clash {
    why: Why,
    /// What the undo would have changed.
    id: Id,
    field: Option<Field>,
    /// The field of the cause that uses it, if that's what's in the way.
    uses: Option<Field>,
    /// What was changed since, what has come to use it, or what it needs that's gone.
    cause: Id,
    change: u64,
}

/// What a fix starts with that names a change to undo first. The number comes next. It's public
/// because a person sees no change numbers, so the window leaves such a fix out or gives its
/// own words.
pub const UNDO_CHANGE: &str = "Undo change ";

/// The fix when a change is too old to undo. It's public so that a window can tell this refusal
/// from others, and say in its own words what's wrong.
pub const TOO_OLD: &str = "The history doesn't go back that far. Change it back by hand";

impl Trace {
    fn field(&self, field: Field) -> Option<Place> {
        let own = self.fields.iter().find(|(f, _)| *f == field);
        own.map(|(_, place)| *place)
    }

    fn field_mut(&mut self, field: Field) -> &mut Place {
        let found = self.fields.iter().position(|(f, _)| *f == field);
        let n = found.unwrap_or_else(|| {
            self.fields.push((field, Place::default()));
            self.fields.len() - 1
        });
        &mut self.fields[n].1
    }
}

/// Which changes aren't undone, partway through undoing some.
struct Standing<'a> {
    history: &'a History,
    /// Only those that are different by now.
    now: HashMap<u64, bool>,
}

impl Standing<'_> {
    fn new(history: &History) -> Standing<'_> {
        Standing {
            history,
            now: HashMap::new(),
        }
    }

    fn has(&self, number: u64) -> bool {
        let was = || !self.history.undone_by.contains_key(&number);
        self.now.get(&number).copied().unwrap_or_else(was)
    }

    /// If it was an undo, what that undid is back, and so on.
    fn is_undone(&mut self, number: u64) {
        let mut next = vec![(number, false)];
        while let Some((number, stands)) = next.pop() {
            self.now.insert(number, stands);
            let undid = self.history.change(number).map_or(&[][..], |c| &c.undoes);
            next.extend(undid.iter().map(|undid| (*undid, !stands)));
        }
    }
}

/// What an undo partway through knew of some things.
struct Known {
    newest: Vec<((Id, Option<Field>), Option<Place>)>,
    there: Vec<(Id, Option<bool>)>,
}

/// An undo partway through.
struct Undoing<'a> {
    history: &'a History,
    /// For what's undone so far, the newest fact about it that's left. By field, or without one,
    /// for whether the record is there.
    newest: HashMap<(Id, Option<Field>), Place>,
    /// The records it has made or removed so far.
    there: HashMap<Id, bool>,
}

impl Undoing<'_> {
    fn new(history: &History) -> Undoing<'_> {
        Undoing {
            history,
            newest: HashMap::new(),
            there: HashMap::new(),
        }
    }

    /// What it knows of all that these facts are about, to go back to if they can't be undone.
    fn known_of(&self, facts: &[Fact]) -> Known {
        let about = facts.iter().map(|fact| match fact {
            Fact::Set { id, field, .. } => (*id, Some(*field)),
            fact => (fact.id(), None),
        });
        Known {
            newest: about
                .map(|about| (about, self.newest.get(&about).copied()))
                .collect(),
            there: { facts.iter().map(Fact::id) }
                .map(|id| (id, self.there.get(&id).copied()))
                .collect(),
        }
    }

    fn knows_again(&mut self, known: Known) {
        for (about, place) in known.newest {
            match place {
                Some(place) => self.newest.insert(about, place),
                None => self.newest.remove(&about),
            };
        }
        for (id, there) in known.there {
            match there {
                Some(there) => self.there.insert(id, there),
                None => self.there.remove(&id),
            };
        }
    }

    fn newest(&self, id: Id, field: Option<Field>) -> Place {
        let known = self.newest.get(&(id, field)).copied();
        known.unwrap_or_else(|| {
            let trace = self.history.traces.get(&id);
            let newest = trace.and_then(|t| match field {
                Some(field) => t.field(field),
                None => Some(t.there),
            });
            newest.unwrap_or_default()
        })
    }

    /// The newest fact about something that isn't from after `since` and undone since. A later
    /// change that was undone doesn't count, and nor does its undo.
    fn counts(&self, id: Id, field: Option<Field>, since: Place) -> Place {
        let mut place = self.newest(id, field);
        while place.change > since.change {
            let undid = self.history.link(place).and_then(|l| l.undid);
            let Some(undid) = undid.filter(|u| u.change > since.change) else {
                break; // it's a change of its own, or it undid something older
            };
            place = self
                .history
                .link(undid)
                .map_or(Place::default(), |l| l.before);
        }
        place
    }

    /// The change since then that gave this field the value it has, and the field. No field if that change made the record,
    /// or brought it back. An undo of something done since only put back what was there just before that. So it goes on from
    /// there, and what came in between has no say, even if it brought the record back.
    fn gave_value(&self, id: Id, field: Field, since: Place) -> (u64, Option<Field>) {
        let link = |place| self.history.link(place);
        let before = |place| link(place).map_or(Place::default(), |l| l.before);
        let (mut set, mut there) = (self.newest(id, Some(field)), self.newest(id, None));
        loop {
            let newest = set.max(there);
            let undid = link(newest).and_then(|l| l.undid);
            let Some(undid) = undid.filter(|u| u.change > since.change) else {
                return (newest.change, (set.change > there.change).then_some(field));
            };
            while set >= undid {
                set = before(set);
            }
            while there >= undid {
                there = before(there);
            }
        }
    }

    /// Where someone has touched what this fact did since.
    fn clash(&self, records: &Records, place: Place, fact: &Fact) -> Vec<Clash> {
        let id = fact.id();
        let there = self.there.get(&id).copied();
        let there = there.unwrap_or_else(|| records.get(id).is_some());
        let clash = |why, field, newest: Place| {
            vec![Clash {
                why,
                id,
                field,
                uses: None,
                cause: id,
                change: newest.change,
            }]
        };
        if let Fact::Set { field, .. } = fact {
            let newest = self.counts(id, Some(*field), place);
            if !there {
                return clash(Why::GoneSince, None, self.counts(id, None, place));
            }
            if newest != place {
                return clash(Why::ChangedSince, Some(*field), newest);
            }
            return vec![];
        }
        let newest = self.counts(id, None, place);
        if newest != place {
            let gone = matches!(fact, Fact::Made(..));
            let why = if gone {
                Why::GoneSince
            } else {
                Why::ChangedSince
            };
            return clash(why, None, newest);
        }
        let mut all = vec![];
        if let Fact::Made(..) = fact {
            for (field, _) in &self.history.traces[&id].fields {
                let newest = self.counts(id, Some(*field), place);
                if newest.change > place.change {
                    all.extend(clash(Why::ChangedSince, Some(*field), newest));
                }
            }
        }
        all
    }

    /// Goes on as if this fact had been undone.
    fn step_back(&mut self, fact: &Fact, before: Place) {
        let field = match fact {
            Fact::Set { field, .. } => Some(*field),
            Fact::Made(id, _) | Fact::Gone(id, _) => {
                self.there.insert(*id, matches!(fact, Fact::Gone(..)));
                None
            }
        };
        self.newest.insert((fact.id(), field), before);
    }

    /// What this would bring back can name something that was there then and has been removed since,
    /// such as the track a clip was in.
    fn needs(&self, records: &Records, undone: &[(Place, &Fact)]) -> Vec<Clash> {
        let mut all = vec![];
        for (place, fact) in undone {
            let id = fact.id();
            let back: Vec<(Field, &Value)> = match fact {
                Fact::Set { field, was, .. } => was.iter().map(|was| (*field, was)).collect(),
                Fact::Gone(_, record) => record.fields().collect(),
                Fact::Made(..) => continue,
            };
            for (field, value) in back {
                let gone = value.id().filter(|named| records.get(*named).is_none());
                // An older change in the same group may have put something else there.
                let stays = records.get(id).and_then(|r| r.at(field)) == Some(value);
                if let Some(cause) = gone.filter(|_| stays) {
                    all.push(Clash {
                        why: Why::GoneSince,
                        id,
                        field: Some(field),
                        uses: None,
                        cause,
                        change: self.counts(cause, None, *place).change,
                    });
                }
            }
        }
        all
    }

    /// Undoing "made a track" takes only the track. Anything put in it or cabled to it since would
    /// be left with nothing to name.
    fn left_behind(&self, records: &Records, undone: &[(Place, &Fact)]) -> Vec<Clash> {
        let mut all = vec![];
        for (place, fact) in undone {
            let id = fact.id();
            if !matches!(fact, Fact::Made(..)) || records.get(id).is_some() {
                continue;
            }
            for user in records.naming(id) {
                all.push(self.use_of(records, id, user, *place, |_, v| *v == Value::Id(id)));
            }
        }
        all
    }

    /// That something has come to use this one, by the newest change since then to any of these fields of it.
    fn use_of(
        &self,
        records: &Records,
        id: Id,
        user: Id,
        since: Place,
        counts: impl Fn(Field, &Value) -> bool,
    ) -> Clash {
        let record = records.get(user);
        let fields = record.into_iter().flat_map(|r| r.fields());
        let fields = fields.filter(|(field, value)| counts(*field, value));
        let gave = fields.map(|(field, _)| self.gave_value(user, field, since));
        let (change, uses) = gave.fold((0, None), |a, b| if b.0 > a.0 { b } else { a });
        Clash {
            why: Why::AddedToSince,
            id,
            field: None,
            uses,
            cause: user,
            change,
        }
    }

    /// Undoing a swap puts back the node that was there, and leaves what was made for the new one since: a setting of it, or a
    /// cable, a curve or a player that moves one. If the two have that setting in different units, its number would mean
    /// something else: 36 % would be 36 dB.
    fn in_another_unit(&self, records: &Records, undone: &[(Place, &Fact)]) -> Vec<Clash> {
        let mut all = vec![];
        for (place, fact) in undone {
            let (id, swapped_in) = match fact {
                Fact::Set {
                    id,
                    field,
                    now: Some(now),
                    ..
                } if id.kind() == Kind::Node && field.to_string() == "is" => (*id, now),
                _ => continue,
            };
            let Some(record) = records.get(id) else {
                continue;
            };
            let info = |is: &Value| records.nodes().get(is.text()?);
            let (Some(old), Some(new)) = (record.get("is").and_then(info), info(swapped_in)) else {
                continue;
            };
            let unit_differs = |setting: &str| {
                let both = old.setting(setting).zip(new.setting(setting));
                both.is_some_and(|(old, new)| old.unit != new.unit)
            };
            for (field, _) in record.fields() {
                let name = field.to_string();
                if !name.strip_prefix("set.").is_some_and(unit_differs) {
                    continue;
                }
                all.push(Clash {
                    why: Why::ChangedSince,
                    id,
                    field: Some(field),
                    uses: None,
                    cause: id,
                    change: self.gave_value(id, field, *place).0,
                });
            }
            for user in records.naming(id) {
                let moves = match user.kind() {
                    Kind::Cable if records.value(user, "to") == Some(id.into()) => "into",
                    Kind::Curve | Kind::Player => "setting",
                    _ => continue,
                };
                let setting = records.value(user, moves);
                let setting = setting.as_ref().and_then(Value::text);
                if setting.is_some_and(unit_differs) {
                    let is_more = |field: Field, _: &Value| field.to_string() != "name";
                    all.push(self.use_of(records, id, user, *place, is_more));
                }
            }
            // What's from before the swap was for the node that comes back.
            all.retain(|clash| clash.change > place.change);
        }
        all
    }
}

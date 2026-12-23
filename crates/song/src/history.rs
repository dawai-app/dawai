//! Who changed what, and whether a change can still be undone.
use crate::records::Draft;
use crate::value::Field;
use crate::{Change, Fact, Id, Refusal, Value};
use std::collections::HashMap;

/// Every change, and for each record and field, the newest one to touch it.
#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    changes: Vec<Logged>,
    traces: HashMap<Id, Trace>,
    /// The change that undid each one, for as long as it's undone.
    undone_by: HashMap<u64, u64>,
    /// The changes in each group, by the number of its first.
    groups: HashMap<u64, Vec<u64>>,
}

#[derive(Clone, Debug)]
struct Logged {
    change: Change,
    /// One for each of its facts.
    links: Vec<Link>,
}

/// One fact in the history. Change 0 is before the history: the song as it was then.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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

impl History {
    pub fn change(&self, number: u64) -> Option<&Change> {
        self.logged(number).map(|l| &l.change)
    }

    fn logged(&self, number: u64) -> Option<&Logged> {
        let found = self
            .changes
            .binary_search_by_key(&number, |l| l.change.number);
        found.ok().map(|n| &self.changes[n])
    }

    /// Every change after this number, oldest first.
    pub fn since(&self, number: u64) -> impl DoubleEndedIterator<Item = &Change> {
        let from = self.changes.partition_point(|l| l.change.number <= number);
        self.changes[from..].iter().map(|l| &l.change)
    }

    pub fn was_ever_there(&self, id: Id) -> bool {
        self.traces.contains_key(&id)
    }

    pub fn last_there(&self, id: Id) -> u64 {
        self.traces.get(&id).map_or(0, |t| t.there.change)
    }

    pub fn last_changed(&self, id: Id, field: Field) -> u64 {
        let Some(trace) = self.traces.get(&id) else {
            return 0;
        };
        match trace.field(field) {
            Some(place) => place.change,
            None => self.first_made(trace.there).change,
        }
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

    pub fn undone_by(&self, number: u64) -> Option<u64> {
        self.undone_by.get(&number).copied()
    }

    /// Adds a change that has just been done.
    pub fn add(&mut self, change: Change) {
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
            self.undone_by.insert(*undoes, number);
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
        for undoes in &change.undoes {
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

    /// Undoes these changes, except any that are undone already. Refuses if someone has changed the
    /// same thing since. Returns the ones it undid, newest first.
    pub fn undo(&self, draft: &mut Draft, targets: &[u64]) -> Result<Vec<u64>, Refusal> {
        let mut undoing = Undoing {
            history: self,
            newest: HashMap::new(),
        };
        let mut undoes = Vec::new();
        for number in targets.iter().rev() {
            let logged = self.logged(*number).ok_or_else(|| self.missing(*number))?;
            if self.undone_by.contains_key(number) {
                continue;
            }
            for (n, fact) in logged.change.facts.iter().enumerate().rev() {
                let place = Place {
                    change: *number,
                    fact: n,
                };
                undoing.check(draft, place, fact, logged.links[n].before)?;
                draft.put(fact.clone().reversed())?;
            }
            undoes.push(*number);
        }
        if undoes.is_empty() {
            let number = targets.last().copied().unwrap_or(0);
            let by = self.undone_by(number).unwrap_or(0);
            let wrong = format!("change {number} is already undone, by change {by}");
            let fix = format!("To bring it back, undo change {by}");
            return Err(Refusal::new(wrong, fix));
        }
        undoing.nothing_left_behind(draft)?;
        Ok(undoes)
    }

    fn missing(&self, number: u64) -> Refusal {
        let oldest = self.changes.first().map(|l| l.change.number);
        match oldest {
            Some(oldest) if number > 0 && number < oldest => Refusal::new(
                format!("change {number} is too old to undo"),
                format!("The oldest that can be undone is {oldest}"),
            ),
            _ => Refusal::new(
                format!("there's no change {number}"),
                "Look at the history for the changes there are",
            ),
        }
    }
}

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

/// An undo partway through.
struct Undoing<'a> {
    history: &'a History,
    /// For what's undone so far, the newest fact about it that's left. By field, or without one,
    /// for whether the record is there.
    newest: HashMap<(Id, Option<Field>), Place>,
}

impl Undoing<'_> {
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

    /// Whether nobody has touched what this fact did since. If so, it's about to be undone.
    fn check(
        &mut self,
        draft: &Draft,
        place: Place,
        fact: &Fact,
        before: Place,
    ) -> Result<(), Refusal> {
        let id = fact.id();
        let record = draft.records.get(id);
        let field = match fact {
            Fact::Set { field, .. } => {
                if record.is_none() {
                    let change = self.counts(id, None, place).change;
                    return Err(in_the_way(change, "removed it since".into()).on(id));
                }
                Some(*field)
            }
            Fact::Made(..) | Fact::Gone(..) => None,
        };
        let newest = self.counts(id, field, place);
        if newest != place {
            let did = match (field, record) {
                (None, None) => "removed it since",
                (None, Some(_)) => "brought it back since",
                _ => "changed it since",
            };
            let refusal = in_the_way(newest.change, did.into());
            return Err(match field {
                Some(field) => refusal.at(id, field),
                None => refusal.on(id),
            });
        }
        if let Fact::Made(..) = fact {
            for (field, _) in &self.history.traces[&id].fields {
                let newest = self.counts(id, Some(*field), place);
                if newest.change > place.change {
                    let refusal = in_the_way(newest.change, "changed it since".into());
                    return Err(refusal.at(id, field));
                }
            }
        }
        self.newest.insert((id, field), before);
        Ok(())
    }

    /// Undoing "made a clip" can't take away what others have put in it since.
    fn nothing_left_behind(&self, draft: &Draft) -> Result<(), Refusal> {
        for fact in &draft.facts {
            let id = fact.id();
            if draft.records.get(id).is_some() {
                continue;
            }
            let Some(user) = draft.records.naming(id).next() else {
                continue;
            };
            let record = draft.records.get(user);
            let fields = record.into_iter().flat_map(|r| r.fields());
            let names = fields.filter(|(_, value)| **value == Value::Id(id));
            // The changes that still stand, whatever was undone and brought back after them.
            let stands = |field| self.counts(user, field, Place::default()).change;
            let named = names.map(|(field, _)| stands(Some(field)));
            let there = stands(None);
            let change = named.max().unwrap_or(0).max(there);
            return Err(in_the_way(change, format!("made {user} use it since")).on(id));
        }
        Ok(())
    }
}

fn in_the_way(change: u64, what: String) -> Refusal {
    let wrong = format!("change {change} has {what}");
    Refusal::new(wrong, format!("Undo change {change} first")).because_of(change)
}

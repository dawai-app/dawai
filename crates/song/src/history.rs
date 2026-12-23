//! Who changed what, and whether a change can still be undone.
use crate::records::Draft;
use crate::value::Field;
use crate::{Change, Fact, Group, Id, Refusal, Value, Who};
use std::collections::HashMap;

/// Every change, and for each record and field, which ones it comes from.
#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    changes: Vec<Logged>,
    traces: HashMap<Id, Trace>,
    /// The change that undid each one, for as long as it's undone.
    undone_by: HashMap<u64, u64>,
    groups: HashMap<Group, Vec<u64>>,
}

#[derive(Clone, Debug)]
struct Logged {
    change: Change,
    /// For each of its facts, whose value stood before it and after it.
    stood: Vec<Stood>,
}

#[derive(Clone, Copy, Debug)]
struct Stood {
    before: u64,
    after: u64,
}

/// Where one field, or whether a record is there at all, comes from. 0 is before the history.
#[derive(Clone, Copy, Debug, Default)]
struct Mark {
    /// The newest change to touch it.
    last: u64,
    /// The change whose value it has now. Undoing goes back to an older one, so then the two
    /// differ. That's how undoing twice can walk back through one knob's past.
    stands: u64,
}

#[derive(Clone, Debug, Default)]
struct Trace {
    there: Mark,
    /// Only fields changed since the record was made. The others come from what made it.
    fields: Vec<(Field, Mark)>,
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
        self.traces.get(&id).map_or(0, |t| t.there.last)
    }

    pub fn last_changed(&self, id: Id, field: Field) -> u64 {
        self.traces.get(&id).map_or(0, |t| t.mark(field).last)
    }

    pub fn undone_by(&self, number: u64) -> Option<u64> {
        self.undone_by.get(&number).copied()
    }

    /// Whose group it is: whoever made its first change.
    pub fn owner(&self, group: Group) -> Option<&Who> {
        let first = self.groups.get(&group)?.first()?;
        self.change(*first).map(|c| &c.by.who)
    }

    /// Adds a change that has just been done.
    pub fn add(&mut self, change: Change) {
        let number = change.number;
        // An undo's facts are those of what it undoes, turned round, from the last to the first.
        let undoes = change.undoes.iter().filter_map(|n| self.logged(*n));
        let undone: Vec<Stood> = undoes.flat_map(|l| l.stood.iter().rev().copied()).collect();
        let mut stood = Vec::with_capacity(change.facts.len());
        for (n, fact) in change.facts.iter().enumerate() {
            let trace = self.traces.entry(fact.id()).or_default();
            let mark = match fact {
                Fact::Set { field, .. } => trace.mark_mut(*field),
                Fact::Made(..) | Fact::Gone(..) => &mut trace.there,
            };
            let before = mark.stands;
            let after = undone.get(n).map_or(number, |u| u.before);
            *mark = Mark {
                last: number,
                stands: after,
            };
            stood.push(Stood { before, after });
        }
        for n in 0..change.undoes.len() {
            self.set_undone(change.undoes[n], Some(number));
        }
        if let Some(group) = change.by.group {
            self.groups.entry(group).or_default().push(number);
        }
        self.changes.push(Logged { change, stood });
    }

    /// Undoing an undo brings back what it undid. That may be an undo itself, and so on.
    fn set_undone(&mut self, number: u64, by: Option<u64>) {
        let mut next = vec![(number, by)];
        while let Some((number, by)) = next.pop() {
            match by {
                Some(by) => self.undone_by.insert(number, by),
                None => self.undone_by.remove(&number),
            };
            let Some(change) = self.change(number) else {
                continue;
            };
            // What's added last is done first. An undo is taken back from its last to its first.
            match by {
                Some(_) => next.extend(change.undoes.iter().map(|n| (*n, None))),
                None => next.extend(change.undoes.iter().rev().map(|n| (*n, Some(number)))),
            }
        }
    }

    /// Undoes a change, or everything in its group that isn't undone yet. Refuses if someone has
    /// changed the same thing since. Returns the changes it undid, newest first.
    pub fn undo(&self, draft: &mut Draft, number: u64) -> Result<Vec<u64>, Refusal> {
        let change = self.change(number).ok_or_else(|| self.missing(number))?;
        let targets = match change.by.group {
            Some(group) => &self.groups[&group][..],
            None => &[number],
        };
        let mut undoing = Undoing {
            history: self,
            stands: HashMap::new(),
        };
        // Undoing an undo that's in the group makes what it undid count again.
        let mut back = Vec::new();
        let mut undoes = Vec::new();
        for number in targets.iter().rev() {
            if self.undone_by.contains_key(number) && !back.contains(number) {
                continue;
            }
            let logged = self.logged(*number).ok_or_else(|| self.missing(*number))?;
            for (fact, stood) in logged.change.facts.iter().zip(&logged.stood).rev() {
                undoing.check(draft, *number, fact, *stood)?;
                draft.put(fact.clone().reversed())?;
            }
            back.extend(&logged.change.undoes);
            undoes.push(*number);
        }
        if undoes.is_empty() {
            let by = self.undone_by[&number];
            let wrong = format!("change {number} is already undone, by change {by}");
            let fix = format!("To bring it back, undo change {by}");
            return Err(Refusal::new(wrong, fix));
        }
        self.nothing_left_behind(draft)?;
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
            let changed = names.map(|(field, _)| self.last_changed(user, field));
            let since = changed.max().unwrap_or(0).max(self.last_there(user));
            let wrong = format!("{user} has come to use it since, in change {since}");
            return Err(in_the_way(since, wrong).on(id));
        }
        Ok(())
    }
}

fn in_the_way(change: u64, wrong: String) -> Refusal {
    Refusal::new(wrong, format!("Undo change {change} first")).because_of(change)
}

impl Trace {
    fn mark(&self, field: Field) -> Mark {
        let own = self.fields.iter().find(|(f, _)| *f == field);
        own.map_or(self.untouched(), |(_, mark)| *mark)
    }

    fn mark_mut(&mut self, field: Field) -> &mut Mark {
        let found = self.fields.iter().position(|(f, _)| *f == field);
        let n = found.unwrap_or_else(|| {
            self.fields.push((field, self.untouched()));
            self.fields.len() - 1
        });
        &mut self.fields[n].1
    }

    /// A field nobody has changed since comes from what made the record.
    fn untouched(&self) -> Mark {
        Mark {
            last: self.there.stands,
            stands: self.there.stands,
        }
    }
}

/// An undo partway through: what stands now that some of it is done.
struct Undoing<'a> {
    history: &'a History,
    /// A field, or without one, whether the record is there.
    stands: HashMap<(Id, Option<Field>), u64>,
}

impl Undoing<'_> {
    /// Whether what this fact did is still so, and untouched by anyone since.
    fn check(
        &mut self,
        draft: &Draft,
        number: u64,
        fact: &Fact,
        stood: Stood,
    ) -> Result<(), Refusal> {
        let id = fact.id();
        let trace = &self.history.traces[&id];
        let now = draft.records.get(id);
        let since = |mark: Mark, stands: u64, what: &str, field: Option<Field>| {
            // Name what has to be undone first, not an undo that came after it.
            let change = if stands > number { stands } else { mark.last };
            let refusal = in_the_way(change, format!("change {change} has {what} it since"));
            Err(match field {
                Some(field) => refusal.at(id, field),
                None => refusal.on(id),
            })
        };
        let stands = |field| self.stands.get(&(id, field)).copied();
        let there = stands(None).unwrap_or(trace.there.stands);
        let field = match fact {
            Fact::Set { field, .. } => {
                let mark = trace.mark(*field);
                let stands = stands(Some(*field)).unwrap_or(mark.stands);
                if now.is_none() {
                    return since(trace.there, there, "removed", None);
                }
                if stands != stood.after {
                    return since(mark, stands, "changed", Some(*field));
                }
                Some(*field)
            }
            Fact::Made(_, record) => {
                let Some(now) = now.filter(|_| there == stood.after) else {
                    return since(trace.there, there, "removed", None);
                };
                for (field, mark) in &trace.fields {
                    let stands = stands(Some(*field)).unwrap_or(mark.stands);
                    if stands > number || now.at(*field) != record.at(*field) {
                        return since(*mark, stands, "changed", Some(*field));
                    }
                }
                None
            }
            Fact::Gone(..) => {
                if now.is_some() || there != stood.after {
                    return since(trace.there, there, "brought back", None);
                }
                None
            }
        };
        self.stands.insert((id, field), stood.before);
        Ok(())
    }
}

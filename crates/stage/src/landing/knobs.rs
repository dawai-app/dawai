//! What's heard of a knob, a switch, a cable's amount, a tempo, where a send is taken or what a trigger listens to while something
//! waits to set it, and which of what waits still has something to do.
//! Both are worked out anew each time, from what has set it in the song and from what has landed. So it makes no difference in which
//! order things land, and there's nothing to take back after looking ahead.
use super::{On, gives_a_setting, gives_a_value, is_as_a_setting, is_for_any_type};
use song::{Fact, Field, Id, Kind, Value};
use std::collections::{HashMap, HashSet};

pub(super) type Knob = (Id, Field);

/// A change that set it.
#[derive(Clone, Debug)]
struct Setter {
    number: u64,
    /// What the song had before.
    was: Option<Value>,
    /// If it sets it several times, the last counts.
    now: Option<Value>,
    on: On,
    is_value: bool,
    /// If it's an undo: those whose value it gives back and that still waited when it was made. The first of them that still waits
    /// goes on waiting, and until then what was there before that one is heard. Not if it's marked `false`: then the undo's own value
    /// is heard.
    gives_back: Vec<(u64, bool)>,
}

/// For each one that something waits for, all that set it since, in the song's order. The first of them found nothing else waiting.
#[derive(Clone, Debug, Default)]
pub(super) struct Knobs(HashMap<Knob, Vec<Setter>>);

fn knob(fact: &Fact, on: &On) -> Option<Knob> {
    let Fact::Set { id, field, .. } = fact else {
        return None;
    };
    let is_one = on.is_source || gives_a_setting(fact) || is_as_a_setting(*id, *field);
    is_one.then_some((*id, *field))
}

impl Knobs {
    /// Forgets those that nothing waits for any more.
    pub fn keep_what_waits(&mut self, waits: impl Fn(u64) -> bool) {
        self.0
            .retain(|_, all| all.iter().any(|one| waits(one.number)));
    }

    /// The newest change in the song. `whole`: whether an undo that gives back the value of this older one, which waits, leaves
    /// nothing else of it to be heard at once. An edit is never heard in halves.
    pub fn add(
        &mut self,
        number: u64,
        facts: &[Fact],
        on: &[On],
        undoes: &[u64],
        waits: impl Fn(u64) -> bool,
        mut whole: impl FnMut(u64) -> bool,
    ) {
        let mut own = vec![];
        for (fact, on) in facts.iter().zip(on) {
            let (Some(knob), Fact::Set { was, now, .. }) = (knob(fact, on), fact) else {
                continue;
            };
            let all = self.0.entry(knob).or_default();
            if let Some(last) = all.last_mut().filter(|last| last.number == number) {
                (last.now, last.on) = (now.clone(), *on);
                last.is_value &= gives_a_value(fact, on);
                continue;
            }
            own.push(knob);
            all.push(Setter {
                number,
                was: was.clone(),
                now: now.clone(),
                on: *on,
                is_value: gives_a_value(fact, on),
                gives_back: vec![],
            });
        }
        if undoes.is_empty() {
            return;
        }
        let undoes: HashSet<u64> = undoes.iter().copied().collect();
        for knob in own {
            let Some((undo, before)) = self.0.get_mut(&knob).and_then(|all| all.split_last_mut())
            else {
                continue;
            };
            // Of a group the oldest counts.
            let undone = before.iter().position(|one| undoes.contains(&one.number));
            let Some(older) = undone.and_then(|n| before[..n].last()) else {
                continue;
            };
            let further = older.gives_back.iter().map(|(number, _)| *number);
            for back in std::iter::once(older.number).chain(further) {
                if !waits(back) {
                    continue;
                }
                // A swap made since is nothing to that. A node's settings are for one type.
                let is_for_any = is_for_any_type(knob.0, knob.1);
                let is_for_the_same =
                    |on: On| on == undo.on || is_for_any && on.copy == undo.on.copy;
                let is_same = before.iter().any(|one| {
                    let is_it = one.number == back && one.is_value;
                    is_it && is_for_the_same(one.on) && one.now == undo.now
                });
                let can = is_same && undo.is_value && whole(back);
                undo.gives_back.push((back, can));
            }
        }
    }

    /// As if this change had never set it.
    pub fn never_was(&mut self, number: u64, fact: &Fact) {
        if let Fact::Set { id, field, .. } = fact
            && let Some(all) = self.0.get_mut(&(*id, *field))
        {
            all.retain(|one| one.number != number);
        }
    }

    fn of(&self, (id, field): Knob) -> Option<&[Setter]> {
        // That's asked first, because an edit can have thousands of others.
        if !matches!(
            id.kind(),
            Kind::Node | Kind::Rack | Kind::Cable | Kind::Tempo | Kind::Song
        ) {
            return None;
        }
        self.0.get(&(id, field)).map(Vec::as_slice)
    }

    /// What's heard once these have landed, in the copy of the record that this one was made for. A newer one that landed before it
    /// counts too: `has_something_to_do` goes by the same. `None` if it isn't in here.
    pub fn heard(
        &self,
        knob: Knob,
        number: u64,
        has_landed: impl Fn(u64) -> bool,
    ) -> Option<Option<Value>> {
        let all = self.of(knob)?;
        let copy = place_of(all, number)?.on.copy;
        let mut before = u64::MAX;
        loop {
            let Some(newest) = newest(all, copy, before, &has_landed) else {
                let first = all.iter().find(|one| one.on.copy == copy)?;
                return Some(first.was.clone());
            };
            match newest.leaves_waiting(&has_landed) {
                Some(waits) => before = waits,
                None => return Some(newest.now.clone()),
            }
        }
    }

    /// Whether this one, that waits, would change what's heard if it landed now. `None` if it isn't in here.
    pub fn has_something_to_do(
        &self,
        knob: Knob,
        number: u64,
        has_landed: impl Fn(u64) -> bool,
    ) -> Option<bool> {
        let all = self.of(knob)?;
        let copy = place_of(all, number)?.on.copy;
        let mut before = u64::MAX;
        loop {
            let newest = newest(all, copy, before, &has_landed);
            let Some(newest) = newest.filter(|newest| newest.number > number) else {
                return Some(true);
            };
            match newest.leaves_waiting(&has_landed) {
                Some(waits) if number < waits => before = waits,
                waits => return Some(waits == Some(number)),
            }
        }
    }
}

impl Setter {
    /// The one whose value it would give back, if that still waits.
    fn leaves_waiting(&self, has_landed: &impl Fn(u64) -> bool) -> Option<u64> {
        let mut back = self.gives_back.iter();
        let (number, can) = back.find(|(number, _)| !has_landed(*number))?;
        can.then_some(*number)
    }
}

fn place_of(all: &[Setter], number: u64) -> Option<&Setter> {
    let place = all.binary_search_by_key(&number, |one| one.number).ok()?;
    all.get(place)
}

/// The newest that has landed, of those before this one that are about the same copy of the record.
fn newest<'a>(
    all: &'a [Setter],
    copy: u64,
    before: u64,
    has_landed: &impl Fn(u64) -> bool,
) -> Option<&'a Setter> {
    let mut newest = all.iter().rev();
    newest.find(|one| one.number < before && one.on.copy == copy && has_landed(one.number))
}

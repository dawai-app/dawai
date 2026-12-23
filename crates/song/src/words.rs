//! What a person or an agent reads: how to fix a value, and what a change did.
use crate::{Fact, Hold, Id, KINDS, LONGEST, MODES, Records, Value};
use std::fmt::Display;
use time::Ticks;

/// How to fix a value that isn't allowed.
pub(crate) fn may_be(hold: Hold) -> String {
    let longest = Value::Time(Ticks(LONGEST));
    match hold {
        Hold::Time { from: 0 } => format!("It's a time, from 0 to {longest}"),
        Hold::Time { .. } => format!("It's a length of time, above 0 and up to {longest}"),
        Hold::Whole { low, high } => format!("It can be a whole number from {low} to {high}"),
        Hold::OneOf(all) => one_of(all.iter()),
        Hold::Number { low, high } => format!("It can be a number from {low} to {high}"),
        Hold::Order => "It can be any number".into(),
        Hold::Text { longest, lines } => {
            let lines = if lines { "" } else { ", on one line" };
            format!("It's text of up to {longest} characters{lines}")
        }
        Hold::File => {
            "It's a file's name, not a path: letters, numbers, dashes, underscores and dots".into()
        }
        Hold::Choice(all) => one_of(all.iter()),
        Hold::Switch => "It can be on or off".into(),
        Hold::Recording => "It can be a sample, or a slice of one".into(),
        Hold::Key => format!(
            "It's a note and a mode, such as F minor. The modes are {}",
            MODES.join(", ")
        ),
        Hold::Own => "It can only be on, or left out".into(),
        Hold::Names(kinds) | Hold::NamesHolder(kinds) => {
            let kinds: Vec<_> = kinds.iter().map(|k| k.with_article()).collect();
            format!("It can be {}", kinds.join(" or "))
        }
        _ => "It's a name, as text".into(),
    }
}

pub(crate) fn one_of<T: Display>(names: impl Iterator<Item = T>) -> String {
    let names: Vec<_> = names.map(|n| n.to_string()).collect();
    match &names[..] {
        [] => "Leave it out: there's nothing to choose from".into(),
        [one] => format!("It can only be {one}"),
        all => format!("It can be one of: {}", all.join(", ")),
    }
}

/// One line saying what a change did, such as `Filter: cutoff 800 → 1200`. `asked` is what someone
/// asked to remove, if they did: the rest went with it.
pub(crate) fn what_it_did(records: &Records, facts: &[Fact], asked: Option<Id>) -> String {
    let name = |id: Id| {
        let gone = facts.iter().find_map(|fact| match fact {
            Fact::Gone(gone, record) if *gone == id => record.get("name"),
            _ => None,
        });
        let name = gone.or_else(|| records.get(id)?.get("name"));
        match name.and_then(Value::text) {
            Some(name) if !name.is_empty() => name.to_string(),
            _ => format!("{} {id}", id.kind()),
        }
    };
    if let [
        Fact::Set {
            id,
            field,
            was,
            now,
        },
    ] = facts
    {
        let show = |value: &Option<Value>| {
            let unset = if field.setting {
                "its start"
            } else {
                "nothing"
            };
            value.as_ref().map_or(unset.into(), Value::to_string)
        };
        let name = match (field.is("name"), was) {
            (true, Some(Value::Text(old))) => old.to_string(),
            _ => name(*id),
        };
        return format!("{name}: {} {} → {}", field.name, show(was), show(now));
    }
    let mut parts = Vec::new();
    for (did, which) in [("made", 0), ("changed", 1), ("removed", 2)] {
        let mut ids: Vec<Id> = facts
            .iter()
            .filter(|fact| match fact {
                Fact::Made(..) => which == 0,
                Fact::Set { .. } => which == 1,
                Fact::Gone(..) => which == 2,
            })
            .map(Fact::id)
            .collect();
        ids.sort();
        ids.dedup();
        match (&ids[..], asked) {
            ([], _) => {}
            ([one], _) => parts.push(format!("{did} {}", name(*one))),
            (all, Some(first)) if which == 2 && all.contains(&first) => {
                let rest = count(all.iter().filter(|id| **id != first));
                parts.push(format!("removed {}, with {rest}", name(first)));
            }
            (all, _) => parts.push(format!("{did} {}", count(all.iter()))),
        }
    }
    let silent = records.left_going_nowhere(facts);
    if !silent.is_empty() {
        let verb = if silent.len() == 1 { "goes" } else { "go" };
        let names: Vec<_> = silent.into_iter().map(name).collect();
        parts.push(format!("{} now {verb} nowhere", names.join(", ")));
    }
    parts.join("; ")
}

/// `1 clip, 8 notes`.
fn count<'a>(ids: impl Iterator<Item = &'a Id>) -> String {
    let mut counts = vec![0; KINDS.len()];
    ids.for_each(|id| counts[id.kind() as usize] += 1);
    let some = KINDS.iter().zip(counts).filter(|(_, n)| *n > 0);
    let words = some.map(|(kind, n)| match (n, kind.name) {
        (1, name) => format!("1 {name}"),
        (n, "entry") => format!("{n} entries"),
        (n, name) => format!("{n} {name}s"),
    });
    words.collect::<Vec<_>>().join(", ")
}

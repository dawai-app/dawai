//! What can't be at the same place: two clips on a track's timeline, two clips of a track in a row, two
//! notes with one start and pitch, two points or slices or tempos at one time, two curves for one setting, two cables
//! from one place into another.
use crate::places::{place, placed_by};
use crate::refusal::IN_THE_SAME_EDIT;
use crate::{Fact, Id, Kind, Record, Records, Refusal, Value, Why};
use time::Ticks;

/// Looks only at what this put somewhere, and what's right beside it.
pub(super) fn check(records: &Records, fact: &Fact) -> Result<(), Refusal> {
    let moved = match fact {
        Fact::Set { id, field, .. } => placed_by(id.kind()).contains(field),
        Fact::Made(..) => true,
        Fact::Gone(..) => false,
    };
    if moved {
        has_its_place(records, fact.id())
    } else {
        Ok(())
    }
}

/// Whether nothing else is where this is.
pub(super) fn has_its_place(records: &Records, id: Id) -> Result<(), Refusal> {
    let Some(record) = records.get(id).filter(|_| id.kind() != Kind::Node) else {
        return Ok(()); // `own` looks at a track's nodes
    };
    if id.kind() == Kind::Clip && record.get("row").is_none() {
        return overlaps_nothing(records, id, record);
    }
    let Some((under, key)) = place(records.nodes(), id, record) else {
        return Ok(());
    };
    let Some(other) = records.places.at(under, key).find(|other| *other != id) else {
        return Ok(());
    };
    let value = |field| {
        let value = records.value(id, field);
        value.map_or(String::new(), |value| value.to_string())
    };
    let named = |field| match record.get(field).and_then(Value::id) {
        Some(id) => name(records, id),
        None => "the arrangement".into(),
    };
    let fix = |choose| format!("Change {other}, or choose another {choose}");
    let (field, wrong, fix) = match id.kind() {
        Kind::Note => {
            let (at, pitch) = (value("at"), value("pitch"));
            let wrong = format!("{other} is already at {at} with pitch {pitch}");
            ("at", wrong, fix("time or pitch"))
        }
        Kind::Clip => {
            let (row, track, clip) = (named("row"), named("in"), name(records, other));
            let wrong = format!("{track} already has a clip in {row}: {clip}");
            ("row", wrong, fix("scene"))
        }
        Kind::Curve => {
            let (setting, node, place) = (value("setting"), named("node"), named("in"));
            let wrong = format!("{other} is already the curve for {setting} of {node} in {place}");
            ("setting", wrong, "Add its points to that one".into())
        }
        Kind::Cable => {
            let into = match record.get("into").and_then(Value::text) {
                Some(into) => format!("{into} of {}", named("to")),
                None => named("to"),
            };
            let wrong = format!("{other} already goes from {} to {into}", named("from"));
            let fix = match record.get("amount") {
                Some(_) => format!("Change the amount of {other} instead"),
                None => format!("Use {other} instead, or remove it first"),
            };
            ("to", wrong, fix)
        }
        Kind::Entry => {
            let wrong = format!("{other} is already the slice at {}", value("set.at"));
            ("set.at", wrong, fix("place"))
        }
        kind => {
            let wrong = format!("{other} is already the {kind} at {}", value("at"));
            ("at", wrong, fix("time"))
        }
    };
    let refusal = Refusal::new(wrong, fix).at(id, field).why(Why::InTheWay);
    Err(refusal.about(records, vec![(other, placed_by(id.kind()).to_vec())]))
}

/// A clip lasts from `at` for as long as `for`, and the next can start right where it ends.
fn overlaps_nothing(records: &Records, id: Id, record: &Record) -> Result<(), Refusal> {
    let time = |record: &Record, field| record.get(field).and_then(Value::time);
    let span = |record: &Record| {
        let from = time(record, "at")?;
        Some((from, Ticks(from.0 + time(record, "for")?.0)))
    };
    let (Some(track), Some((from, to))) = (record.owner(), span(record)) else {
        return Ok(());
    };
    let there = records.places.clips_around(track, from, to);
    let there = there.filter_map(|other| Some((other, span(records.get(other)?)?)));
    let over: Vec<_> = there
        .filter(|(other, (_, end))| *other != id && *end > from)
        .collect();
    let Some((first, (starts, ends))) = over.first() else {
        return Ok(());
    };
    let more = match over.len() {
        1 => String::new(),
        n => format!(", and {} more", n - 1),
    };
    let [starts, ends] = [starts, ends].map(|t| Value::Time(*t).to_string());
    let first = name(records, *first);
    let wrong = format!("it overlaps {first}, which goes from {starts} to {ends}{more}");
    let fix = format!("Move or shorten one of them{IN_THE_SAME_EDIT}");
    let refusal = Refusal::new(wrong, fix).at(id, "at").why(Why::InTheWay);
    let causes = over
        .iter()
        .map(|(other, _)| (*other, placed_by(Kind::Clip).to_vec()));
    Err(refusal.about(records, causes.collect()))
}

/// `"Answer" (c4)`, or only the id of something without a name.
pub(super) fn name(records: &Records, id: Id) -> String {
    match records.name(id) {
        Some(name) if !name.is_empty() => format!("{} ({id})", Value::from(name)),
        _ => id.to_string(),
    }
}

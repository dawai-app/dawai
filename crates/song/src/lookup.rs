//! What a field may hold when that depends on other records or on which nodes exist.
use crate::kinds::SAMPLE_LISTS;
use crate::{Hold, Id, If, Kind, List, NodeInfo, Part, Record, Records, Setting, Value};

/// What a node record is, if that's a node that exists.
pub(crate) fn node(records: &Records, id: Id) -> Option<&NodeInfo> {
    records.nodes().get(records.get(id)?.get("is")?.text()?)
}

/// The same, for the node named in this field.
pub(crate) fn node_in<'a>(
    records: &'a Records,
    record: &Record,
    field: &str,
) -> Option<&'a NodeInfo> {
    node(records, record.get(field)?.id()?)
}

pub(crate) fn lists(records: &Records, id: Id) -> &[List] {
    match id.kind() {
        Kind::Node => node(records, id).map_or(&[], |n| &n.lists),
        Kind::Sample => &SAMPLE_LISTS,
        _ => &[],
    }
}

/// What can be under `set` in this record.
pub(crate) fn settings<'a>(records: &'a Records, kind: Kind, record: &Record) -> &'a [Setting] {
    let find = || match kind.info().field("set")?.holds {
        Hold::Settings => {
            let node = records.nodes().get(record.get("is")?.text()?)?;
            Some(&node.settings[..])
        }
        _ => {
            let name = record.get("list")?.text()?;
            let mut lists = lists(records, record.owner()?).iter();
            Some(&lists.find(|l| l.id == name)?.values[..])
        }
    };
    find().unwrap_or(&[])
}

pub(crate) fn setting<'a>(
    records: &'a Records,
    kind: Kind,
    record: &Record,
    name: &str,
) -> Option<&'a Setting> {
    let mut settings = settings(records, kind, record).iter();
    settings.find(|s| s.id == name)
}

/// The settings a curve or a player can set.
pub(crate) fn automated(node: &NodeInfo) -> impl Iterator<Item = &'static str> {
    let settings = node.settings.iter().filter(|s| s.can_be_automated());
    settings.map(|s| s.id)
}

/// What a cable can go into.
pub(crate) fn cable_inputs(node: &NodeInfo) -> impl Iterator<Item = &'static str> {
    let moved = node.settings.iter().filter(|s| s.amount.is_some());
    node.inputs.iter().copied().chain(moved.map(|s| s.id))
}

pub(crate) fn is_so(records: &Records, record: &Record, so: If) -> bool {
    match so {
        If::Names(field, kind) => {
            let named = record.get(field).and_then(Value::id);
            named.is_some_and(|id| id.kind() == kind)
        }
        If::Moves { node, input } => moved_by_cable(records, record, node, input).is_some(),
    }
}

/// The setting a cable moves, if it goes into one.
fn moved_by_cable<'a>(
    records: &'a Records,
    record: &Record,
    node: &str,
    input: &str,
) -> Option<&'a Setting> {
    node_in(records, record, node)?.setting(record.get(input)?.text()?)
}

/// Works out a [`Hold`] that depends on another record. `None` if that record is wrong itself.
pub(crate) fn settled(records: &Records, record: &Record, hold: Hold) -> Option<Hold> {
    let curved = |field| {
        let curve = records.get(record.get(field)?.id()?)?;
        node_in(records, curve, "node")?.setting(curve.get("setting")?.text()?)
    };
    match hold {
        Hold::ValueOf(curve) => Some(curved(curve)?.holds),
        Hold::ThenOf(curve) => Some(match curved(curve)?.holds {
            Hold::Number { .. } | Hold::Whole { .. } => Hold::Choice(&["hold", "line"]),
            // Nothing is partway between on and off.
            _ => Hold::Choice(&["hold"]),
        }),
        Hold::Below { of, field } => {
            let other = records.get(record.get(of)?.id()?)?;
            let high = other.get(field)?.whole()? - 1;
            Some(Hold::Whole { low: 0, high })
        }
        Hold::AmountFor { node, input } => moved_by_cable(records, record, node, input)?.amount,
        hold => Some(hold),
    }
}

/// The fields that say where something is, each with the number of its place.
pub(crate) fn places(kind: Kind) -> impl Iterator<Item = (u8, &'static str)> {
    let fields = kind.info().fields.iter();
    fields.filter_map(|f| match f.needed {
        crate::Needed::Place(number) => Some((number, f.name)),
        _ => None,
    })
}

/// Which part of a track this node could be.
pub(crate) fn track_part(records: &Records, node: &Record) -> Option<Part> {
    records.nodes().part(node.get("is")?.text()?)
}

/// Whether it's one of its track's own nodes.
pub(crate) fn is_own(records: &Records, id: Id) -> bool {
    id.kind() == Kind::Node && records.get(id).is_some_and(|r| r.get("own").is_some())
}

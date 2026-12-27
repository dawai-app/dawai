//! What a cable or a curve can reach, and what gets out of a node that holds nodes. Such a box runs
//! what's in it once for each note and adds that up, so sound only leaves through the box itself. A
//! control can leave: it follows the newest note.
use super::apart::name;
use crate::lookup::{node, node_in};
use crate::value::Field;
use crate::{Id, Kind, NodeInfo, Record, Records, Refusal, Value};

/// Whether what comes out of this is sound. A track's always is.
fn gives_sound(records: &Records, id: Id) -> bool {
    id.kind() == Kind::Track || node(records, id).is_some_and(|n| n.gives_sound)
}

/// Its record is right by itself, and so are the nodes it names.
pub(super) fn check_cable(records: &Records, id: Id, cable: &Record) -> Result<(), Refusal> {
    let named = |field| cable.get(field).and_then(Value::id);
    let (Some(from), Some(to)) = (named("from"), named("to")) else {
        return Ok(());
    };
    let info = node_in(records, cable, "to");
    let setting = (cable.get("into").and_then(Value::text)).and_then(|into| info?.setting(into));
    let sound = gives_sound(records, from);
    let owner = records.get(from).and_then(Record::owner);
    let inside = owner.filter(|of| of.kind() == Kind::Node);
    let refuse = |field: &str, wrong: String, fix: String| {
        let behind = || {
            let own = |fields: &[&'static str]| fields.iter().map(|f| Field::own(f)).collect();
            vec![
                (id, own(&["from", "to", "into"])),
                (from, own(&["is", "in"])),
                (to, own(&["is", "in"])),
            ]
        };
        let refusal = Refusal::new(wrong, fix).at(id, field);
        Err(refusal.or_hangs_on(behind))
    };
    let (from_name, to_name) = (|| name(records, from), || name(records, to));

    if !sound && setting.is_none() {
        let wrong = format!(
            "{} is a control, and only sound can go in there",
            from_name()
        );
        let fix = match &info.map(movable).unwrap_or_default()[..] {
            [] => "Connect it to a setting instead".into(),
            names => format!("Connect it to a setting, such as {}", names.join(", ")),
        };
        return refuse("into", wrong, fix);
    }
    if sound && let Some(setting) = setting.filter(|s| !s.fast) {
        let wrong = format!(
            "{} is a sound, and can't move {:?}",
            from_name(),
            setting.id
        );
        let fix = "Use a control to move it".into();
        return refuse("into", wrong, fix);
    }
    if setting.is_none() && info.is_some_and(|info| info.holds_nodes) {
        if inside == Some(to) {
            return Ok(());
        }
        let wrong = format!("only what's directly in {} can go in there", to_name());
        let fix = format!("Connect a device that's in {to}");
        return refuse("from", wrong, fix);
    }
    let Some(holder) = inside.filter(|holder| sound && !is_in(records, to, *holder)) else {
        return Ok(());
    };
    let way = node(records, holder).and_then(|info| info.inputs.first());
    let wrong = format!("sound only leaves {} through it", name(records, holder));
    let fix = match way {
        Some(way) => format!("Connect {from} into {way:?} of {holder}, and {holder} to {to}"),
        None => format!("Connect {holder} to {to} instead"),
    };
    refuse("from", wrong, fix)
}

/// The first few settings a control could go to.
fn movable(info: &NodeInfo) -> Vec<&'static str> {
    let moved = info.settings.iter().filter(|s| s.amount.is_some());
    moved.take(3).map(|s| s.id).collect()
}

/// Whether this is that, or somewhere in it.
pub(super) fn is_in(records: &Records, id: Id, holder: Id) -> bool {
    holders(records, id).any(|above| above == holder)
}

/// This, the box it's in, the box that's in, and so on. Nothing for a track.
pub(super) fn holders(records: &Records, id: Id) -> impl Iterator<Item = Id> {
    let node = |id: &Id| id.kind() == Kind::Node;
    std::iter::successors(Some(id).filter(node), move |id| {
        records.get(*id)?.owner().filter(node)
    })
}

/// A clip's curves only move settings on its own track.
pub(super) fn check_curve(records: &Records, id: Id, curve: &Record) -> Result<(), Refusal> {
    let named = |field| curve.get(field).and_then(Value::id);
    let (Some(clip), Some(node)) = (named("in"), named("node")) else {
        return Ok(());
    };
    let track = records.get(clip).and_then(Record::owner);
    let top = holders(records, node).last();
    if track == top.and_then(|top| records.get(top)?.owner()) {
        return Ok(());
    }
    let [clip_name, node_name] = [clip, node].map(|id| name(records, id));
    let track = track.map_or(String::new(), |track| name(records, track));
    let wrong = format!("{clip_name} only moves settings on {track}, and {node_name} isn't there");
    let fix = "Choose a device on that track, or put the curve in the arrangement";
    let place = vec![Field::own("in")];
    let mut behind = vec![(clip, place.clone())];
    behind.extend(holders(records, node).map(|id| (id, place.clone())));
    let refusal = Refusal::new(wrong, fix).at(id, "node");
    Err(refusal.about(records, behind))
}

//! A rack is a name round nodes on one track. "Racks" in plan/song-format.md has the rules.
use crate::lookup::node;
use crate::value::Field;
use crate::{Fact, Id, Kind, Record, Records, Refusal, Value};

/// The rack this node is in.
pub(crate) fn rack_of(records: &Records, id: Id) -> Option<Id> {
    records.get(id)?.get("rack")?.id()
}

/// The rack that this is in, or the box it's in.
pub(crate) fn rack_round(records: &Records, id: Id) -> Option<Id> {
    let up = std::iter::successors(Some(id), |id| records.get(*id)?.owner());
    let mut up = up.take(records.len() + 1);
    up.find_map(|id| rack_of(records, id))
}

/// Whether a node is on: it, and the rack it's in. A rack that's off leaves each node's own switch as it is, and the engine never
/// hears of racks, so whoever wants to know what's heard asks this. A box that's off isn't looked at.
pub fn is_on(records: &Records, node: Id) -> bool {
    let is_off = |id| records.value(id, "on") == Some(false.into());
    !is_off(node) && !rack_of(records, node).is_some_and(is_off)
}

fn is_macro(records: &Records, id: Id) -> bool {
    node(records, id).is_some_and(|info| info.knob.is_some())
}

/// A node on its own: whether it can be in the rack it names.
pub(super) fn check_node(records: &Records, id: Id, record: &Record) -> Result<(), Refusal> {
    let own = |fields: &[&'static str]| (id, fields.iter().map(|f| Field::own(f)).collect());
    let rack = record.get("rack").and_then(Value::id);
    if record.get("pinned").is_some() && (rack.is_none() || !is_macro(records, id)) {
        let refusal = Refusal::new(
            "only a macro in a rack can be pinned",
            "Leave 'pinned' out here",
        );
        let hangs_on = || vec![own(&["pinned", "rack", "is"])];
        return Err(refusal.at(id, "pinned").or_hangs_on(hangs_on));
    }
    let Some(rack) = rack else {
        return Ok(());
    };
    let no = |wrong: &str, fix: &str| Refusal::new(wrong, fix).at(id, "rack");
    if record.get("own").is_some() {
        let wrong = "it's one of the devices every track has, and those are in no rack";
        let refusal = no(wrong, "Leave it out of the rack");
        return Err(refusal.or_hangs_on(|| vec![own(&["rack", "own"])]));
    }
    if node(records, id).is_some_and(|info| info.only_sends_on) {
        let wrong = "a device that sends sound on can't be in a rack";
        let refusal = no(wrong, "Leave it out of the rack");
        return Err(refusal.or_hangs_on(|| vec![own(&["rack", "is"])]));
    }
    if records.get(rack).and_then(Record::owner) != record.owner() {
        let wrong = "a rack only has what's directly on its own track";
        let fix =
            "Take it out of the rack, or put it on the rack's track. A Notes box goes in whole";
        let hangs_on = || vec![own(&["rack", "in"]), (rack, vec![Field::own("in")])];
        return Err(no(wrong, fix).or_hangs_on(hangs_on));
    }
    Ok(())
}

/// A macro in a rack is only connected to what's in the same rack, whichever end an edit changes. That's asked of edits
/// alone: undo, an opened file and the copy that's sounding take one that goes elsewhere.
pub(super) fn check_edit(records: &Records, facts: &[Fact]) -> Result<(), Refusal> {
    for fact in facts {
        let id = fact.id();
        let changed = |fields: &[&str]| match fact {
            Fact::Made(..) => true,
            Fact::Gone(..) => false,
            Fact::Set {
                field, was, now, ..
            } => was != now && fields.iter().any(|name| field.is(name)),
        };
        let mut asked = vec![];
        if id.kind() == Kind::Cable && changed(&["from", "to"]) {
            asked.push(id);
        }
        if id.kind() == Kind::Node && changed(&["rack", "is"]) {
            asked.extend(records.cables_from(id).map(|(cable, _)| cable));
        }
        // It can have left the rack of a macro that's connected to it, or to something in it.
        if id.kind() == Kind::Node && changed(&["rack", "in"]) {
            asked.extend(cables_into(records, id));
        }
        for cable in asked {
            stays_inside(records, cable)?;
        }
    }
    Ok(())
}

/// The cables that go into this node, or into something in it.
pub(crate) fn cables_into(records: &Records, id: Id) -> Vec<Id> {
    let (mut into, mut all, mut next) = (vec![], vec![id], 0);
    while let Some(&id) = all.get(next) {
        next += 1;
        let cables = records.naming_of(id, Kind::Cable);
        into.extend(cables.filter(|cable| records.value(*cable, "to") == Some(id.into())));
        // In a draft, boxes can be in each other.
        let inside = records.naming_of(id, Kind::Node);
        let inside: Vec<Id> = inside.filter(|id| !all.contains(id)).collect();
        all.extend(inside);
    }
    into
}

/// If this cable goes from a rack's macro to something outside the rack: the macro, the rack and what it goes to.
pub(crate) fn leads_out(records: &Records, cable: Id) -> Option<[Id; 3]> {
    let end = |field| records.get(cable)?.get(field)?.id();
    let (from, to) = (end("from")?, end("to")?);
    let rack = rack_of(records, from).filter(|_| is_macro(records, from))?;
    (rack_round(records, to) != Some(rack)).then_some([from, rack, to])
}

fn stays_inside(records: &Records, cable: Id) -> Result<(), Refusal> {
    let Some([from, rack, to]) = leads_out(records, cable) else {
        return Ok(());
    };
    let name = |id| records.name(id).unwrap_or("Untitled");
    let wrong = format!(
        "{} is a macro of the rack {}, and {} isn't in that rack",
        name(from),
        name(rack),
        name(to)
    );
    let fix = "Connect it to something in the rack, or use a macro outside it";
    Err(Refusal::new(wrong, fix).at(cable, "to"))
}

//! Racks: `group` and `ungroup`, and `add`, `copy`, `move` and `remove` for one. The song's own draft does the work, and
//! here are the words around it. A rack's switch and a macro's `pinned` are plain `set`s.
use super::add::{holder, node_after};
use super::node::{came_says, has_more};
use super::step::{Fields, maybe, only};
use super::swap::{all_it_has, lost};
use super::{Making, from_draft};
use crate::Refusal;
use crate::about::{few, info, inside, shown_name, track_of};
use crate::look::values::Reading;
use crate::places::plain;
use serde_json::Value as Json;
use song::{Id, Kind, Place, Record, Records, Value};

const GROUP: &str = "Use {\"group\": [\"bass/filter\", \"bass/drive\"], \"name\": \"Growl\"}";
const UNGROUP: &str = "Use {\"ungroup\": \"bass/Growl\"}";

/// The rack that a node is in.
pub fn rack_of(records: &Records, node: Id) -> Option<Id> {
    records.value(node, "rack").and_then(|rack| rack.id())
}

/// What's directly in a rack.
pub fn members(records: &Records, rack: Id) -> Vec<Id> {
    let all = records.naming_of(rack, Kind::Node);
    all.filter(|id| rack_of(records, *id) == Some(rack))
        .collect()
}

fn names_of(reading: &Reading, all: &[Id]) -> String {
    let all: Vec<String> = all.iter().map(|id| reading.short(*id)).collect();
    few(&all)
}

/// The rack that a step names.
fn rack_called(reading: &Reading, name: &str) -> Result<Id, Refusal> {
    let id = reading.names.find(name)?.id;
    if id.kind() == Kind::Rack {
        return Ok(id);
    }
    let wrong = format!("{} isn't a rack", reading.names.name(id));
    Err(Refusal::new(wrong, UNGROUP))
}

pub fn group(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(fields, "group", &["group", "name"])?;
    let (nodes, name) = {
        let reading = draft.reading();
        let names = &reading.names;
        let all = fields["group"].as_array().filter(|all| !all.is_empty());
        let all = all.ok_or_else(|| Refusal::new("\"group\" takes a list of devices", GROUP))?;
        let mut nodes = vec![];
        for one in all {
            let one = one.as_str();
            let one = one.ok_or_else(|| Refusal::new("\"group\" takes names", GROUP))?;
            let id = names.find(one)?.id;
            if id.kind() != Kind::Node {
                let wrong = format!(
                    "{} isn't a device, so it can't go in a rack",
                    names.name(id)
                );
                return Err(Refusal::new(wrong, GROUP));
            }
            nodes.push(id);
        }
        let track = track_of(reading.song, nodes[0]);
        let name = match (maybe(fields, "name")?, track) {
            (Some(name), Some(track)) => {
                names.can_call_on(Kind::Rack, Some(track), name)?;
                name.trim().to_string()
            }
            (Some(name), None) => name.trim().to_string(),
            (None, track) => track.map_or("Rack".into(), |track| names.free(track, "Rack")),
        };
        (nodes, name)
    };
    let rack = from_draft(draft, |draft| draft.group(&nodes, &name))?;
    let reading = draft.reading();
    let all = members(reading.song, rack);
    let as_said = plain(&reading.names.name(rack));
    Ok(format!(
        "Made the rack {}, with {} in it. For a knob of its own: {{\"add\": \"macro\", \"name\": \"Dirt\", \"to\": \
         \"{as_said}\"}}, then connect it",
        reading.names.with_id(rack),
        names_of(&reading, &all)
    ))
}

pub fn ungroup(draft: &mut Making, fields: &Fields) -> Result<String, Refusal> {
    only(fields, "ungroup", &["ungroup"])?;
    let (rack, was, held, on_before) = {
        let reading = draft.reading();
        let rack = rack_called(&reading, maybe(fields, "ungroup")?.unwrap_or_default())?;
        let held = members(reading.song, rack);
        let held: Vec<(Id, String)> = held
            .into_iter()
            .map(|id| (id, shown_name(reading.song, id)))
            .collect();
        let on = held.iter().map(|(id, _)| *id);
        let on: Vec<Id> = on.filter(|id| is_switched_on(reading.song, *id)).collect();
        (rack, reading.names.with_id(rack), held, on)
    };
    from_draft(draft, |draft| draft.ungroup(rack))?;
    let reading = draft.reading();
    let song = reading.song;
    let mut says = format!("Ungrouped {was}");
    let gone = held.iter().filter(|(id, _)| song.get(*id).is_none());
    let gone: Vec<String> = gone.map(|(_, name)| name.clone()).collect();
    if !gone.is_empty() {
        says.push_str(&format!(". Gone, as it moved nothing: {}", few(&gone)));
    }
    let knobs = held.iter().map(|(id, _)| *id);
    let knobs: Vec<Id> = knobs.filter(|id| is_macro(song, *id)).collect();
    if !knobs.is_empty() {
        let knobs = names_of(&reading, &knobs);
        says.push_str(&format!(". Still on the track: the macro {knobs}"));
    }
    let off = on_before.into_iter();
    let off: Vec<Id> = off
        .filter(|id| song.get(*id).is_some() && !is_switched_on(song, *id))
        .collect();
    if !off.is_empty() {
        says.push_str(&format!(
            ". The rack was off, so these are switched off each now: {}",
            names_of(&reading, &off)
        ));
    }
    Ok(says)
}

fn is_switched_on(records: &Records, id: Id) -> bool {
    records.value(id, "on") != Some(Value::Switch(false))
}

pub fn is_macro(records: &Records, id: Id) -> bool {
    info(records, id).is_some_and(|info| info.knob.is_some())
}

/// `{"add": "macro", "to": "bass/Growl"}`: a knob of the rack's own.
pub fn add_macro(draft: &mut Making, fields: &Fields, rack: Id) -> Result<String, Refusal> {
    only(fields, "add", &["add", "name", "to"])?;
    let name = {
        let reading = draft.reading();
        let Some(name) = maybe(fields, "name")? else {
            let fix = "Use {\"add\": \"macro\", \"name\": \"Dirt\", \"to\": \"bass/Growl\"}";
            return Err(Refusal::new("A new macro needs a name", fix));
        };
        let track = track_of(reading.song, rack);
        reading.names.can_call_on(Kind::Node, track, name)?;
        name.trim().to_string()
    };
    let knob = from_draft(draft, |draft| draft.add_macro(rack, &name))?;
    let reading = draft.reading();
    Ok(format!(
        "Added the macro {} to the rack {}. It moves nothing until it's connected to something in it",
        reading.names.with_id(knob),
        reading.names.name(rack)
    ))
}

pub fn remove(draft: &mut Making, rack: Id) -> Result<String, Refusal> {
    let says = {
        let reading = draft.reading();
        let held = members(reading.song, rack);
        let name = reading.names.with_id(rack);
        match held.is_empty() {
            true => format!("Removed the rack {name}"),
            false => format!(
                "Removed the rack {name}, and with it {}",
                names_of(&reading, &held)
            ),
        }
    };
    from_draft(draft, |draft| draft.take_out_rack(rack))?;
    Ok(says)
}

/// Where a rack is to go: on the track `to` says, or right after what `after` names. Without either, `None`.
/// `rack` is nothing if it isn't in the song yet.
pub(super) fn place(
    reading: &Reading,
    rack: Option<Id>,
    fields: &Fields,
) -> Result<Option<Place>, Refusal> {
    let own = rack.map(|rack| track_of(reading.song, rack).unwrap_or(rack));
    let to = match maybe(fields, "to")? {
        Some(to) => Some(holder(reading, to)?),
        None => None,
    };
    if let Some(to) = to.filter(|to| to.kind() != Kind::Track) {
        let wrong = format!("{} isn't a track", reading.names.name(to));
        return Err(Refusal::new(
            wrong,
            "A rack is directly on a track: name one in \"to\"",
        ));
    }
    Ok(match maybe(fields, "after")? {
        Some(after) => {
            let after = node_after(reading, to.or(own).unwrap_or(Id::SONG), after)?;
            Some(Place::After(after))
        }
        None => to.map(Place::In),
    })
}

pub fn copy(draft: &mut Making, fields: &Fields, rack: Id) -> Result<String, Refusal> {
    only(fields, "copy", &["copy", "to", "after", "name"])?;
    let (place, name, from, stays) = {
        let reading = draft.reading();
        let names = &reading.names;
        // With neither word, right after the first one.
        let place = place(&reading, Some(rack), fields)?.unwrap_or(Place::After(rack));
        let (Place::In(on) | Place::After(on)) = place;
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call_on(Kind::Rack, track_of(reading.song, on), name)?;
                Some(name.trim().to_string())
            }
            None => None,
        };
        let mut all = members(reading.song, rack);
        for node in all.clone() {
            all.extend(inside(reading.song, node, Kind::Node));
        }
        (place, name, names.name(rack), has_more(reading.song, &all))
    };
    let (copy, came) = from_draft(draft, |draft| {
        stage::copy_rack(draft, rack, place, name.as_deref())
    })?;
    let reading = draft.reading();
    let mut says = format!(
        "Added {}, a copy of {from}, with {} in it",
        reading.names.with_id(copy),
        names_of(&reading, &members(reading.song, copy))
    );
    if stays {
        says.push_str(&format!(
            ". Connections, triggers and curves from outside it stay with {from}"
        ));
    }
    says.push_str(&came_says(&reading, &came));
    Ok(says)
}

pub fn move_it(draft: &mut Making, fields: &Fields, rack: Id) -> Result<String, Refusal> {
    only(fields, "move", &["move", "to", "after", "name"])?;
    let (place, name, was, had, leaves) = {
        let reading = draft.reading();
        let (song, names) = (reading.song, &reading.names);
        let was = names.name(rack);
        let Some(place) = place(&reading, Some(rack), fields)? else {
            let fix =
                "Use \"after\" with the name of what should come before it, or \"to\" with a track";
            return Err(Refusal::new(format!("Say where {was} goes"), fix));
        };
        let (Place::In(on) | Place::After(on)) = place;
        let there = track_of(song, on);
        let leaves = there != track_of(song, rack);
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call(Some(rack), there, name)?;
                Some(name.trim().to_string())
            }
            None => None,
        };
        let mut had = vec![];
        if leaves {
            let mut all = members(song, rack);
            for node in all.clone() {
                all.extend(inside(song, node, Kind::Node));
            }
            for node in all {
                let its = all_it_has(&reading, node).into_iter();
                had.extend(its.map(|kept| kept.of(&shown_name(song, node))));
            }
        }
        (place, name, was, had, leaves)
    };
    let (before, cleared) = (draft.draft.steps().len(), draft.draft.cleared().len());
    let came = from_draft(draft, |draft| {
        let came = stage::move_rack(draft, rack, place)?;
        if let Some(name) = &name {
            draft.step(song::Step::set(rack, "name", name.as_str()))?;
        }
        Ok(came)
    })?;
    let reading = draft.reading();
    let mut had = had;
    if leaves {
        let cleared = &draft.draft.cleared()[cleared..];
        had.retain(|kept| cleared.iter().any(|one| one.id == kept.id));
    }
    let gone = lost(had, &draft.draft.steps()[before..], &reading);
    let mut says = match leaves {
        true => format!("Moved {was} to {}", reading.names.with_id(rack)),
        false => format!("Moved {}", reading.names.with_id(rack)),
    };
    if !gone.is_empty() {
        says.push_str(&format!(". It couldn't keep {}", few(&gone)));
    }
    says.push_str(&came_says(&reading, &came));
    Ok(says)
}

/// The rack that a node's `to` means, if that's what it names.
pub fn called_by_to(reading: &Reading, to: Option<&Json>) -> Option<Id> {
    let to = to.and_then(Json::as_str)?;
    let id = reading.names.find_one_of(to, &[Kind::Track]).ok()?.id;
    Some(id).filter(|id| id.kind() == Kind::Rack)
}

/// The track that has this: what's in a rack is on its track.
pub fn on_the_track(records: &Records, id: Id) -> Id {
    match id.kind() {
        Kind::Rack => records.get(id).and_then(Record::owner).unwrap_or(id),
        _ => id,
    }
}

//! `copy` and `move` for a node. The song's own draft copies it or puts it somewhere else and joins the sound up. Here are
//! the words around that, and the names of a copy.
use super::add::{Role, holder, kind_of, node_after, place, role};
use super::step::{Fields, maybe, only};
use super::swap::{Kept, all_it_has, lost};
use super::{Making, from_draft, rack};
use crate::Refusal;
use crate::about::{few, info, inside, shown_name, track_of};
use crate::look::values::Reading;
use crate::places::plain;
use song::{CopyNode, Id, Kind, Place, Record, Records, Step, Value};
use stage::{CameAcross, MACRO};

fn owner(records: &Records, id: Id) -> Id {
    records.get(id).and_then(Record::owner).unwrap_or(id)
}

/// The track or box it's to go in: the one `to` says, or the one `after` is in, or else where the node is.
fn target(reading: &Reading, node: Id, fields: &Fields) -> Result<Id, Refusal> {
    let own = owner(reading.song, node);
    Ok(match (maybe(fields, "to")?, maybe(fields, "after")?) {
        (Some(to), _) => holder(reading, to)?,
        (None, Some(after)) => owner(reading.song, node_after(reading, own, after)?),
        (None, None) => own,
    })
}

/// Whether something that isn't the sound going through it goes with these nodes: what moves them or they move, their
/// triggers, curves and players.
pub(super) fn has_more(records: &Records, all: &[Id]) -> bool {
    let mut cables = records.of(Kind::Cable);
    let tied = cables.any(|(_, cable)| {
        let end = |field| cable.get(field).and_then(Value::id);
        let ours = |field| end(field).is_some_and(|id| all.contains(&id));
        let into = cable.get("into").and_then(Value::text);
        ours("from") != ours("to") && (cable.get("amount").is_some() || into == Some("trigger"))
    });
    tied || all.iter().any(|id| {
        [Kind::Curve, Kind::Player]
            .into_iter()
            .any(|kind| records.naming_of(*id, kind).next().is_some())
    })
}

pub fn copy(draft: &mut Making, fields: &Fields, source: Id) -> Result<String, Refusal> {
    only(fields, "copy", &["copy", "to", "after", "name"])?;
    let (add, from, stays, track) = {
        let reading = draft.reading();
        let (song, names) = (reading.song, &reading.names);
        let from = names.name(source);
        let Some(kind) = info(song, source) else {
            return Err(Refusal::new(
                format!("{from} can't be copied"),
                "Add another one like it",
            ));
        };
        if kind.id == MACRO {
            let fix = "Add another with {\"add\": \"macro\", \"name\": \"Bite\"}";
            return Err(Refusal::new("dawai can't copy a macro", fix));
        }
        let into = target(&reading, source, fields)?;
        let track = track_of(song, into).unwrap_or(into);
        let kind = kind_of(song, Some(kind.id), &names.name(track))?;
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call_on(Kind::Node, Some(track), name)?;
                name.trim().to_string()
            }
            None => names.free(track, &shown_name(song, source)),
        };
        let after = maybe(fields, "after")?;
        let mut place = place(&reading, kind, &name, into, after)?;
        // With neither word, a second effect goes right after the first, in line with it.
        let says_where = maybe(fields, "to")?.is_some() || after.is_some();
        if !says_where && role(kind) == Role::Effect {
            place = Place::After(source);
        }
        let add = CopyNode {
            node: source,
            place,
            box_name: names.free(track, "Notes box"),
            name,
        };
        let mut all = vec![source];
        all.extend(inside(song, source, Kind::Node));
        (add, from, has_more(song, &all), track)
    };
    let added = from_draft(draft, |draft| draft.copy_node(add))?;
    // What's in a box kept its names, and on one track no two nodes should have one.
    let within: Vec<Id> = inside(draft.records(), added.node, Kind::Node).collect();
    for node in within {
        let name = {
            let reading = draft.reading();
            let name = shown_name(reading.song, node);
            let is_taken = reading
                .names
                .can_call(Some(node), Some(track), &name)
                .is_err();
            is_taken.then(|| reading.names.free(track, &name))
        };
        if let Some(name) = name {
            from_draft(draft, |draft| {
                draft.step(Step::set(node, "name", name.as_str()))
            })?;
        }
    }
    let reading = draft.reading();
    let names = &reading.names;
    let new = match added.around {
        Some(around) => format!(
            "{} ({}) in a new Notes box, {},",
            names.name(added.node),
            added.node,
            names.with_id(around)
        ),
        None => format!("{},", names.with_id(added.node)),
    };
    let stays = match stays {
        true => format!(". Its connections, triggers and curves stay with {from}"),
        false => String::new(),
    };
    Ok(format!("Added {new} a copy of {from}{stays}"))
}

/// Whether this is a cable that only says in which order the sound goes. Those are joined up again when a node moves.
fn is_sound_order(records: &Records, kept: &Kept) -> bool {
    let Some(cable) = records
        .get(kept.id)
        .filter(|_| kept.id.kind() == Kind::Cable)
    else {
        return false;
    };
    let to = cable.get("to").and_then(Value::id);
    let into = cable.get("into").and_then(Value::text);
    let main = to.and_then(|to| info(records, to)?.inputs.first().copied());
    cable.get("amount").is_none() && into.is_some() && into == main
}

pub fn move_it(draft: &mut Making, fields: &Fields, node: Id) -> Result<String, Refusal> {
    only(fields, "move", &["move", "to", "after", "name"])?;
    let (place, name, was, mut had, leaves) = {
        let reading = draft.reading();
        let (song, names) = (reading.song, &reading.names);
        let was = names.name(node);
        let Some(kind) = info(song, node) else {
            return Err(Refusal::new(
                format!("{was} can't be moved"),
                "Remove it, and add it again where it should go",
            ));
        };
        if kind.id == MACRO {
            let wrong = "A macro isn't on a track, so it has no place to move to";
            return Err(Refusal::new(wrong, "Connect it to what it should move"));
        }
        let (to, after) = (maybe(fields, "to")?, maybe(fields, "after")?);
        let own = owner(song, node);
        let track = track_of(song, own).unwrap_or(own);
        if to.is_none() && after.is_none() {
            let fix = format!(
                "Use \"after\" with the name of what should come before it, or \"to\": \"{}\" to put it last",
                plain(&names.name(own))
            );
            return Err(Refusal::new(format!("Say where {was} goes"), fix));
        }
        let into = target(&reading, node, fields)?;
        let there = track_of(song, into).unwrap_or(into);
        let leaves = there != track;
        // The song refuses these too, but here it's known what they're called and what they'd be copied with.
        if leaves
            && (role(kind) == Role::Control || role(kind) == Role::Source && !kind.holds_nodes)
        {
            let wrong = format!(
                "{was} can't move to another track: only an effect or a whole Notes box can"
            );
            let fix = format!(
                "Copy it there with {{\"copy\": \"{}\", \"to\": \"{}\"}}, and remove this one",
                plain(&was),
                plain(&names.name(into))
            );
            return Err(Refusal::new(wrong, fix));
        }
        let name = match maybe(fields, "name")? {
            Some(name) => {
                names.can_call(Some(node), Some(there), name)?;
                Some(name.trim().to_string())
            }
            None => None,
        };
        let place = place(&reading, kind, &was, into, after)?;
        let lands = match place {
            Place::In(holder) => rack::on_the_track(song, holder),
            Place::After(after) => owner(song, after),
        };
        let own_name = shown_name(song, node);
        let is_own = song.value(node, "own").is_some();
        if leaves && !is_own && name.is_none() && names.free(there, &own_name) != own_name {
            let wrong = format!(
                "{} already has something called {own_name}",
                names.name(there)
            );
            let fix = format!(
                "Give this one another name there, such as \"name\": \"{}\"",
                names.free(there, &own_name)
            );
            return Err(Refusal::new(wrong, fix));
        }
        // Into a box or out of one, some of its cables may not work any more.
        let mut had = match lands != own {
            true => all_it_has(&reading, node),
            false => vec![],
        };
        match leaves {
            // All that has no place there is told, also of what's in it.
            true => {
                for inner in inside(song, node, Kind::Node) {
                    let its = all_it_has(&reading, inner).into_iter();
                    had.extend(its.map(|kept| kept.of(&shown_name(song, inner))));
                }
            }
            false => had.retain(|kept| !is_sound_order(song, kept)),
        }
        (place, name, was, had, leaves)
    };
    if place == Place::After(node) && name.is_none() {
        return Ok(format!("{was} is there already"));
    }
    let (before, cleared) = (draft.draft.steps().len(), draft.draft.cleared().len());
    let came = from_draft(draft, |draft| {
        stage::move_node(draft, node, place, name.as_deref())
    })?;
    let reading = draft.reading();
    if leaves {
        // Its sound cables on the old track are joined up, and nothing to tell.
        let cleared = &draft.draft.cleared()[cleared..];
        had.retain(|kept| cleared.iter().any(|one| one.id == kept.id));
    }
    let gone = lost(had, &draft.draft.steps()[before..], &reading);
    let mut says = match leaves {
        true => format!("Moved {was} to {}", reading.names.with_id(node)),
        false => format!("Moved {}", reading.names.with_id(node)),
    };
    if !gone.is_empty() {
        says.push_str(&format!(". It couldn't keep {}", few(&gone)));
    }
    says.push_str(&came_says(&reading, &came));
    Ok(says)
}

/// What's to be told of something that has come to another track.
pub(super) fn came_says(reading: &Reading, came: &CameAcross) -> String {
    let mut says = String::new();
    if !came.renamed.is_empty() {
        let renamed = came.renamed.iter();
        let renamed = renamed.map(|(id, was)| format!("{was} is {}", reading.names.name(*id)));
        let renamed: Vec<String> = renamed.collect();
        says.push_str(&format!(
            ". Those names were taken there: {}",
            few(&renamed)
        ));
    }
    if came.lower > 0.0 {
        says.push_str(&format!(
            ". Its sources are {} dB lower, so it comes in no louder than it was, or than a new one",
            came.lower
        ));
    }
    says
}

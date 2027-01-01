//! One entry of a list, a sampler's `samples` or a Notes box's `rows`, set by its id: `i12.pan`. Only what's named
//! changes, and the entry stays the same record. An id never means another entry, so what's gone is refused. A sample's
//! slices are entries too, and aren't set this way.
use super::step::words_of;
use super::with_reading;
use crate::about::{entries, few, info};
use crate::look::full::in_full;
use crate::look::page::fit_in;
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::plain;
use crate::{Call, Refusal};
use serde_json::Value as Json;
use song::{Fact, Id, Kind, Record, Records, Setting};
use std::collections::HashMap;

/// The most characters of the sampler or box, in a refusal.
const FOR_THE_LIST: usize = 2_700;

/// A name in `set` that has an entry's id in it: `i12.pan`, or `bass/i12.pan`.
pub struct Named<'a> {
    /// What's before the dot.
    whole: &'a str,
    id: Id,
    part: Option<&'a str>,
}

pub fn named(name: &str) -> Option<Named<'_>> {
    let name = name.trim();
    // The part comes after the last dot that a letter follows, as for every name.
    let mut dots = name.match_indices('.').map(|(n, _)| n).rev();
    let dot = dots.find(|n| name[n + 1..].starts_with(char::is_alphabetic));
    let (whole, part) = match dot {
        Some(dot) => (&name[..dot], Some(name[dot + 1..].trim())),
        None => (name, None),
    };
    let last = whole.rsplit('/').next().unwrap_or(whole);
    let id = plain(last).parse::<Id>().ok();
    let id = id.filter(|id| id.kind() == Kind::Entry)?;
    Some(Named { whole, id, part })
}

/// The entry and the value of it that a name means. `replaced` are those that earlier steps of this edit set whole.
pub fn find(
    reading: &Reading,
    name: &str,
    named: &Named,
    replaced: &HashMap<Id, String>,
) -> Result<Thing, Refusal> {
    let (song, names) = (reading.song, &reading.names);
    let Named { whole, id, part } = *named;
    if let Some(list) = replaced.get(&id) {
        return Err(both(list, id));
    }
    let found = names.find(whole);
    let Some(record) = song.get(id) else {
        // Something a person called that, as an id looks.
        if found.is_ok() {
            return names.find(name);
        }
        let wrong = format!("There's no {id} in the song");
        let fix = "`look` at the sampler or the box: each entry has its id there";
        return Err(Refusal::new(wrong, fix));
    };
    // It says what's wrong with what's before the `/`.
    if found?.id != id {
        return names.find(name);
    }
    let holder = record.owner().unwrap_or(Id::SONG);
    if holder.kind() == Kind::Sample {
        let sample = names.name(holder);
        let wrong = format!("{id} is a slice of {sample}, not an entry of a sampler or a box");
        let fix = format!(
            "Cut the sample again: {{\"set\": {{\"{}.slices\": \"8 equal\"}}}}",
            plain(&sample)
        );
        return Err(Refusal::new(wrong, fix));
    }
    let list = record.get("list").and_then(|list| list.text());
    let list = list.unwrap_or_default();
    let about = info(song, holder).and_then(|info| info.list(list));
    let Some(about) = about else {
        let wrong = format!("There's no {id} in a list");
        return Err(Refusal::new(wrong, "Leave it out"));
    };
    let of = format!("{}.{list}", names.name(holder));
    let all: Vec<String> = about.values.iter().map(|v| v.id.to_string()).collect();
    let has = format!("An entry has {}", few(&all));
    let Some(part) = part else {
        let wrong = format!("{id} is an entry of {of}: say which of its values");
        let first = all.first().cloned().unwrap_or_default();
        return Err(Refusal::new(wrong, format!("Use {id}.{first}. {has}")));
    };
    let wanted = plain(part).replace([' ', '-'], "_");
    let Some(value) = about.values.iter().find(|value| value.id == wanted) else {
        let wrong = format!("{id} is an entry of {of}, and has no \"{part}\"");
        return Err(Refusal::new(wrong, has));
    };
    Ok(Thing {
        id,
        part: Some(Of::Setting(value.id)),
    })
}

pub fn both(list: &str, id: Id) -> Refusal {
    let wrong = format!("This edit sets the whole of {list} and also one of its entries, {id}");
    Refusal::new(
        wrong,
        "Send the whole list, or only what changes in its entries",
    )
}

/// What one of an entry's values can be.
pub fn setting<'a>(song: &'a Records, id: Id, name: &str) -> Option<&'a Setting> {
    let record = song.get(id)?;
    let list = record.get("list")?.text()?;
    let list = info(song, record.owner()?)?.list(list)?;
    list.values.iter().find(|value| value.id == name)
}

/// `Bass/Sampler.samples 3`: where an entry is, as `look` numbers them.
pub fn place(reading: &Reading, id: Id) -> Option<String> {
    let record = reading.song.get(id)?;
    let list = record.get("list")?.text()?;
    let holder = record.owner()?;
    let all = entries(reading.song, holder, list);
    let n = all.iter().position(|one| *one == id)?;
    Some(format!("{}.{list} {}", reading.names.name(holder), n + 1))
}

/// Refuses an entry that was there and isn't any more, such as after someone set the whole list, with the sampler or box as
/// it is now. It then counts as seen. It's asked before the steps are read, because only the song itself has its history.
pub fn gone(call: &mut Call, steps: &[Json]) -> Result<(), Refusal> {
    for (n, step) in steps.iter().enumerate() {
        let set = words_of(step).filter(|(word, _)| *word == "set");
        let set = set.and_then(|(_, fields)| fields.get("set")?.as_object());
        for name in set.into_iter().flat_map(|set| set.keys()) {
            let Some(Named { id, .. }) = named(name) else {
                continue;
            };
            let song = call.dawai.stage().song();
            if song.records().get(id).is_some() {
                continue;
            }
            let facts = song.since(0).rev().flat_map(|change| &change.facts);
            let was: Option<(Id, String)> = facts
                .filter_map(|fact| match fact {
                    Fact::Gone(gone, record) if *gone == id => Some(record),
                    _ => None,
                })
                .find_map(|record: &Record| {
                    let list = record.get("list")?.text()?.to_string();
                    Some((record.owner()?, list))
                });
            // Its sampler or box can be gone too.
            let Some((holder, list)) = was.filter(|(holder, _)| {
                holder.kind() == Kind::Node && song.records().get(*holder).is_some()
            }) else {
                continue;
            };
            let (of, things, shown) = with_reading(call, |reading| {
                let of = format!("{}.{list}", reading.names.name(holder));
                let thing = Thing {
                    id: holder,
                    part: None,
                };
                let blocks = in_full(reading, thing, None).unwrap_or_default();
                let (things, shown) = fit_in(&blocks, FOR_THE_LIST);
                (of, things, shown)
            });
            if let Some(mut seen) = call.dawai.take_seen(call.by) {
                seen.has_shown(call.dawai.stage().song(), shown);
                call.dawai.keep_seen(call.by, seen);
            }
            let step = match steps.len() {
                1 => String::new(),
                _ => format!("Step {}: ", n + 1),
            };
            let wrong = format!(
                "{step}There's no entry {id} in {of} any more: it was taken out, or the whole list was set again. How it is \
                 now:\n{things}"
            );
            return Err(Refusal::new(wrong, "Use the id an entry has now"));
        }
    }
    Ok(())
}

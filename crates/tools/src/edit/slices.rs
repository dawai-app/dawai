//! Cuts a sample into slices: into equal parts, at places an agent gives, or at its hits. A slice that's still at the same place stays,
//! with whatever plays it.
use super::hits::{Places, Wanted};
use super::step::Fields;
use super::{Making, from_draft, values};
use crate::Refusal;
use crate::about::{counted, entries, few, info, slices};
use crate::cuts::{Measure, rounded};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use crate::places::plain;
use serde_json::Value as Json;
use song::{Hold, Id, Kind, Record, Value};
use std::collections::BTreeSet;

/// The most slices an edit can cut a sample into.
pub(super) const MOST: usize = 64;
pub const WAYS: &str =
    "equal parts such as \"8 equal\", or a list of places such as [0, 0.75, 1.5]";

/// What a cut did.
pub struct Cut {
    sample: Id,
    /// What was clear at once.
    says: Vec<String>,
    /// Settings that played a slice that's gone.
    emptied: Vec<(Id, String)>,
    /// Lists that had every slice on a note of its own, before a cut that made others.
    had_all: Vec<HadAll>,
}

/// A list that had every slice of the sample, one note each, going up.
struct HadAll {
    node: Id,
    list: String,
    from: String,
    /// The lines the cut left. If there are others by the end of the edit, a later step has set the list.
    left: Vec<Id>,
}

/// What an agent asked for.
enum How {
    Equal(Vec<i64>),
    Places(Vec<i64>),
    Hits(Places),
}

pub fn is_hits(to: &Json) -> bool {
    to.as_str().is_some_and(|to| plain(to) == "hits")
}

/// What has to be known of a sample to find its hits.
pub fn wanted(reading: &Reading, sample: Id, step: usize) -> Wanted {
    let field = |field| reading.song.value(sample, field);
    let whole = |name| field(name).and_then(|value| value.whole()).unwrap_or(1);
    let file = field("file");
    Wanted {
        step,
        sample,
        name: reading.names.name(sample),
        file: file
            .as_ref()
            .and_then(Value::text)
            .unwrap_or_default()
            .into(),
        seconds: whole("frames") as f64 / whole("rate").max(1) as f64,
    }
}

pub fn set(draft: &mut Making, sample: Id, to: &Json) -> Result<Cut, Refusal> {
    let (how, before) = {
        let reading = draft.reading();
        let how = match is_hits(to) {
            true => at_hits(draft, &reading, sample)?,
            false => read(&reading, sample, to)?,
        };
        (how, slices(reading.song, sample))
    };
    let (How::Equal(places) | How::Places(places) | How::Hits(Places { frames: places, .. })) =
        &how;
    let (mut says, emptied) = lost(&draft.reading(), sample, places);
    let mut had_all = each_on_a_note(&draft.reading(), sample, &before);
    from_draft(draft, |draft| draft.cut(sample, places))?;
    draft.cut.insert(sample);

    let reading = draft.reading();
    let after = slices(reading.song, sample);
    says.splice(0..0, done(&reading, sample, &how, before.len()));
    if before == after {
        had_all.clear();
    }
    for one in &mut had_all {
        one.left = entries(reading.song, one.node, &one.list);
    }
    let mut both = before.iter().zip(&after);
    if let Some(n) = both.position(|(was, is)| was != is) {
        let name = reading.names.name(sample);
        says.push(format!(
            "Slices are numbered by where they start, so {name}/{} is another slice now. What played a slice still plays \
             the same one",
            n + 1
        ));
    }
    Ok(Cut {
        sample,
        says,
        emptied,
        had_all,
    })
}

/// The lists that have these slices and nothing else, each on one note, going up from the first.
fn each_on_a_note(reading: &Reading, sample: Id, slices: &[Id]) -> Vec<HadAll> {
    let song = reading.song;
    let mut lists: Vec<(Id, String)> = vec![];
    for line in slices
        .first()
        .into_iter()
        .flat_map(|slice| song.naming_of(*slice, Kind::Entry))
    {
        let of = song.get(line).and_then(|line| {
            let list = line.get("list")?.text()?.to_string();
            Some((line.owner()?, list))
        });
        if let Some(of) = of.filter(|of| !lists.contains(of)) {
            lists.push(of);
        }
    }
    let had = lists.into_iter().filter_map(|(node, list)| {
        let about = info(song, node)?.list(&list)?;
        let is = |line: Id, name: &str| {
            let setting = about.values.iter().find(|value| value.id == name)?;
            let is = song.value(line, &format!("set.{name}"));
            is.or(setting.start.clone())
        };
        let lines = entries(song, node, &list);
        // The line to send again says nothing else, so anything that's been changed would be lost.
        let is_as_sent = |line: &Id| {
            let others = about.values.iter();
            let mut others =
                others.filter(|value| !["sample", "lowest", "highest"].contains(&value.id));
            others.all(|value| {
                let sent = match value.id {
                    "follow" => value.read("off").ok(),
                    _ => value.start.clone(),
                };
                is(*line, value.id) == sent
            })
        };
        if !lines.iter().all(is_as_sent) {
            return None;
        }
        let mut lines: Vec<(i64, i64, Option<Value>)> = lines
            .into_iter()
            .map(|line| {
                let note = |name| is(line, name)?.whole();
                let low = note("lowest").unwrap_or(-1);
                (low, note("highest").unwrap_or(-1), is(line, "sample"))
            })
            .collect();
        lines.sort_by_key(|line| line.0);
        let first = lines.first()?.0;
        let is_each = lines.len() == slices.len()
            && lines
                .iter()
                .zip(slices)
                .enumerate()
                .all(|(n, (line, slice))| {
                    let note = first + n as i64;
                    line.0 == note && line.1 == note && line.2 == Some(Value::Id(*slice))
                });
        is_each.then(|| HadAll {
            node,
            list,
            from: reading.names.notes.write(first),
            left: vec![],
        })
    });
    had.filter(|_| reading.song.get(sample).is_some()).collect()
}

fn read(reading: &Reading, sample: Id, to: &Json) -> Result<How, Refusal> {
    let name = reading.names.name(sample);
    let measure = Measure::of(reading.song, sample);
    let text = match to {
        Json::Array(all) => return places(reading, sample, all).map(How::Places),
        Json::String(text) => text.clone(),
        other => other.to_string(),
    };
    let words = plain(&text);
    let parts = words.strip_suffix("equal").map(str::trim);
    let parts = parts.and_then(|parts| parts.parse().ok());
    match parts.filter(|parts| (2..=MOST as i64).contains(parts)) {
        Some(parts) => Ok(How::Equal(measure.equal(parts))),
        None => Err(Refusal::new(
            format!("\"{text}\" can't be {name}.slices"),
            format!("Use \"hits\", 2 to {MOST} {WAYS}"),
        )),
    }
}

/// They've been found by now, or this step would have waited.
fn at_hits(draft: &Making, reading: &Reading, sample: Id) -> Result<How, Refusal> {
    let Wanted { name, file, .. } = wanted(reading, sample, 0);
    let frames = reading.song.value(sample, "frames");
    let frames = frames.and_then(|frames| frames.whole()).unwrap_or(1);
    let places = draft.places(&file, frames.max(1), MOST);
    places.map(How::Hits).ok_or_else(|| {
        let wrong = format!("The hits of {name} aren't known");
        Refusal::new(wrong, "Try again")
    })
}

/// The frames that these places mean. A number that's the same as `look` shows for a cut is that cut, to the frame, or
/// sending back what was shown would move every one of them a little.
fn places(reading: &Reading, sample: Id, all: &[Json]) -> Result<Vec<i64>, Refusal> {
    let name = reading.names.name(sample);
    let measure = Measure::of(reading.song, sample);
    let at = |id: &Id| reading.song.value(*id, "set.at")?.whole();
    let old: Vec<i64> = slices(reading.song, sample).iter().filter_map(at).collect();
    let mut frames = BTreeSet::new();
    for place in all {
        let Some(x) = place.as_f64().filter(|x| *x >= 0.0) else {
            let text = place.as_str().map_or(place.to_string(), str::to_string);
            let fix = format!(
                "Use {} from its start, as plain numbers, such as [0, 0.75, 1.5]",
                measure.unit()
            );
            return Err(Refusal::new(
                format!("\"{text}\" isn't a place in {name}"),
                fix,
            ));
        };
        let same: Vec<i64> = old
            .iter()
            .copied()
            .filter(|at| measure.shown(*at) == x)
            .collect();
        if !same.is_empty() {
            frames.extend(same);
        } else if x < measure.long {
            frames.insert(measure.frame(x));
        } else {
            let long = measure.written(rounded(measure.long));
            return Err(Refusal::new(
                format!("{name} is {long} long, so no slice can start at {x}"),
                format!("Use places from 0 to just under {long}"),
            ));
        }
    }
    if frames.len() > MOST {
        let wrong = format!(
            "That's {} places, and a sample can have {MOST} slices at most",
            frames.len()
        );
        return Err(Refusal::new(wrong, "Use fewer"));
    }
    Ok(frames.into_iter().collect())
}

/// `Break has 4 slices: Break/1 to Break/4. They start at 0, 0.75, 1.5 and 2 beats`
fn done(reading: &Reading, sample: Id, how: &How, had: usize) -> Vec<String> {
    let name = reading.names.name(sample);
    let measure = Measure::of(reading.song, sample);
    let numbers = |n: usize| match n {
        1 => format!("{name}/1"),
        n => format!("{name}/1 to {name}/{n}"),
    };
    let mut says = match how {
        How::Equal(places) => {
            let each = rounded(measure.long / places.len() as f64);
            vec![format!(
                "{name} has {}, {} each: {}",
                counted(places.len(), "slice"),
                measure.written(each),
                numbers(places.len())
            )]
        }
        How::Places(places) => {
            let shown: Vec<f64> = places.iter().map(|at| measure.shown(*at)).collect();
            let Some(first) = shown.first() else {
                return vec![match had {
                    0 => format!("{name} isn't cut into slices"),
                    had => format!("{name} isn't cut into slices now. It had {had}"),
                }];
            };
            let start = starts(&measure, &shown);
            let count = counted(shown.len(), "slice");
            let mut says = vec![format!(
                "{name} has {count}: {}. {start}",
                numbers(shown.len())
            )];
            if *first > 0.0 {
                let before = measure.written(*first);
                says.push(format!("What's before {before} is in no slice"));
            }
            says
        }
        How::Hits(Places {
            frames,
            has_start,
            all,
        }) => {
            let count = counted(frames.len(), "slice");
            let used = frames.len() - usize::from(*has_start);
            let each = match (has_start, used) {
                (false, 1) => "at its hit".into(),
                (false, _) => "one at each hit".into(),
                (true, 1) => "what's before the hit, and one at the hit".into(),
                (true, n) => format!("what's before the first hit, and one at each of {n} hits"),
            };
            let joint = if *has_start { ": " } else { ", " };
            let shown: Vec<f64> = frames.iter().map(|at| measure.shown(*at)).collect();
            let mut says = vec![format!(
                "{name} has {count}{joint}{each}: {}. {}",
                numbers(frames.len()),
                starts(&measure, &shown)
            )];
            if *all > used {
                let why = match has_start {
                    true => format!(", because a sample can have {MOST} slices at most"),
                    false => String::new(),
                };
                says.push(format!(
                    "There are {all} hits. The {used} strongest are used{why}"
                ));
            }
            says
        }
    };
    let (How::Equal(places) | How::Places(places) | How::Hits(Places { frames: places, .. })) = how;
    // So that an agent finds it when it has slices to choose from.
    if places.len() >= 2 {
        let name = serde_json::json!(name);
        says.push(format!(
            r#"hear with "what": [{name}] says how loud and how bright each one is"#
        ));
    }
    says
}

/// `They start at 0, 0.75, 1.5 and 2 beats`
fn starts(measure: &Measure, shown: &[f64]) -> String {
    match shown {
        [one] => format!("It starts at {}", measure.written(*one)),
        [some @ .., last] => {
            let some: Vec<String> = some.iter().map(f64::to_string).collect();
            let last = format!("{last} {}", measure.unit());
            format!("They start at {} and {last}", some.join(", "))
        }
        [] => String::new(),
    }
}

/// What plays the slices that are at none of these places: a line for each list that loses some of its own, and the
/// settings that will be empty.
fn lost(reading: &Reading, sample: Id, places: &[i64]) -> (Vec<String>, Vec<(Id, String)>) {
    let song = reading.song;
    let goes = |slice: &Id| {
        let at = song.value(*slice, "set.at").and_then(|at| at.whole());
        at.is_none_or(|at| !places.contains(&at))
    };
    let (mut lists, mut emptied): (Vec<((Id, String), Vec<Id>)>, _) = (vec![], vec![]);
    for slice in slices(song, sample).into_iter().filter(goes) {
        for line in song.naming_of(slice, Kind::Entry) {
            let of = song.get(line).and_then(|line| {
                let list = line.get("list")?.text()?.to_string();
                Some((line.owner()?, list))
            });
            let Some(of) = of else { continue };
            match lists.iter_mut().find(|(list, _)| *list == of) {
                Some((_, lines)) => lines.push(line),
                None => lists.push((of, vec![line])),
            }
        }
        for node in song.naming_of(slice, Kind::Node) {
            let fields = song.get(node).into_iter().flat_map(Record::fields);
            let plays = fields.filter(|(_, value)| **value == Value::Id(slice));
            emptied.extend(plays.map(|(field, _)| (node, field.to_string())));
        }
    }
    let says = lists.into_iter().map(|((node, list), lines)| {
        let on = lines
            .iter()
            .filter_map(|line| plays_on(reading, node, &list, *line));
        let on: Vec<String> = on.collect();
        let name = reading.names.name(node);
        let (lost, ones) = match lines.len() {
            1 => (
                format!("{name} lost 1 entry of its {list}, because its slice is gone"),
                "the one",
            ),
            n => (
                format!("{name} lost {n} entries of its {list}, because their slices are gone"),
                "the ones",
            ),
        };
        match on.is_empty() {
            true => lost,
            false => format!("{lost}: {ones} on {}", few(&on)),
        }
    });
    (says.collect(), emptied)
}

/// `D2`, or `C2 to C3`: the notes a line of a sampler is for.
fn plays_on(reading: &Reading, node: Id, list: &str, line: Id) -> Option<String> {
    let list = info(reading.song, node)?.list(list)?;
    let note = |name: &str| {
        let setting = list.values.iter().find(|value| value.id == name)?;
        let is = reading.song.value(line, &format!("set.{name}"));
        let is = is.or(setting.start.clone())?;
        Some(reading.value(Some(setting), Some(&is)))
    };
    let (low, high) = (note("lowest")?, note("highest")?);
    Some(match low == high {
        true => low,
        false => format!("{low} to {high}"),
    })
}

/// Refuses a name of one of these samples' slices beside the cut itself: nobody could tell whether it's one from before the
/// cut or after it.
pub fn not_used_too(reading: &Reading, cut: &[Id], thing: Thing, to: &Json) -> Result<(), Refusal> {
    if cut.is_empty() {
        return Ok(());
    }
    let info = info(reading.song, thing.id);
    let is_recording = |hold: Hold| hold == Hold::Recording;
    let named: Vec<&str> = match thing.part {
        Some(Of::Setting(name)) => {
            let setting = values::setting(reading, thing.id, name);
            let setting = setting.filter(|s| is_recording(s.holds));
            setting.and_then(|_| to.as_str()).into_iter().collect()
        }
        Some(Of::List(name)) => {
            let list = info.and_then(|info| info.list(name));
            let values = list.into_iter().flat_map(|list| &list.values);
            let values: Vec<&str> = values
                .filter(|value| is_recording(value.holds))
                .map(|value| value.id)
                .collect();
            let lines = to.as_array().into_iter().flatten();
            let fields = lines.filter_map(Json::as_object).flat_map(Fields::iter);
            fields
                .filter(|(name, _)| values.contains(&plain(name).as_str()))
                .filter_map(|(_, to)| to.as_str())
                .collect()
        }
        _ => vec![],
    };
    // A line with `slices` uses all of a sample's.
    let lines = matches!(thing.part, Some(Of::List(_)))
        .then(|| to.as_array())
        .flatten();
    let lines = lines.into_iter().flatten().filter_map(Json::as_object);
    for (_, text) in lines
        .flat_map(Fields::iter)
        .filter(|(name, _)| plain(name) == "slices")
    {
        let found = text.as_str().and_then(|name| reading.names.find(name).ok());
        if let Some(sample) = found
            .map(|found| found.id)
            .filter(|sample| cut.contains(sample))
        {
            let name = reading.names.name(sample);
            return Err(Refusal::new(
                format!("This step cuts {name}, so it can't use its slices as well"),
                "Cut it in a step before this one",
            ));
        }
    }
    for text in named {
        // A slice goes by its number, or by its id.
        let (whole, number) = text.split_once('/').unwrap_or((text, ""));
        let Ok(found) = reading.names.find(whole) else {
            continue;
        };
        let owner = || reading.song.get(found.id).and_then(Record::owner);
        let (sample, called) = match number.is_empty() {
            false => (Some(found.id), None),
            true => (
                owner().filter(|_| reading.song.is_slice(found.id)),
                Some(text),
            ),
        };
        if let Some(sample) = sample.filter(|sample| cut.contains(sample)) {
            let name = reading.names.name(sample);
            let slice = called.map_or_else(|| format!("{name}/{}", number.trim()), str::to_string);
            return Err(Refusal::new(
                format!("This step cuts {name}, so it can't use {slice} as well"),
                "Cut it in a step before this one",
            ));
        }
    }
    Ok(())
}

impl Cut {
    /// For the reply, in the song as the whole edit leaves it: a later step can have used the new slices already.
    pub fn lines(&self, reading: &Reading) -> Vec<String> {
        let song = reading.song;
        if song.get(self.sample).is_none() {
            return vec![];
        }
        let mut lines = self.says.clone();
        for (node, field) in &self.emptied {
            if song.get(*node).is_some() && song.value(*node, field).is_none() {
                let name = reading.names.name(*node);
                lines.push(format!("{name} has no sample now, so it makes no sound"));
            }
        }
        let name = plain(&reading.names.name(self.sample));
        let slices = slices(song, self.sample);
        // With none left the line would be refused.
        for one in self.had_all.iter().filter(|_| !slices.is_empty()) {
            if song.get(one.node).is_some() && entries(song, one.node, &one.list) == one.left {
                let node = reading.names.name(one.node);
                lines.push(format!(
                    "{node} had every slice on a note of its own, from {}. To have that again: {{\"set\": {{\"{}.{}\": \
                     [{{\"slices\": \"{name}\", \"from\": \"{}\"}}]}}}}",
                    one.from,
                    plain(&node),
                    one.list,
                    one.from
                ));
            }
        }
        let is_played = |slice: &Id| {
            let mut by = [Kind::Entry, Kind::Node].into_iter();
            by.any(|kind| song.naming_of(*slice, kind).next().is_some())
        };
        if !slices.is_empty() && !slices.iter().any(is_played) {
            lines.push(format!(
                "Nothing plays them yet. In a sampler, this gives each its own note: \"samples\": [{{\"slices\": \
                 \"{name}\", \"from\": \"C2\"}}]"
            ));
        }
        lines
    }
}

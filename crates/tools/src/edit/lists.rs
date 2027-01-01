//! Sets a whole list of a node: the rows of a Notes box, or the samples of a sampler.
use super::step::Fields;
use super::{Making, from_draft};
use crate::Refusal;
use crate::about::{entries, few, in_order, info, slices};
use crate::look::values::Reading;
use crate::places::plain;
use serde_json::Value as Json;
use song::{Hold, Id, Kind, List, Record, Setting, Step, Value};

/// The most lines one list can get in an edit.
const MOST: usize = 128;

/// How many lines it had and has. The same number twice, with `same`, if it was just like that.
pub struct Done {
    pub was: usize,
    pub is: usize,
    pub same: bool,
    /// Which slices went on which notes, for each line that asked for all of a sample's.
    on_notes: Vec<String>,
}

/// What an agent can write for this list.
fn example(list: &List) -> &'static str {
    let holds = |wanted: Hold| list.values.iter().any(|value| value.holds == wanted);
    match holds(Hold::Recording) {
        true => {
            "[{\"sample\": \"break/3\", \"lowest\": \"C2\", \"highest\": \"C2\", \"follow\": \"off\"}]"
        }
        false => "[{\"name\": \"low\", \"note\": \"C2\"}]",
    }
}

/// A `set` that changes one entry of this list.
fn one_entry(list: &List) -> &'static str {
    match list
        .values
        .iter()
        .any(|value| value.holds == Hold::Recording)
    {
        true => "{\"set\": {\"i12.pan\": \"-20\"}}",
        false => "{\"set\": {\"i12.note\": \"D2\"}}",
    }
}

type Line = Vec<(&'static str, Value)>;

pub fn set(draft: &mut Making, node: Id, list: &str, to: &Json) -> Result<Done, Refusal> {
    let (old, new, same, on_notes, name) = {
        let reading = draft.reading();
        let song = reading.song;
        let name = format!("{}.{list}", reading.names.name(node));
        let about = info(song, node).and_then(|info| info.list(list));
        let Some(about) = about else {
            return Err(Refusal::new(format!("There's no {name}"), "Leave it out"));
        };
        let use_this = || format!("Use {}", example(about));
        let Some(all) = to.as_array() else {
            let one = one_entry(about);
            return Err(Refusal::new(
                format!("{name} is a list, set whole"),
                format!(
                    "{}. To change one entry, set it by the id `look` shows: {one}",
                    use_this()
                ),
            ));
        };
        if all.len() > MOST {
            let wrong = format!("That's {} entries for {name}", all.len());
            return Err(Refusal::new(wrong, format!("Send {MOST} at most")));
        }
        let mut new: Vec<Line> = vec![];
        let mut on_notes = vec![];
        let has_recordings = about
            .values
            .iter()
            .any(|value| value.holds == Hold::Recording);
        for (n, line) in all.iter().enumerate() {
            let of = format!("Entry {} of {name}", n + 1);
            let Some(line) = line.as_object() else {
                let wrong = format!("{of} isn't written as {{…}}");
                return Err(Refusal::new(wrong, use_this()));
            };
            let slices = line.iter().find(|(name, _)| plain(name) == "slices");
            match slices.filter(|(_, to)| has_recordings && !to.is_null()) {
                Some((_, sample)) => {
                    let (lines, says) = each_slice(&reading, about, &of, line, sample)?;
                    new.extend(lines);
                    on_notes.push(says);
                }
                None => new.push(read(&reading, about, &of, line)?),
            }
        }
        if new.len() > MOST {
            let wrong = format!("That's {} entries for {name}", new.len());
            return Err(Refusal::new(wrong, format!("Send {MOST} at most")));
        }
        let old = entries(song, node, list);
        let is = |id: &Id| song.get(*id);
        let same = old.len() == new.len()
            && old.iter().zip(&new).all(|(old, new)| {
                about.values.iter().all(|value| {
                    let is = is(old).and_then(|line| of(line, value));
                    let new = new.iter().find(|(name, _)| *name == value.id);
                    let new = new.map(|(_, to)| to).or(value.start.as_ref());
                    is == new
                })
            });
        (old, new, same, on_notes, name)
    };
    if let Some(id) = old.iter().find(|id| draft.entries_set.contains(id)) {
        return Err(super::entries::both(&name, *id));
    }
    draft
        .replaced
        .extend(old.iter().map(|id| (*id, name.clone())));
    let done = Done {
        was: old.len(),
        is: new.len(),
        same,
        on_notes,
    };
    if same {
        return Ok(done);
    }
    from_draft(draft, |draft| {
        old.iter()
            .try_for_each(|id| draft.step(Step::Remove(*id)))?;
        for (n, line) in new.into_iter().enumerate() {
            let id = draft.new_id(Kind::Entry);
            let place: [(String, Value); 3] = [
                ("in".into(), node.into()),
                ("list".into(), list.into()),
                ("order".into(), (n as f64 + 1.0).into()),
            ];
            let values = line.into_iter();
            let values = values.map(|(name, to)| (format!("set.{name}"), to));
            draft.step(Step::make(id, place.into_iter().chain(values)))?;
        }
        Ok(())
    })?;
    Ok(done)
}

/// `{"slices": "chop", "from": "C2"}`: a line for each slice of the sample, on a note of its own, going up. Also gives
/// what to say of it.
fn each_slice(
    reading: &Reading,
    about: &List,
    of: &str,
    line: &Fields,
    sample: &Json,
) -> Result<(Vec<Line>, String), Refusal> {
    let mut rest = Fields::new();
    let mut from = None;
    for (name, to) in line.iter().filter(|(_, to)| !to.is_null()) {
        match plain(name).as_str() {
            "slices" => {}
            "from" => from = Some(to),
            taken @ ("sample" | "lowest" | "highest") => {
                let wrong = format!("A line with \"slices\" can't have \"{taken}\" too");
                let fix = "Each slice gets a note of its own, from \"from\" up";
                return Err(Refusal::new(wrong, fix));
            }
            _ => {
                rest.insert(name.clone(), to.clone());
            }
        }
    }
    let called = sample.as_str().map_or(sample.to_string(), str::to_string);
    let id = recording(reading, &called)?;
    let name = reading.names.name(id);
    let all = slices(reading.song, id);
    if all.is_empty() {
        let wrong = format!("{name} isn't cut into slices");
        let fix = format!(
            "Cut it first: {{\"set\": {{\"{}.slices\": \"8 equal\"}}}}",
            plain(&name)
        );
        return Err(Refusal::new(wrong, fix));
    }
    let Some(from) = from else {
        let wrong = "\"slices\" needs \"from\": the note for the first one";
        let fix = format!("Use {{\"slices\": \"{}\", \"from\": \"C2\"}}", plain(&name));
        return Err(Refusal::new(wrong, fix));
    };
    let value = |wanted: &str| about.values.iter().find(|value| value.id == wanted);
    let (Some(lowest), Some(highest)) = (value("lowest"), value("highest")) else {
        return Err(Refusal::new(
            "This list has no notes",
            "Leave \"slices\" out",
        ));
    };
    let text = from.as_str().map_or(from.to_string(), str::to_string);
    let first = lowest.read(&text).map_err(|fix| {
        let wrong = format!("\"{text}\" can't be \"from\" in {}", small(of));
        Refusal::new(wrong, fix)
    })?;
    // A note is kept as a whole number.
    let first = first.whole().unwrap_or_default();
    let top = match highest.holds {
        Hold::Number { high, .. } => high as i64,
        _ => 127,
    };
    let write = |note: i64| reading.names.notes.write(note);
    let count = all.len() as i64;
    if first + count - 1 > top {
        let left = match top - first + 1 {
            1 => "is only 1 note".into(),
            left => format!("are only {left} notes"),
        };
        let wrong = format!(
            "{name} has {count} slices, and from {} there {left}",
            write(first)
        );
        let fix = format!("Use \"from\": \"{}\" or lower", write(top - count + 1));
        return Err(Refusal::new(wrong, fix));
    }
    // Whatever else the line says counts for each of them.
    if !rest.keys().any(|name| plain(name) == "follow") && value("follow").is_some() {
        rest.insert("follow".into(), "off".into());
    }
    let others = read(reading, about, of, &rest)?;
    let mut lines = vec![];
    for (n, slice) in all.iter().enumerate() {
        let note = write(first + n as i64);
        let mut new: Line = vec![("sample", (*slice).into())];
        for setting in [lowest, highest] {
            let is = setting
                .read(&note)
                .map_err(|fix| Refusal::new(format!("\"{note}\" isn't a note here"), fix))?;
            new.push((setting.id, is));
        }
        new.extend(others.iter().cloned());
        lines.push(new);
    }
    let says = match count {
        1 => format!("{name}/1 is on {}", write(first)),
        n => format!(
            "{name}/1 to {name}/{n} are on {} to {}, one note each",
            write(first),
            write(first + n - 1)
        ),
    };
    Ok((lines, says))
}

/// What a line has for one of its values, or what that starts as.
fn of<'a>(line: &'a Record, value: &'a Setting) -> Option<&'a Value> {
    let is = line.get(&format!("set.{}", value.id));
    is.or(value.start.as_ref())
}

fn read(reading: &Reading, about: &List, of: &str, line: &Fields) -> Result<Line, Refusal> {
    let mut read: Line = vec![];
    for (name, to) in line.iter().filter(|(_, to)| !to.is_null()) {
        let wanted = plain(name).replace([' ', '-'], "_");
        let Some(value) = about.values.iter().find(|value| value.id == wanted) else {
            let has: Vec<String> = about.values.iter().map(|v| v.id.to_string()).collect();
            let wrong = format!("{of} has no \"{name}\"");
            return Err(Refusal::new(wrong, format!("An entry has {}", few(&has))));
        };
        let text = match to {
            Json::String(text) => text.clone(),
            Json::Number(x) => x.to_string(),
            Json::Bool(on) => if *on { "on" } else { "off" }.into(),
            _ => {
                let wrong = format!("\"{name}\" in {} takes one value", small(of));
                return Err(Refusal::new(wrong, format!("Use {}", example(about))));
            }
        };
        let to = match value.holds {
            Hold::Recording => recording(reading, &text)?.into(),
            _ => value.read(&text).map_err(|fix| {
                Refusal::new(
                    format!("\"{text}\" can't be \"{name}\" in {}", small(of)),
                    fix,
                )
            })?,
        };
        read.push((value.id, to));
    }
    Ok(read)
}

fn small(of: &str) -> String {
    of.replacen("Entry", "entry", 1)
}

/// The sample or slice that a name means.
pub fn recording(reading: &Reading, text: &str) -> Result<Id, Refusal> {
    let (song, names) = (reading.song, &reading.names);
    let samples: Vec<Id> = song.of(Kind::Sample).map(|(id, _)| id).collect();
    let whole = text.split('/').next().unwrap_or(text).trim();
    let found = names.find(whole).ok().map(|thing| thing.id);
    if found.is_none_or(|id| id.kind() != Kind::Sample && !song.is_slice(id)) {
        let wrong = format!("There's no sample called \"{whole}\"");
        let all: Vec<String> = samples.iter().map(|id| names.name(*id)).collect();
        let fix = match all.len() {
            0 => {
                let mut tracks = in_order(song, Kind::Track).into_iter();
                let track = tracks.find(|id| *id != Id::MAIN);
                let track = track.map_or("drums".into(), |id| plain(&names.name(id)));
                let fix = format!(
                    "Record one from the song: {{\"add\": \"sample\", \"name\": \"Chop\", \"render\": [\"{track}\"], \"bars\": \"1-2\"}}"
                );
                return Err(Refusal::new("The song has no samples", fix));
            }
            1 => format!("The only sample is {}", all[0]),
            _ => format!("The samples are {}", few(&all)),
        };
        return Err(Refusal::new(wrong, fix));
    }
    Ok(names.find(text)?.id)
}

/// `Hits.rows has 2 entries now. It had none`
pub fn line(name: &str, done: &Done) -> String {
    let mut all = vec![how_many(name, done)];
    all.extend(done.on_notes.iter().cloned());
    all.join(". ")
}

fn how_many(name: &str, done: &Done) -> String {
    let entries = |n| match n {
        1 => "1 entry".into(),
        n => format!("{n} entries"),
    };
    match done.same {
        true => format!("{name} was like that already"),
        false => format!(
            "{name} has {} now. It had {}",
            match done.is {
                0 => "no entries".into(),
                n => entries(n),
            },
            match done.was {
                0 => "none".into(),
                n => entries(n),
            }
        ),
    }
}

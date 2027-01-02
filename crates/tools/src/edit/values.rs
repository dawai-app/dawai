//! One value of anything that has one: from what an agent writes to what the song keeps, and back.
use super::lists::recording;
use crate::Refusal;
use crate::about::time_in;
use crate::look::values::Reading;
use crate::look::written;
use crate::names::{Of, Thing};
use crate::places::{Bars, plain};
use serde_json::Value as Json;
use song::{Hold, Id, Kind, Setting, Value, read_note_name};
use time::Ticks;

/// The word that empties something.
const NONE: &str = "none";

/// The fields of the song this sets, and what to. No value empties one.
pub type Fields = Vec<(String, Option<Value>)>;

/// What someone wrote for this thing, as the song keeps it.
pub fn read(reading: &Reading, thing: Thing, to: &Json) -> Result<Fields, Refusal> {
    let Thing { id, part } = thing;
    let text = text_of(to).ok_or_else(|| one_value(&name(reading, thing)))?;
    let names = &reading.names;
    match part {
        Some(Of::Setting(setting)) => of_setting(reading, id, setting, &text),
        Some(Of::Field(field)) => of_field(reading, id, field, &text),
        Some(Of::Signature) => signature(id.kind(), &text).ok_or_else(|| not_a_signature(&text)),
        // Whoever calls this sets those whole, in `lists` and `slices`.
        Some(Of::List(_)) => Err(cant_be(reading, thing, &text, "It's a list, set whole")),
        None => match names.knob(id) {
            Some(knob) => of_setting(reading, id, knob, &text),
            None => {
                let name = names.name(id);
                let wrong = format!("\"{name}\" is a whole {}, not one value", id.kind());
                let all: Vec<String> = names.all_of(id).into_iter().map(str::to_string).collect();
                let fix = match all.first() {
                    Some(first) => {
                        format!(
                            "Say which, such as {name}.{first}. It has {}",
                            all.join(", ")
                        )
                    }
                    None => "Set something else".into(),
                };
                Err(Refusal::new(wrong, fix))
            }
        },
    }
}

/// One value, however it was sent.
pub fn text_of(json: &Json) -> Option<String> {
    match json {
        Json::String(text) => Some(text.clone()),
        Json::Number(x) => Some(x.to_string()),
        Json::Bool(on) => Some(if *on { "on" } else { "off" }.into()),
        _ => None,
    }
}

pub fn one_value(name: &str) -> Refusal {
    let fix = "Use text or a number, such as \"400 Hz\" or -6";
    Refusal::new(format!("{name} takes one value"), fix)
}

fn cant_be(reading: &Reading, thing: Thing, text: &str, fix: &str) -> Refusal {
    let name = name(reading, thing);
    Refusal::new(format!("\"{text}\" can't be {name}"), fix)
}

/// A node's, or one of the values of an entry in one of its lists.
pub(super) fn setting<'a>(reading: &Reading<'a>, node: Id, name: &str) -> Option<&'a Setting> {
    if node.kind() == Kind::Entry {
        return super::entries::setting(reading.song, node, name);
    }
    crate::about::info(reading.song, node).and_then(|info| info.setting(name))
}

fn of_setting(
    reading: &Reading,
    node: Id,
    name: &'static str,
    text: &str,
) -> Result<Fields, Refusal> {
    let thing = Thing {
        id: node,
        part: Some(Of::Setting(name)),
    };
    let field = format!("set.{name}");
    let Some(setting) = setting(reading, node, name) else {
        return Err(cant_be(
            reading,
            thing,
            text,
            "This node has no such setting",
        ));
    };
    if setting.holds == Hold::Recording {
        if plain(text) == NONE {
            return Ok(vec![(field, None)]);
        }
        let id = recording(reading, text)?;
        return Ok(vec![(field, Some(id.into()))]);
    }
    let value = setting.read(text);
    let value = value.map_err(|fix| cant_be(reading, thing, text, &fix))?;
    Ok(vec![(field, Some(value))])
}

/// Fields that dawai fills in, and those that say what a thing is or where it belongs.
fn is_fixed(id: Id, field: &str) -> bool {
    match id.kind() {
        Kind::Song | Kind::Tempo | Kind::Signature | Kind::Section => false,
        Kind::Track | Kind::Row => false,
        Kind::Clip | Kind::Note => field == "in",
        Kind::Node => !["name", "on", "x", "y", "pinned"].contains(&field),
        Kind::Rack => !["name", "on"].contains(&field),
        Kind::Sample => !["name", "source", "root", "beats"].contains(&field),
        Kind::Player => !["name", "code"].contains(&field),
        _ => true,
    }
}

fn of_field(reading: &Reading, id: Id, field: &'static str, text: &str) -> Result<Fields, Refusal> {
    let thing = Thing {
        id,
        part: Some(Of::Field(field)),
    };
    let info = id.kind().info().field(field);
    let Some(info) = info.filter(|_| !is_fixed(id, field)) else {
        let wrong = format!("dawai can't set {} yet", name(reading, thing));
        return Err(Refusal::new(wrong, "Leave it out"));
    };
    if (id, field) == (Id::SONG, written::ABOUT) {
        return Ok(vec![(field.into(), written::read(text)?)]);
    }
    let cant = |fix: &str| cant_be(reading, thing, text, fix);
    let words = plain(text);
    if words == NONE && info.needed == song::Needed::May {
        return Ok(vec![(field.into(), None)]);
    }
    let number = |unit: &str| {
        let number = words.strip_suffix(unit).unwrap_or(&words).trim();
        number.parse::<f64>().ok().filter(|x| x.is_finite())
    };
    let between = |low: &dyn std::fmt::Display, high: &dyn std::fmt::Display| {
        cant(&format!("It can be from {low} to {high}"))
    };
    // Left out is the other way round: a macro that isn't pinned, and a rack that's on.
    if let Hold::Own | Hold::Off = info.holds {
        let kept = info.holds == Hold::Own;
        let value = match words.as_str() {
            "on" => Some(true),
            "off" => Some(false),
            _ => return Err(cant("It can be on or off")),
        };
        let value = value.filter(|on| *on == kept).map(Value::from);
        return Ok(vec![(field.into(), value)]);
    }
    let value = match info.holds {
        Hold::Time { from } => {
            let at = time(reading, id, field, text).map_err(|no| cant(&no.fix))?;
            if (id, field) == (Id::SONG, "end") && at.0 < from {
                let fix =
                    "It has to be after the song's start, such as 65|1. \"none\" takes it away";
                return Err(cant(fix));
            }
            at.into()
        }
        Hold::Whole { low, high } => {
            let read = words.parse().ok();
            // A note can say it either way.
            let read = read.or_else(|| read_note_name(text).filter(|_| field == "pitch"));
            let read: Option<i64> = read.filter(|n| (low..=high).contains(n));
            read.ok_or_else(|| between(&low, &high))?.into()
        }
        Hold::OneOf(all) => {
            let read = words.parse().ok().filter(|n| all.contains(n));
            read.ok_or_else(|| cant(&format!("It can be one of {all:?}")))?
                .into()
        }
        Hold::Number { low, high } => {
            let read = number(unit(field)).filter(|x| (low..=high).contains(x));
            read.ok_or_else(|| between(&low, &high))?.into()
        }
        Hold::Order => number("").ok_or_else(|| cant("It takes a number"))?.into(),
        Hold::Choice(all) => {
            let read = all.iter().find(|one| one.to_lowercase() == words);
            let fix = || cant(&format!("It can be {}", all.join(" or ")));
            (*read.ok_or_else(fix)?).into()
        }
        Hold::Switch => match words.as_str() {
            "on" => true.into(),
            "off" => false.into(),
            _ => return Err(cant("It can be on or off")),
        },
        Hold::Key => key(text).into(),
        Hold::Names(kinds) => {
            // A row and a section can share a name, and only one of them fits.
            let named = reading.names.find_one_of(text, kinds)?.id;
            if !kinds.contains(&named.kind()) {
                return Err(cant(&format!("Use the name of a {}", kinds[0])));
            }
            named.into()
        }
        _ if field == "name" => {
            can_be_called(reading, id, text)?;
            text.trim().into()
        }
        _ => text.into(),
    };
    Ok(vec![(field.into(), Some(value))])
}

/// What a plain number is in, for fields that have a unit.
fn unit(field: &str) -> &'static str {
    match field {
        "bpm" => "bpm",
        "aim" => "lufs",
        _ => "",
    }
}

/// `f# MINOR` as the song has it: `F# minor`. The song says what's wrong with any other.
fn key(text: &str) -> String {
    let words = plain(text);
    let mut letters = words.chars();
    let first = letters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

fn not_a_signature(text: &str) -> Refusal {
    let wrong = format!("\"{text}\" isn't a signature");
    let fix =
        "Write it as 4/4 or 7/8. The first can be 1 to 32, and the second 1, 2, 4, 8, 16 or 32";
    Refusal::new(wrong, fix)
}

/// A clip's own: how many beats a bar has, and which note is a beat. The song allows it the same ones.
pub fn of_a_clip(text: &str) -> Result<(i64, i64), Refusal> {
    let fields = signature(Kind::Signature, text).unwrap_or_default();
    let mut numbers = fields
        .iter()
        .filter_map(|(_, value)| value.as_ref()?.whole());
    let both = numbers.next().zip(numbers.next());
    both.ok_or_else(|| not_a_signature(text))
}

/// Only one the song's rules allow: the next step of the edit already counts in it.
fn signature(kind: Kind, text: &str) -> Option<Fields> {
    let (top, bottom) = text.split_once('/')?;
    let read = |field: &str, part: &str| {
        let n = part.trim().parse::<i64>().ok()?;
        let allowed = match kind.info().field(field)?.holds {
            Hold::Whole { low, high } => (low..=high).contains(&n),
            Hold::OneOf(all) => all.contains(&n),
            _ => false,
        };
        allowed.then_some(n)
    };
    let fields = [
        ("top", read("top", top)?),
        ("bottom", read("bottom", bottom)?),
    ];
    let fields = fields.map(|(field, n)| (field.to_string(), Some(n.into())));
    Some(fields.into())
}

/// The bars that a time of this thing is counted in. Those of a note are its clip's.
fn bars(reading: &Reading, id: Id, field: &str) -> Bars {
    let owner = reading.song.get(id).and_then(song::Record::owner);
    match (id.kind(), field, owner) {
        (Kind::Clip, "at", _) => reading.names.bars().clone(),
        (Kind::Clip, _, _) => Bars::of_clip(reading.song, id),
        (Kind::Note, _, Some(clip)) => Bars::of_clip(reading.song, clip),
        _ => reading.names.bars().clone(),
    }
}

/// A place for where something is, and a length for how long it is.
fn time(reading: &Reading, id: Id, field: &str, text: &str) -> Result<Ticks, Refusal> {
    let bars = bars(reading, id, field);
    match field {
        "at" | "end" => bars.read_place(text),
        // A clip that starts at its beginning.
        "from" if text.trim().trim_end_matches(char::is_alphabetic).trim() == "0" => Ok(Ticks(0)),
        _ => bars.read_length(text),
    }
}

/// What to call it in a reply.
pub fn name(reading: &Reading, thing: Thing) -> String {
    match thing.part {
        Some(part) => reading.names.part_of(thing.id, part),
        None => reading.names.name(thing.id),
    }
}

/// What it is in this song, as [`read`] takes it.
pub fn written(reading: &Reading, thing: Thing) -> String {
    let Thing { id, part } = thing;
    let value = |field: &str| reading.song.value(id, field);
    match part.or_else(|| reading.names.knob(id).map(Of::Setting)) {
        Some(Of::Setting(name)) => match setting(reading, id, name) {
            Some(setting) => reading.before(id, setting),
            None => NONE.into(),
        },
        Some(Of::Signature) => match value("top").zip(value("bottom")) {
            Some((top, bottom)) => format!("{top}/{bottom}"),
            None => NONE.into(),
        },
        Some(Of::Field(field)) => match (value(field), time_in(reading.song, id, field)) {
            (_, Some(at)) if ["at", "end"].contains(&field) => bars(reading, id, field).place(at),
            (_, Some(long)) => bars(reading, id, field).length(long),
            (Some(Value::Text(text)), _) => text.to_string(),
            (Some(Value::Id(id)), _) => reading.names.name(id),
            (Some(value), _) => {
                let unit = unit(field).replace("lufs", "LUFS");
                format!("{value} {unit}").trim_end().to_string()
            }
            (None, _) => match field {
                "on" if id.kind() == Kind::Rack => "on".into(),
                "pinned" => "off".into(),
                _ => NONE.into(),
            },
        },
        Some(Of::List(_)) | None => String::new(),
    }
}

/// Whether something that's there can have this name.
pub fn can_be_called(reading: &Reading, id: Id, name: &str) -> Result<(), Refusal> {
    // The song goes by nothing.
    if id.kind() == Kind::Song {
        return Ok(());
    }
    let on = crate::about::track_of(reading.song, id);
    let on = on.filter(|_| [Kind::Node, Kind::Clip, Kind::Rack].contains(&id.kind()));
    reading.names.can_call(Some(id), on, name)
}

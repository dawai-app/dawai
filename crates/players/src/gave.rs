//! What a player gives back, checked and ready to use.
//!
//! What can be played is played, what can't be heard is left out, and only something that makes no sense is an error.
//! Nothing is put right silently: [`Gave::changed`] says what was.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value};

use crate::given::pitch;
use crate::{Ask, To};

/// A note. `at` and `length` are in quarter notes, and `at` counts from the start of the loop.
///
/// One that's given back is ready to use: `at` is in the loop, `length` is above 0 and can go past the loop's end,
/// `pitch` is whole from 0 to 127, and `velocity` is whole from 1 to 127.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    pub at: f64,
    pub pitch: f64,
    pub length: f64,
    pub velocity: f64,
}

/// What one loop of a player gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gave {
    /// From a clip's player. None when it gave only `set`, so what's written plays.
    pub notes: Option<Vec<Note>>,
    /// From a player on the song: each track it gave notes for, spelled as it is in the song. No notes is silence.
    pub tracks: Vec<(String, Vec<Note>)>,
    /// From a setting's player.
    pub value: Option<Moves>,
    /// From a clip's or the song's: each setting, in the player's own words.
    pub set: Vec<(String, Moves)>,
    /// What was put right, and in how many notes. A note counts once for each thing changed in it, and only for the
    /// first reason if it was left out.
    pub changed: BTreeMap<Change, usize>,
}

/// What a setting does in the loop.
#[derive(Clone, Debug, PartialEq)]
pub enum Moves {
    To(Setting),
    /// In order of time. At least one.
    Along(Vec<Point>),
}

/// A setting's value as the player wrote it. What `400 Hz` means isn't known here.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Number(f64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub at: f64,
    pub value: Setting,
    pub then: Then,
}

/// How it gets to the next point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Then {
    Hold,
    Line,
}

/// Something that was put right in a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    NoVelocity,
    NoLength,
    PitchTooFar,
    BeforeTheLoop,
    AfterTheLoop,
    CutAtTheStart,
    VelocityRaised,
    VelocityLowered,
    PitchRounded,
}

/// Such as "3 notes left out: velocity 0 or below".
pub fn in_words(change: Change, notes: usize) -> String {
    let (left_out, why) = match change {
        Change::NoVelocity => (true, "velocity 0 or below"),
        Change::NoLength => (true, "length 0 or below"),
        Change::PitchTooFar => (true, "pitch not from 0 to 127"),
        Change::BeforeTheLoop => (true, "over before the loop starts"),
        Change::AfterTheLoop => (true, "at the loop's end or later"),
        Change::CutAtTheStart => (
            false,
            "started before the loop, so only the part inside it plays",
        ),
        Change::VelocityRaised => (false, "velocity below 1, so it's 1. It goes from 1 to 127"),
        Change::VelocityLowered => (false, "velocity above 127, so it's 127"),
        Change::PitchRounded => (false, "pitch rounded"),
    };
    let s = if notes == 1 { "" } else { "s" };
    format!(
        "{notes} note{s} {}: {why}",
        if left_out { "left out" } else { "changed" }
    )
}

/// How many notes these are, on all tracks together, and whatever is wrong with them, with the points of what's set.
pub(crate) fn how_many(gave: &Value) -> usize {
    match gave {
        Value::Array(notes) => notes.len(),
        Value::Object(parts) => {
            let sets = parts.get("set").and_then(Value::as_object);
            let sets = sets.into_iter().flat_map(|set| set.values());
            let lists = parts.values().chain(sets).filter_map(Value::as_array);
            lists.map(Vec::len).sum()
        }
        _ => 0,
    }
}

/// Checks what came back from `ask`. An error says what was wrong with it.
pub(crate) fn read(gave: Value, ask: &Ask) -> Result<Gave, String> {
    let mut all = Gave::default();
    match (&ask.to, gave) {
        (To::Clip(_), Value::Array(notes)) => {
            all.notes = Some(all_notes(notes, &"", ask, &mut all.changed)?)
        }
        (To::Clip(_), Value::Object(parts)) => {
            for (name, part) in parts {
                match (name.as_str(), part) {
                    ("notes", Value::Array(notes)) => {
                        all.notes = Some(all_notes(notes, &"", ask, &mut all.changed)?);
                    }
                    ("notes", other) => {
                        return Err(format!("notes is a list, and this is {}.", Shown(&other)));
                    }
                    ("set", part) => all.set = settings(part)?,
                    _ => {
                        return Err(format!(
                            "A clip's player gives notes, or {{notes, set}}. This also has {}.",
                            Short(&name)
                        ));
                    }
                }
            }
        }
        (To::Clip(_), other) => {
            return Err(format!(
                "A clip's player gives notes, or {{notes, set}}. This is {}.",
                Shown(&other)
            ));
        }
        (To::Setting, gave) => all.value = Some(moves(gave, &"What loop gave")?),
        (To::Song, Value::Object(parts)) => {
            for (name, part) in parts {
                let lower = name.to_lowercase();
                let mut called = ask
                    .tracks
                    .iter()
                    .map(|(track, _)| track)
                    .filter(|track| track.to_lowercase() == lower);
                let track = called.next();
                // A song can have a track called "set". Its notes are a list, and settings never are.
                if name == "set" && !(part.is_array() && track.is_some()) {
                    all.set = settings(part)?;
                    continue;
                }
                let Some(track) = track else {
                    let tracks: Vec<_> =
                        ask.tracks.iter().map(|(track, _)| track.as_str()).collect();
                    let there = if tracks.is_empty() {
                        "There are none.".into()
                    } else {
                        format!("There are: {}.", tracks.join(", "))
                    };
                    return Err(format!("There's no track called {}. {there}", Short(&name)));
                };
                if called.next().is_some() {
                    return Err(format!(
                        "Two tracks are called {track}, so it isn't clear which is meant. Rename one of them."
                    ));
                }
                if all.tracks.iter().any(|(given, _)| given == track) {
                    return Err(format!(
                        "It gave notes for {track} twice. Capitals don't matter in a name."
                    ));
                }
                let Value::Array(notes) = part else {
                    return Err(format!(
                        "{track} needs a list of notes, and this is {}.",
                        Shown(&part)
                    ));
                };
                let notes = all_notes(
                    notes,
                    &fmt::from_fn(|f| write!(f, " in {track}")),
                    ask,
                    &mut all.changed,
                )?;
                all.tracks.push((track.clone(), notes));
            }
        }
        (To::Song, other) => {
            return Err(format!(
                "A player on the song gives notes for each track, such as {{bass: [...]}}. This is {}.",
                Shown(&other)
            ));
        }
    }
    Ok(all)
}

fn all_notes(
    notes: Vec<Value>,
    place: &dyn fmt::Display,
    ask: &Ask,
    changed: &mut BTreeMap<Change, usize>,
) -> Result<Vec<Note>, String> {
    let mut ready = vec![];
    for (i, note) in notes.iter().enumerate() {
        let name = fmt::from_fn(|f| write!(f, "Note {}{place}", i + 1));
        let Value::Object(parts) = note else {
            return Err(format!(
                "{name} should be {{at, pitch, length, velocity}}, and this is {}.",
                Shown(note)
            ));
        };
        let note = Note {
            at: number(parts, "at", &name)?,
            pitch: number(parts, "pitch", &name)?,
            length: number(parts, "length", &name)?,
            velocity: number(parts, "velocity", &name)?,
        };
        let (note, changes) = put_right(note, ask.beats);
        ready.extend(note);
        for change in changes {
            *changed.entry(change).or_default() += 1;
        }
    }
    Ok(ready)
}

/// The note as it can be played, if it can, and what had to change.
fn put_right(note: Note, beats: f64) -> (Option<Note>, Vec<Change>) {
    let (pitch, velocity, end) = (
        note.pitch.round(),
        note.velocity.round(),
        note.at + note.length,
    );
    let left_out = |why| (None, vec![why]);
    if note.velocity <= 0.0 {
        return left_out(Change::NoVelocity);
    } else if note.length <= 0.0 {
        return left_out(Change::NoLength);
    } else if !(0.0..=127.0).contains(&pitch) {
        return left_out(Change::PitchTooFar);
    } else if note.at >= beats {
        return left_out(Change::AfterTheLoop);
    } else if end <= 0.0 {
        return left_out(Change::BeforeTheLoop);
    }
    let mut changes = vec![];
    let mut changed = |is: bool, change| is.then(|| changes.push(change));
    let early = note.at < 0.0;
    changed(early, Change::CutAtTheStart);
    changed(velocity > 127.0, Change::VelocityLowered);
    changed(note.velocity < 1.0, Change::VelocityRaised);
    changed(pitch != note.pitch, Change::PitchRounded);
    let (at, length) = if early {
        (0.0, end)
    } else {
        (note.at, note.length)
    };
    // Adding 0 makes -0 into 0.
    (
        Some(Note {
            at,
            pitch: pitch + 0.0,
            length,
            velocity: velocity.clamp(1.0, 127.0),
        }),
        changes,
    )
}

fn number(parts: &Map<String, Value>, part: &str, whose: &dyn fmt::Display) -> Result<f64, String> {
    let Some(value) = parts.get(part) else {
        return Err(format!("{whose} has no {part}."));
    };
    if let Some(number) = value.as_f64() {
        return Ok(number);
    }
    let hint = match value
        .as_str()
        .filter(|name| part == "pitch" && pitch(name).is_some())
    {
        Some(name) => format!(" pitch(\"{}\") gives its number.", Short(name)),
        None => String::new(),
    };
    Err(format!(
        "{whose}: {part} isn't a number, it's {}.{hint}",
        Shown(value)
    ))
}

fn settings(set: Value) -> Result<Vec<(String, Moves)>, String> {
    let Value::Object(set) = set else {
        return Err(format!(
            "set is {{\"track/node.setting\": value}}, and this is {}.",
            Shown(&set)
        ));
    };
    set.into_iter()
        .map(|(name, value)| {
            let moves = moves(
                value,
                &fmt::from_fn(|f| write!(f, "{} in set", Short(&name))),
            )?;
            Ok((name, moves))
        })
        .collect()
}

fn moves(value: Value, whose: &dyn fmt::Display) -> Result<Moves, String> {
    let Value::Array(points) = value else {
        return Ok(Moves::To(setting(&value, whose)?));
    };
    if points.is_empty() {
        return Err(format!(
            "{whose} is an empty list. It needs a value, or at least one point."
        ));
    }
    let mut along = vec![];
    for (i, point) in points.iter().enumerate() {
        let name = fmt::from_fn(|f| write!(f, "Point {} of {whose}", i + 1));
        let Value::Object(parts) = point else {
            return Err(format!(
                "{name} should be {{at, value, then}}, and this is {}.",
                Shown(point)
            ));
        };
        let then = match parts.get("then") {
            None => Then::Hold,
            Some(then) if then == "hold" => Then::Hold,
            Some(then) if then == "line" => Then::Line,
            Some(other) => {
                return Err(format!(
                    "{name} has a then that isn't \"hold\" or \"line\": {}.",
                    Shown(other)
                ));
            }
        };
        let Some(value) = parts.get("value") else {
            return Err(format!("{name} has no value."));
        };
        along.push(Point {
            at: number(parts, "at", &name)?,
            value: setting(value, &name)?,
            then,
        });
    }
    along.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(Moves::Along(along))
}

fn setting(value: &Value, whose: &dyn fmt::Display) -> Result<Setting, String> {
    match value {
        Value::Number(number) => Ok(Setting::Number(number.as_f64().unwrap_or_default())),
        Value::String(text) => Ok(Setting::Text(text.clone())),
        other => Err(format!(
            "{whose} needs a number, or text such as \"400 Hz\", and this is {}.",
            Shown(other)
        )),
    }
}

/// Something that came back, short enough for a message.
struct Shown<'a>(&'a Value);

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.0 {
            // JavaScript gives all of these as null when they're sent on.
            Value::Null => f.write_str("null, NaN, undefined or endless"),
            Value::Array(_) => f.write_str("a list"),
            Value::Object(_) => f.write_str("an object"),
            other => Short(&other.to_string()).fmt(f),
        }
    }
}

/// The start of a text that a player wrote, which can be a megabyte.
struct Short<'a>(&'a str);

impl fmt::Display for Short<'_> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self.0.char_indices().nth(60) {
            Some((end, _)) => write!(f, "{}...", &self.0[..end]),
            None => f.write_str(self.0),
        }
    }
}

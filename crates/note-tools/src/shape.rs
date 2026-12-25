//! What every tool shares: which notes it's given, and what becomes of what it gives back.
use crate::{Setting, Tool};
use song::{Hold, Id, Kind, LONGEST, Records, Step, Value};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fmt;
use time::{TICKS_PER_QUARTER, Ticks};

/// One note as a tool sees it. Times are in the clip, from its start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    pub at: Ticks,
    pub len: Ticks,
    pub pitch: i64,
    pub vel: i64,
}

/// What a tool works with, besides the notes.
pub struct Given<'a> {
    /// How long a bar is.
    pub bar: Ticks,
    /// Where the clip's loop ends.
    pub end: Ticks,
    /// The stretch that was asked about, never later than `end`: the whole loop, a stretch of it, or from the first
    /// chosen note's start to the latest end.
    pub from: Ticks,
    pub to: Ticks,
    settings: Vec<(&'static str, &'a Value)>,
}

/// Which notes of the clip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    All,
    /// Those that start from here to just before there, in the clip's own time.
    Stretch(Ticks, Ticks),
    Chosen(Vec<Id>),
}

/// What it comes to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shaped {
    /// For one edit. A note that didn't change has none, and one that goes is only removed.
    pub steps: Vec<Step>,
    /// How many notes the tool was given.
    pub given: usize,
    /// How many of those are still there and different.
    pub changed: usize,
    /// The notes that had to go, because another landed on the same start and pitch. By id.
    pub went: Vec<Id>,
}

/// Why nothing was changed. The words are for whoever has none of their own.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    NotAClip(Id),
    /// None of the clip's notes were meant.
    NoNotes,
    /// These were chosen, and aren't notes of this clip.
    NotInTheClip(Vec<Id>),
    /// So many notes would have a pitch no note can have.
    OutOfRange {
        too_high: usize,
        too_low: usize,
    },
    NoSuchSetting {
        asked: String,
        has: Vec<&'static str>,
    },
    SetTwice(&'static str),
    CantHold {
        setting: &'static str,
        /// What it can, such as `It can be from -48 st to +48 st in whole numbers`.
        can: String,
    },
}

/// What this tool would do to these notes, as steps for one edit. A setting that isn't given is where it starts.
///
/// `records` can be a song halfway through an edit, where two notes may already have one place. Two that end up on one
/// place are settled here. If the tool was given only one of them, that one stays. If it was given both, the longer
/// stays, then the louder, then the older.
pub fn shape(
    records: &Records,
    clip: Id,
    which: &Which,
    tool: &Tool,
    settings: &[(&str, Value)],
) -> Result<Shaped, Refusal> {
    let settings = settle(tool, settings)?;
    let is_clip = records.get(clip).is_some() && clip.kind() == Kind::Clip;
    if !is_clip {
        return Err(Refusal::NotAClip(clip));
    }
    let notes = notes_of(records, clip);
    let (chosen, others) = choose(notes, which)?;
    let mut after: Vec<Note> = chosen.iter().map(|(_, note)| *note).collect();
    let end = records.get(clip).and_then(|clip| clip.get("loop")?.time());
    // In a draft this can be anything, because it's only looked at when all of the edit is done.
    let end = end.filter(|end| (1..=LONGEST).contains(&end.0));
    let end = end.unwrap_or(Ticks(LONGEST));
    let (from, to) = span(which, &chosen, end);
    let given = Given {
        bar: bar(records, clip),
        end,
        from,
        to,
        settings,
    };
    (tool.change)(&given, &mut after);

    for (note, (_, before)) in after.iter_mut().zip(&chosen) {
        tidy(note, before, end);
    }
    let (low, high) = range("pitch");
    let too_high = after.iter().filter(|note| note.pitch > high).count();
    let too_low = after.iter().filter(|note| note.pitch < low).count();
    if too_high + too_low > 0 {
        return Err(Refusal::OutOfRange { too_high, too_low });
    }

    let mut went = go(&chosen, &after, &others);
    let mut shaped = Shaped {
        given: chosen.len(),
        ..Shaped::default()
    };
    for ((id, before), after) in chosen.iter().zip(&after) {
        if went.contains(id) {
            continue;
        }
        let steps = steps(*id, before, after);
        shaped.changed += usize::from(!steps.is_empty());
        shaped.steps.extend(steps);
    }
    shaped.went = went.drain().collect();
    shaped.went.sort();
    let removes = shaped.went.iter().map(|id| Step::Remove(*id));
    shaped.steps.extend(removes);
    Ok(shaped)
}

/// What `from` and `to` are.
fn span(which: &Which, chosen: &Notes, end: Ticks) -> (Ticks, Ticks) {
    match which {
        Which::All => (Ticks(0), end),
        Which::Stretch(from, to) => (*from, (*to).min(end)),
        Which::Chosen(_) => {
            // What starts past the loop's end isn't heard, so it doesn't count.
            let heard = chosen.iter().map(|(_, note)| note);
            let heard = heard.filter(|note| note.at < end);
            let from = heard.clone().map(|note| note.at).min();
            let to = heard.map(|note| Ticks(note.at.0 + note.len.0)).max();
            (from.unwrap_or_default(), to.unwrap_or_default().min(end))
        }
    }
}

/// Whether a kind can have this in one of its whole numbers. In a draft that's only looked at when all of the edit is done.
fn can_be(kind: Kind, field: &str, n: i64) -> bool {
    match kind.info().field(field).map(|field| field.holds) {
        Some(Hold::Whole { low, high }) => (low..=high).contains(&n),
        Some(Hold::OneOf(all)) => all.contains(&n),
        _ => false,
    }
}

/// How long a bar of this clip is: in its own signature, or the one the song has where it starts. The same rule as
/// `Bars::of_clip` in `tools`.
fn bar(records: &Records, clip: Id) -> Ticks {
    let record = records.get(clip);
    let whole = |field| record.and_then(|clip| clip.get(field)?.whole());
    let fits = |(top, bottom): &(i64, i64)| {
        can_be(Kind::Signature, "top", *top) && can_be(Kind::Signature, "bottom", *bottom)
    };
    let own = whole("top").zip(whole("bottom")).filter(fits);
    let (top, bottom) = own.unwrap_or_else(|| {
        let at = record.and_then(|clip| clip.get("at")?.time());
        let at = at.unwrap_or_default();
        let all = records.of(Kind::Signature).filter_map(|(_, one)| {
            let whole = |field| one.get(field).and_then(Value::whole);
            let from = one.get("at")?.time()?;
            let signature = whole("top").zip(whole("bottom")).filter(fits)?;
            Some((from, signature))
        });
        let last = all.filter(|(from, _)| *from <= at).max();
        last.map_or((4, 4), |(_, signature)| signature)
    });
    Ticks(top * 4 * TICKS_PER_QUARTER / bottom)
}

/// Every setting with its value.
fn settle<'a>(
    tool: &'a Tool,
    asked: &'a [(&str, Value)],
) -> Result<Vec<(&'static str, &'a Value)>, Refusal> {
    let mut values: Vec<(&'static str, &Value)> = vec![];
    for (id, value) in asked {
        let setting = tool.setting(id).ok_or_else(|| Refusal::NoSuchSetting {
            asked: id.to_string(),
            has: tool.settings.iter().map(|setting| setting.id).collect(),
        })?;
        if values.iter().any(|(before, _)| *before == setting.id) {
            return Err(Refusal::SetTwice(setting.id));
        }
        setting.takes(value).map_err(|can| Refusal::CantHold {
            setting: setting.id,
            can,
        })?;
        values.push((setting.id, value));
    }
    for Setting { id, start, .. } in &tool.settings {
        if values.iter().all(|(before, _)| before != id) {
            values.push((*id, start));
        }
    }
    Ok(values)
}

/// In the order they start, the lowest first. One that no song can have isn't in it.
fn notes_of(records: &Records, clip: Id) -> Vec<(Id, Note)> {
    let read = |id| {
        let record = records.get(id)?;
        let note = Note {
            at: record.get("at")?.time()?,
            len: record.get("len")?.time()?,
            pitch: record.get("pitch")?.whole()?,
            vel: record.get("vel")?.whole()?,
        };
        let times = [note.at, note.len];
        let fits = times.iter().all(|time| (0..=LONGEST).contains(&time.0))
            && can_be(Kind::Note, "pitch", note.pitch)
            && can_be(Kind::Note, "vel", note.vel);
        fits.then_some((id, note))
    };
    let mut notes: Vec<_> = records
        .naming_of(clip, Kind::Note)
        .filter_map(read)
        .collect();
    notes.sort_by_key(|(id, note)| (note.at, note.pitch, *id));
    notes
}

type Notes = Vec<(Id, Note)>;

/// The notes the tool is given, and the others.
fn choose(notes: Notes, which: &Which) -> Result<(Notes, Notes), Refusal> {
    let mut chosen: HashSet<Id> = HashSet::new();
    if let Which::Chosen(ids) = which {
        chosen.extend(ids);
        let there: HashSet<Id> = notes.iter().map(|(id, _)| *id).collect();
        let mut missing: Vec<Id> = chosen.difference(&there).copied().collect();
        if !missing.is_empty() {
            missing.sort();
            return Err(Refusal::NotInTheClip(missing));
        }
    }
    let is_meant = |(id, note): &(Id, Note)| match which {
        Which::All => true,
        Which::Stretch(from, to) => (*from..*to).contains(&note.at),
        Which::Chosen(_) => chosen.contains(id),
    };
    let (chosen, others): (Notes, Notes) = notes.into_iter().partition(is_meant);
    if chosen.is_empty() {
        return Err(Refusal::NoNotes);
    }
    Ok((chosen, others))
}

/// Holds a note to what any note can be, whatever a tool makes of it. Only a pitch isn't: a tune with one note bent to fit
/// is another tune, so that's refused. A note that would never be heard stays where it was.
fn tidy(note: &mut Note, before: &Note, end: Ticks) {
    let heard = Ticks(0)..end;
    if !heard.contains(&note.at) || !heard.contains(&before.at) {
        note.at = before.at;
    }
    let (low, high) = range("vel");
    note.vel = note.vel.clamp(low, high);
    note.len = note.len.clamp(Ticks(1), Ticks(LONGEST));
}

/// From `song`'s table.
fn range(field: &str) -> (i64, i64) {
    match Kind::Note.info().field(field).map(|field| field.holds) {
        Some(Hold::Whole { low, high }) => (low, high),
        _ => unreachable!("a note's {field} is a whole number"),
    }
}

/// Which notes have to go, so that no two have one start and pitch. A place no chosen note is on is left as it is.
fn go(chosen: &Notes, after: &[Note], others: &Notes) -> HashSet<Id> {
    let mut stays: HashMap<(Ticks, i64), (Id, Note)> = HashMap::new();
    let mut went = HashSet::new();
    let best = |(id, note): &(Id, Note)| (note.len, note.vel, Reverse(*id));
    for ((id, _), note) in chosen.iter().zip(after) {
        let one = (*id, *note);
        let place = (note.at, note.pitch);
        let Some(other) = stays.get(&place).copied() else {
            stays.insert(place, one);
            continue;
        };
        let (keeps, goes) = if best(&one) > best(&other) {
            (one, other)
        } else {
            (other, one)
        };
        stays.insert(place, keeps);
        went.insert(goes.0);
    }
    let on_one = others
        .iter()
        .filter(|(_, note)| stays.contains_key(&(note.at, note.pitch)));
    went.extend(on_one.map(|(id, _)| *id));
    went
}

fn steps(id: Id, before: &Note, after: &Note) -> Vec<Step> {
    let mut steps = vec![];
    let mut set = |field: &'static str, was: Value, now: Value| {
        if was != now {
            steps.push(Step::set(id, field, now));
        }
    };
    set("at", before.at.into(), after.at.into());
    set("len", before.len.into(), after.len.into());
    set("pitch", before.pitch.into(), after.pitch.into());
    set("vel", before.vel.into(), after.vel.into());
    steps
}

/// A tool asks for its own settings by id, and each always has a value it can hold.
impl Given<'_> {
    fn value(&self, id: &str) -> &Value {
        let found = self.settings.iter().find(|(setting, _)| *setting == id);
        found.unwrap_or_else(|| panic!("this tool has no {id}")).1
    }

    /// The start of the bar this place is in.
    pub fn bar_start(&self, at: Ticks) -> Ticks {
        Ticks(at.0.div_euclid(self.bar.0) * self.bar.0)
    }

    pub fn choice(&self, id: &str) -> &str {
        match self.value(id) {
            Value::Text(one) => one,
            _ => panic!("{id} isn't a choice"),
        }
    }

    pub fn whole(&self, id: &str) -> i64 {
        let value = self.value(id).whole();
        value.unwrap_or_else(|| panic!("{id} isn't a whole number"))
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let said = match self {
            Refusal::NotAClip(id) => write!(f, "{id} isn't a clip. "),
            Refusal::NoNotes => write!(f, "There are no notes there. "),
            Refusal::NotInTheClip(ids) => {
                let ids: Vec<String> = ids.iter().map(Id::to_string).collect();
                write!(f, "Not in this clip: {}. ", ids.join(", "))
            }
            Refusal::OutOfRange { too_high, too_low } => {
                let notes = |n: &usize| match n {
                    1 => "One note".to_string(),
                    2 => "Two notes".into(),
                    n => format!("{n} notes"),
                };
                match (too_high, too_low) {
                    (high, 0) => write!(f, "{} would be too high. ", notes(high)),
                    (0, low) => write!(f, "{} would be too low. ", notes(low)),
                    (high, low) => {
                        let (high, low) = (notes(high), notes(low));
                        write!(f, "{high} would be too high. {low} would be too low. ")
                    }
                }
            }
            Refusal::NoSuchSetting { asked, has } if has.is_empty() => {
                write!(f, "There's no setting {asked}. It has none. ")
            }
            Refusal::NoSuchSetting { asked, has } => {
                let has = has.join(", ");
                write!(f, "There's no setting {asked}. It has {has}. ")
            }
            Refusal::SetTwice(setting) => write!(f, "{setting} is set twice. "),
            Refusal::CantHold { setting, can } => write!(f, "{setting}: {can}. "),
        };
        said?;
        write!(f, "Nothing was changed.")
    }
}

impl std::error::Error for Refusal {}

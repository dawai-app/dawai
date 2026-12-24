//! What a step does, once it's read: the plain steps it's made of, and what the reply says about it.
use super::copy;
use super::curve;
use super::files;
use super::from_song;
use super::notes::Diff;
use super::record;
use super::shape::Shape;
use super::slices::Cut;
use super::values::{self, Fields};
use crate::Refusal;
use crate::about::{counted, few, info, time_in};
use crate::look::values::Reading;
use crate::names::{Of, Thing, grid_clip};
use crate::performed::is_or_will_be;
use crate::places::{Bars, Note};
use song::{Id, Kind, Outcome, SongDraft, Step, Value, Why};
use std::collections::HashSet;
use time::Ticks;

pub enum Act {
    Set(Vec<Change>),
    Notes {
        clip: Id,
        diff: Diff,
    },
    Shape(Shape),
    Add(NewClip),
    Curve(curve::Diff),
    /// A sample, into slices.
    Cut(Cut),
    /// Some bars of the song, into a new sample.
    Recorded(record::Done),
    /// A sound file, into a new sample.
    Imported(files::Done),
    /// A clip, some bars or a track again.
    Copied(copy::Done),
    /// Something whose words were clear at once.
    Said(String),
}

/// One value.
pub struct Change {
    pub thing: Thing,
    pub fields: Fields,
    pub was: String,
    /// Whether it was like that already.
    pub same: bool,
    /// The section whose place it takes, if it moves one to where another starts.
    pub took: Option<String>,
}

impl Change {
    /// Where to, if this moves a section.
    pub fn moves_a_section(&self) -> Option<Ticks> {
        let is_one = self.thing.id.kind() == Kind::Section && !self.same;
        let at = self
            .fields
            .iter()
            .find(|(field, _)| is_one && field == "at");
        at.and_then(|(_, to)| to.as_ref()?.time())
    }
}

/// A new clip, and once it's there its id.
pub struct NewClip {
    pub is: song::NewClip,
    pub id: Option<Id>,
    /// Its row was made for it.
    pub in_a_new_row: bool,
}

fn new_note(draft: &mut SongDraft, clip: Id, note: &Note) -> Result<(), song::Refusal> {
    let fields: [(&str, Value); 5] = [
        ("in", clip.into()),
        ("at", note.at.into()),
        ("pitch", note.pitch.into()),
        ("len", note.length.into()),
        ("vel", note.velocity.into()),
    ];
    let id = draft.new_id(Kind::Note);
    draft.step(Step::make(id, fields))
}

/// Sets each of a thing's fields, or empties it.
pub fn set_all(draft: &mut SongDraft, id: Id, fields: &Fields) -> Result<(), song::Refusal> {
    fields.iter().cloned().try_for_each(|(field, to)| {
        draft.step(match to {
            Some(to) => Step::set(id, field, to),
            None => Step::clear(id, field),
        })
    })
}

impl Act {
    /// Does it to the song that's being put together.
    pub fn put(self, draft: &mut SongDraft) -> Result<Act, song::Refusal> {
        match &self {
            Act::Set(changes) => {
                // Sections move all at once, so two that change places don't remove each other.
                let moves: Vec<(Id, Ticks)> = changes
                    .iter()
                    .filter_map(|c| Some((c.thing.id, c.moves_a_section()?)))
                    .collect();
                draft.move_marks(&moves)?;
                for change in changes.iter().filter(|change| !change.same) {
                    if change.moves_a_section().is_none() {
                        set_all(draft, change.thing.id, &change.fields)?;
                    }
                }
            }
            Act::Notes { clip, diff } => {
                for id in &diff.gone {
                    draft.step(Step::Remove(*id))?;
                }
                // Only what's different: someone else may have changed the rest.
                for (id, was, note) in &diff.changed {
                    if note.length != was.length {
                        draft.step(Step::set(*id, "len", note.length))?;
                    }
                    if note.velocity != was.velocity {
                        draft.step(Step::set(*id, "vel", note.velocity))?;
                    }
                }
                for note in &diff.new {
                    new_note(draft, *clip, note)?;
                }
            }
            Act::Add(clip) => {
                let rows = draft.records().of(Kind::Row).count();
                let id = draft.put_clip(clip.is.clone())?.clip;
                let in_a_new_row = draft.records().of(Kind::Row).count() > rows;
                return Ok(Act::Add(NewClip {
                    is: clip.is.clone(),
                    id: Some(id),
                    in_a_new_row,
                }));
            }
            Act::Curve(diff) => diff.put(draft)?,
            Act::Cut(_)
            | Act::Recorded(_)
            | Act::Imported(_)
            | Act::Copied(_)
            | Act::Said(_)
            | Act::Shape(_) => {}
        }
        Ok(self)
    }

    /// What it did, in the song as it is after the whole edit. `told` are the clips that were already said not to be heard.
    pub fn lines(
        &self,
        reading: &Reading,
        outcome: &Outcome,
        told: &mut HashSet<Id>,
    ) -> Vec<String> {
        let song = reading.song;
        let plays = |clip| {
            reading
                .room
                .is_some_and(|room| is_or_will_be(room.stage, clip))
        };
        let mut silent = |id: Id| match grid_clip(|id| song.get(id), id) {
            Some(clip) if !plays(clip) && told.insert(clip) => {
                let place = reading.names.clip_place(clip);
                format!(". It's {place}, so it isn't heard until it's launched")
            }
            _ => String::new(),
        };
        match self {
            Act::Set(changes) => {
                let still = changes.iter().filter(|c| song.get(c.thing.id).is_some());
                let mut line = |change: &Change| {
                    let line = set_line(reading, change);
                    match change.same {
                        true => line,
                        false => line + &silent(change.thing.id),
                    }
                };
                still.map(&mut line).collect()
            }
            Act::Notes { clip, .. } if song.get(*clip).is_none() => vec![],
            Act::Notes { clip, diff } => {
                let name = reading.names.name(*clip);
                let says = match diff.is_nothing() {
                    true => format!("{name} had just those notes already"),
                    false => format!("{name}: {}", diff.written()),
                };
                let mut line = says + &never_heard(reading, *clip);
                if !diff.is_nothing() {
                    line.push_str(&silent(*clip));
                }
                vec![line]
            }
            Act::Shape(shape) if song.get(shape.clip).is_none() => vec![],
            Act::Shape(shape) => {
                let name = reading.names.name(shape.clip);
                let mut line = format!("{name}: {}", shape.written());
                line.push_str(&never_heard(reading, shape.clip));
                if !shape.did_nothing() {
                    line.push_str(&silent(shape.clip));
                }
                vec![line]
            }
            Act::Add(clip) => {
                let there = clip.id.filter(|id| song.get(*id).is_some());
                let line = there.map(|id| {
                    let unheard = match silent(id).is_empty() {
                        true => "",
                        false => ". It isn't heard until it's launched",
                    };
                    let name = reading.names.with_id(id);
                    let tail = added_from(reading, id, clip.in_a_new_row);
                    format!("Added {name} {tail}{unheard}")
                });
                line.into_iter().collect()
            }
            Act::Curve(diff) => {
                let line = diff.line(reading);
                let line =
                    line.map(|line| line + &diff.changed_clip().map_or(String::new(), silent));
                line.into_iter().collect()
            }
            Act::Cut(cut) => cut.lines(reading),
            Act::Recorded(done) => done.lines(reading),
            Act::Imported(done) => done.lines(reading),
            Act::Copied(done) => {
                let unheard = match done {
                    copy::Done::Clip { copy, .. } if song.get(*copy).is_some() => {
                        match silent(*copy).is_empty() {
                            true => "",
                            false => ". It isn't heard until it's launched",
                        }
                    }
                    _ => "",
                };
                done.lines(reading, outcome, unheard)
            }
            Act::Said(says) => vec![says.clone()],
        }
    }
}

/// `at 17|1, for 16 bars. It goes round every 4 bars, and has 5 notes`, or `in Row 2, which is new`: what's said of a new
/// clip after its name.
pub fn added_from(reading: &Reading, id: Id, in_a_new_row: bool) -> String {
    let song = reading.song;
    let bars = Bars::of_clip(song, id);
    let length = |field| time_in(song, id, field).map(|long| bars.length(long));
    let is_new = if in_a_new_row { ", which is new" } else { "" };
    let long = length("for").map_or(String::new(), |long| format!(", for {long}"));
    let own = song.value(id, "top").map_or(String::new(), |_| {
        format!(". It counts in {}", bars.signature())
    });
    let notes = counted(song.naming_of(id, Kind::Note).count(), "note");
    format!(
        "{}{long}{is_new}. It goes round every {}, and has {notes}{}{own}",
        reading.names.clip_place(id),
        time_in(song, id, "loop").map_or(String::new(), |long| bars.round(long)),
        never_heard(reading, id)
    )
}

fn never_heard(reading: &Reading, clip: Id) -> String {
    let end = time_in(reading.song, clip, "loop");
    let notes = reading.song.naming_of(clip, Kind::Note);
    let late = notes.filter(|note| time_in(reading.song, *note, "at") >= end);
    match late.count() {
        0 => String::new(),
        1 => ". 1 of them starts after its loop ends, so nobody hears it".into(),
        n => format!(". {n} of them start after its loop ends, so nobody hears them"),
    }
}

/// `Bass/Filter.cutoff is 400 Hz. It was 900 Hz`, and what else is at work on it.
fn set_line(reading: &Reading, change: &Change) -> String {
    let thing = change.thing;
    let is = values::written(reading, thing);
    if thing.part == Some(Of::Field("name")) {
        return match change.same {
            true => format!("{is} was called that already"),
            false => format!("{} is called {is} now ({})", change.was, thing.id),
        };
    }
    let name = values::name(reading, thing);
    let mut line = match change.same {
        true => format!("{name} was {is} already"),
        false => format!("{name} is {is}. It was {}", change.was),
    };
    let knob = || reading.names.knob(thing.id).map(Of::Setting);
    if let Some(Of::Setting(setting)) = thing.part.or_else(knob)
        && let Some(info) = info(reading.song, thing.id)
        && let Some(setting) = info.setting(setting)
    {
        for mover in reading.movers(thing.id, setting) {
            line.push_str(&format!(". {mover}"));
        }
        let automated = reading.automated_in(thing.id, setting.id);
        if !automated.is_empty() {
            let places = few(&automated);
            line.push_str(&format!(
                ". It's automated in {places}, and those points are heard there instead. To change those, use `curve`"
            ));
        }
    }
    if let Some(took) = &change.took {
        line.push_str(&format!(". It took the place of {took}"));
    }
    // `song.tempo` is only the one at the start.
    let kind = thing.id.kind();
    let others = reading.song.of(kind).count().saturating_sub(1);
    if [Kind::Tempo, Kind::Signature].contains(&kind) && others > 0 {
        let others = counted(others, &format!("other {kind}"));
        line.push_str(&format!(
            ". The song has {others}: look at \"song\" shows them"
        ));
    }
    line
}

/// Why the song refused an edit, in the terms an agent knows.
pub fn why(reading: &Reading, no: &song::Refusal) -> Refusal {
    if no.why == Why::Loop
        && let Some(way) = round(reading, no)
    {
        let wrong = format!("That goes round in a circle: {}", way.join(" > "));
        let fix = "Leave this step out, or disconnect one of the others";
        return Refusal::new(wrong, fix);
    }
    let causes: Vec<Id> = no.causes.iter().filter_map(|cause| cause.id).collect();
    let is_clip = |id: &Id| id.kind() == Kind::Clip && reading.song.get(*id).is_some();
    if no.why != Why::InTheWay || causes.is_empty() || !causes.iter().all(is_clip) {
        return from_song(no);
    }
    let clips = causes.iter().map(|id| {
        let place = reading.names.clip_place(*id);
        format!("{} {place}", reading.names.with_id(*id))
    });
    let clips: Vec<String> = clips.collect();
    let wrong = format!("There's no room, because of {}", few(&clips));
    Refusal::new(wrong, "Choose another place or a shorter \"for\"")
}

/// `Bass`, `Reverb`, `Bass`: what a loop goes through. A track's own nodes and its sends only show as the track.
fn round(reading: &Reading, no: &song::Refusal) -> Option<Vec<String>> {
    let song = reading.song;
    let cables = no
        .id
        .into_iter()
        .chain(no.causes.iter().filter_map(|cause| cause.id));
    let cables: Vec<Id> = cables.filter(|id| id.kind() == Kind::Cable).collect();
    let end = |cable: &Id, field| song.value(*cable, field)?.id();
    let first = end(cables.first()?, "from")?;
    let through = cables.iter().filter_map(|cable| end(cable, "to"));
    let mut way: Vec<String> = vec![];
    for id in std::iter::once(first).chain(through) {
        let is_own = song.get(id).is_some_and(|node| node.get("own").is_some());
        let is_send = info(song, id).is_some_and(|info| info.only_sends_on);
        let shown = match is_own || is_send {
            true => crate::about::track_of(song, id).unwrap_or(id),
            false => id,
        };
        let name = reading.names.name(shown);
        if way.last() != Some(&name) {
            way.push(name);
        }
    }
    if way.len() > 1 && way.first() != way.last() {
        way.push(way[0].clone());
    }
    Some(way)
}

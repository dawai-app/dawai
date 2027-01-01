//! What a step does, once it's read: the plain steps it's made of, and what the reply says about it.
use super::bars;
use super::copy;
use super::curve;
use super::double::Doubled;
use super::entries;
use super::files;
use super::from_song;
use super::marks;
use super::notes::Diff;
use super::players;
use super::record;
use super::shape::Shape;
use super::slices::Cut;
use super::values::{self, Fields};
use crate::Refusal;
use crate::about::{capital, counted, few, info, time_in};
use crate::look::values::Reading;
use crate::look::written;
use crate::names::{Names, Of, Thing, grid_clip};
use crate::performed::is_or_will_be;
use crate::places::{Bars, Note};
use song::{ClipAt, Id, Kind, Outcome, Records, RowAt, SongDraft, Step, Value, Why};
use std::collections::{BTreeMap, HashSet};
use time::Ticks;

pub enum Act {
    Set(Vec<Change>),
    Notes {
        clip: Id,
        diff: Diff,
    },
    Shape(Shape),
    /// A clip's loop, made twice as long.
    Doubled(Doubled),
    Add(NewClip),
    Curve(curve::Diff),
    Stretch(curve::Stretch),
    /// A sample, into slices.
    Cut(Cut),
    /// Some bars of the song, into a new sample.
    Recorded(record::Done),
    /// A sound file, into a new sample.
    Imported(files::Done),
    /// A clip, some bars or a track again.
    Copied(copy::Done),
    /// A tempo or a signature, added or removed.
    Mark(marks::Done),
    /// Clips and sections that a change of signature took off the bar lines.
    OffTheLines(Vec<Id>),
    /// Something whose words were clear at once.
    Said(String),
    Bars(bars::Done),
}

/// One value.
pub struct Change {
    pub thing: Thing,
    pub fields: Fields,
    pub was: String,
    /// Whether it had a value before.
    pub was_there: bool,
    /// Whether it was like that already.
    pub same: bool,
    /// What it takes the place of, if it moves a section, a tempo or a signature to where another starts.
    pub took: Option<String>,
}

impl Change {
    /// Where to, if this moves a section, a tempo or a signature.
    pub fn moves_a_mark(&self) -> Option<Ticks> {
        let marks = [Kind::Section, Kind::Tempo, Kind::Signature];
        let is_one = marks.contains(&self.thing.id.kind()) && !self.same;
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
    /// A clip with the same notes that was there, and the `copy` step that would have made this one.
    pub like: Option<(Id, String)>,
    /// Whether it's launched once the edit is in.
    pub launch: bool,
}

/// What an edit's reply has said so far, so that it isn't said again.
#[derive(Default)]
pub struct Told {
    /// Clips that were said not to be heard.
    pub(super) unheard: HashSet<Id>,
    /// New clips that have the same notes as another.
    same: usize,
    /// Clips that were said to have lost what was past their loop's end.
    pub(super) removed: HashSet<Id>,
}

/// The most of those a reply shows the step for.
const MOST_SAME: usize = 2;
/// Fewer notes than these written twice aren't worth a line.
const FEWEST_NOTES: usize = 4;

impl Told {
    pub fn more(&self) -> Option<String> {
        let more = self.same.saturating_sub(MOST_SAME);
        let says = match more {
            0 => return None,
            1 => "1 more new clip has the same notes as one that's there".into(),
            n => format!("{n} more new clips have the same notes as ones that are there"),
        };
        Some(says)
    }
}

/// Each note's start and pitch, and its length and velocity.
type Notes = BTreeMap<(Ticks, i64), (Ticks, i64)>;

fn notes_of(records: &Records, clip: Id) -> Notes {
    let notes = records.naming_of(clip, Kind::Note).filter_map(|id| {
        let at = time_in(records, id, "at")?;
        let pitch = records.value(id, "pitch")?.whole()?;
        let length = time_in(records, id, "len")?;
        Some(((at, pitch), (length, records.value(id, "vel")?.whole()?)))
    });
    notes.collect()
}

/// The first clip in the song that a `copy` would have made this new one from, and that step. `records` are the song
/// before the clip is added, which is where the step is for.
fn copy_of(records: &Records, new: &song::NewClip) -> Option<(Id, String)> {
    // Where two notes start together on one pitch, the clip gets the later one.
    let notes = new.notes.iter();
    let notes: Notes = notes.map(|n| ((n.at, n.pitch), (n.len, n.vel))).collect();
    if notes.len() < FEWEST_NOTES {
        return None;
    }
    let (track, span) = match &new.to {
        ClipAt::Song { track, at, long } => {
            let end = Ticks(at.0.saturating_add(long.unwrap_or(new.repeats).0));
            (*track, Some((*at, end)))
        }
        ClipAt::Grid { track, .. } => (*track, None),
    };
    // Whether a clip is where the new one goes: then it was cut for it.
    let is_under = |clip: Id| {
        let start = time_in(records, clip, "at");
        let long = time_in(records, clip, "for");
        let there = start.zip(long).zip(span);
        there.is_some_and(|((start, long), (at, end))| start < end && at.0 < start.0 + long.0)
    };
    let signature = |top: Option<(i64, i64)>, at: Option<Ticks>| {
        let here = || Bars::of_clip_at(records, at.unwrap_or(Ticks(0))).signature();
        top.map_or_else(here, |(top, bottom)| format!("{top}/{bottom}"))
    };
    let on_the_track = |clip: Id| records.get(clip).and_then(|r| r.owner()) == Some(track);
    let is_the_same = |clip: Id| {
        let whole = |field| records.value(clip, field).and_then(|value| value.whole());
        // The grid shows a clip in its own signature, and a copy keeps the first one's.
        let in_the_same = span.is_some()
            || signature(
                whole("top").zip(whole("bottom")),
                time_in(records, clip, "at"),
            ) == signature(new.signature, None);
        time_in(records, clip, "loop") == Some(new.repeats)
            && time_in(records, clip, "from") == Some(new.from)
            && records.naming_of(clip, Kind::Curve).next().is_none()
            && records.naming_of(clip, Kind::Player).next().is_none()
            && !is_under(clip)
            && in_the_same
            && notes_of(records, clip) == notes
    };
    let clips = records.of(Kind::Clip).map(|(clip, _)| clip);
    let first = clips
        .filter(|clip| on_the_track(*clip) && is_the_same(*clip))
        .min_by_key(|clip| {
            (
                time_in(records, *clip, "at").unwrap_or(Ticks(i64::MAX)),
                *clip,
            )
        })?;

    let names = Names::new(records);
    let text = |text: &str| serde_json::Value::from(text).to_string();
    let mut fields = vec![format!("\"copy\": {}", text(&names.name(first)))];
    match &new.to {
        ClipAt::Song { at, long, .. } => {
            fields.push(format!("\"at\": {}", text(&names.bars().place(*at))));
            let long = long.unwrap_or(new.repeats);
            // A copy is as long as the first one, or for one from the grid, its loop.
            let copied = time_in(records, first, "for").unwrap_or(new.repeats);
            if long != copied {
                let bars = Bars::of_clip_at(records, *at);
                fields.push(format!("\"for\": {}", text(&bars.length(long))));
            }
        }
        ClipAt::Grid { row, .. } => fields.push(match row {
            RowAt::In(row) => format!("\"row\": {}", text(&names.row(*row))),
            RowAt::Free(_) | RowAt::New(_) => "\"row\": true".into(),
        }),
    }
    if records.name(first) != Some(new.name.as_str()) {
        fields.push(format!("\"name\": {}", text(&new.name)));
    }
    let clips = records.of(Kind::Clip).map(|(clip, _)| clip);
    if clips.filter(|clip| on_the_track(*clip)).any(is_under) {
        fields.push("\"over\": true".into());
    }
    Some((first, format!("{{{}}}", fields.join(", "))))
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
        // It keeps what it found, so it's taken whole.
        if let Act::Stretch(stretch) = self {
            return stretch.put(draft).map(Act::Stretch);
        }
        match &self {
            Act::Set(changes) => {
                // They move all at once, so two that change places don't remove each other.
                let moves: Vec<(Id, Ticks)> = changes
                    .iter()
                    .filter_map(|c| Some((c.thing.id, c.moves_a_mark()?)))
                    .collect();
                draft.move_marks(&moves)?;
                for change in changes.iter().filter(|change| !change.same) {
                    if change.moves_a_mark().is_none() {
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
                let like = copy_of(draft.records(), &clip.is);
                let id = draft.put_clip(clip.is.clone())?.clip;
                let in_a_new_row = draft.records().of(Kind::Row).count() > rows;
                return Ok(Act::Add(NewClip {
                    is: clip.is.clone(),
                    id: Some(id),
                    in_a_new_row,
                    like,
                    launch: clip.launch,
                }));
            }
            Act::Curve(diff) => diff.put(draft)?,
            Act::Doubled(doubled) => return doubled.put(draft).map(Act::Doubled),
            Act::Stretch(_)
            | Act::Cut(_)
            | Act::Recorded(_)
            | Act::Imported(_)
            | Act::Copied(_)
            | Act::Mark(_)
            | Act::OffTheLines(_)
            | Act::Said(_)
            | Act::Bars(_)
            | Act::Shape(_) => {}
        }
        Ok(self)
    }

    /// The new clip that's to be launched, if it asks for that.
    pub fn to_launch(&self) -> Option<Id> {
        match self {
            Act::Add(clip) if clip.launch => clip.id,
            _ => None,
        }
    }

    /// What it did, in the song as it is after the whole edit.
    pub fn lines(&self, reading: &Reading, outcome: &Outcome, told: &mut Told) -> Vec<String> {
        let song = reading.song;
        let plays = |clip| {
            reading
                .room
                .is_some_and(|room| is_or_will_be(room.stage, clip))
        };
        let mut silent = |id: Id| match grid_clip(|id| song.get(id), id) {
            Some(clip) if !plays(clip) && told.unheard.insert(clip) => {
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
                let mut lines = vec![];
                for change in still {
                    lines.push(line(change));
                    let id = change.thing.id;
                    if id.kind() == Kind::Signature
                        && change.moves_a_mark().is_some()
                        && marks::cuts_a_bar_short(song, id)
                    {
                        lines.push(marks::SHORT_BAR.into());
                    }
                }
                lines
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
            Act::Doubled(doubled) => {
                let unheard = silent(doubled.clip);
                doubled.lines(reading, outcome, told, &unheard)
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
                let mut lines: Vec<String> = line.into_iter().collect();
                // A later step of the edit may have changed either of them.
                let like = there.zip(clip.like.as_ref()).filter(|(id, (first, _))| {
                    song.get(*first).is_some() && notes_of(song, *first) == notes_of(song, *id)
                });
                if let Some((_, (first, step))) = like {
                    told.same += 1;
                    if told.same <= MOST_SAME {
                        lines.push(format!(
                            "It has the same notes as {}. A copy makes that in one step, also in the same edit: {step}",
                            reading.names.with_id(*first)
                        ));
                    }
                }
                lines
            }
            Act::Curve(diff) => {
                let line = diff.line(reading);
                let line =
                    line.map(|line| line + &diff.changed_clip().map_or(String::new(), silent));
                line.into_iter().collect()
            }
            Act::Stretch(stretch) => {
                let line = stretch.line(reading);
                let line =
                    line.map(|line| line + &stretch.changed_clip().map_or(String::new(), silent));
                line.into_iter().collect()
            }
            Act::Cut(cut) => cut.lines(reading),
            Act::Recorded(done) => done.lines(reading),
            Act::Imported(done) => done.lines(reading),
            Act::Copied(done) => {
                let unheard = match done {
                    copy::Done::Clip { copy, .. } | copy::Done::Moved { clip: copy, .. }
                        if song.get(*copy).is_some() =>
                    {
                        match silent(*copy).is_empty() {
                            true => "",
                            false => ". It isn't heard until it's launched",
                        }
                    }
                    _ => "",
                };
                done.lines(reading, outcome, unheard)
            }
            Act::Mark(done) => done.lines(reading),
            Act::OffTheLines(ids) => marks::off_the_lines_said(reading, ids)
                .into_iter()
                .collect(),
            Act::Said(says) => vec![says.clone()],
            Act::Bars(done) => done.lines(reading, outcome),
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
    if thing.part == Some(Of::Field("code")) && !change.same {
        return players::new_code(reading, thing.id);
    }
    if (thing.id, thing.part) == (Id::SONG, Some(Of::Field(written::ABOUT))) {
        return written::says(reading.song, change.was_there, change.same);
    }
    let mut name = values::name(reading, thing);
    // An id alone doesn't say which sampler.
    if thing.id.kind() == Kind::Entry
        && let Some(place) = entries::place(reading, thing.id)
    {
        name = format!("{name} ({place})");
    }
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
    if let Some(kind) = &no.round
        && let Some(way) = round(reading, no)
    {
        return Refusal::new(capital(&kind.wrong(&way.join(" > "))), kind.fix());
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
        let mut name = reading.names.name(shown);
        // Only its sound input lets sound go round, so say so where it's a setting that's moved.
        if let Some(setting) = moved_delay(reading, &cables, id).filter(|_| !way.is_empty()) {
            name = format!("{name}.{setting}");
        }
        if way.last() != Some(&name) {
            way.push(name);
        }
    }
    let goes_back = |last: &String| *last == way[0] || last.starts_with(&format!("{}.", way[0]));
    if way.len() > 1 && !way.last().is_some_and(goes_back) {
        way.push(way[0].clone());
    }
    Some(way)
}

/// Which setting of this Delay one of the cables moves, if it is one.
fn moved_delay(reading: &Reading, cables: &[Id], id: Id) -> Option<String> {
    let info = info(reading.song, id).filter(|info| info.late_on_purpose)?;
    let into = cables.iter().find_map(|cable| {
        let cable = reading.song.get(*cable)?;
        let goes_there = cable.get("to")?.id()? == id && cable.get("amount").is_some();
        goes_there.then(|| cable.get("into")?.text())?
    });
    into.filter(|into| info.setting(into).is_some())
        .map(String::from)
}

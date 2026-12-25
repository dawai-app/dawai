//! Tempos and signatures at a bar of the song, and what a change of signature does to what began on a bar line.
use super::step::{Fields, needed, only};
use super::{Making, from_draft, values};
use crate::Refusal;
use crate::about::{counted, shown_name, time_in};
use crate::look::values::Reading;
use crate::names::{Of, Thing};
use serde_json::Value as Json;
use song::{Id, Kind, Records, Value};
use time::{TICKS_PER_QUARTER, Ticks};

/// The most clips and sections that a line names.
const NAMED: usize = 4;

const TEMPO: &str = "Use {\"add\": \"tempo\", \"at\": \"33|1\", \"bpm\": 128}";
const SIGNATURE: &str = "Use {\"add\": \"signature\", \"at\": \"33|1\", \"is\": \"7/8\"}";

/// What's said of a tempo or a signature that was added or removed. It's written after the whole edit, when a later step
/// may have given it a tempo to glide to, or counted the bars anew.
pub enum Done {
    Put {
        id: Id,
        /// What the one that was here already was, if there was one, and whether that glided.
        was: Option<(String, bool)>,
        /// What counted here before.
        before: String,
    },
    Removed {
        kind: Kind,
        at: Ticks,
        what: String,
    },
}

pub fn add(draft: &mut Making, kind: Kind, fields: &Fields) -> Result<Done, Refusal> {
    let (word, value, example, all): (_, _, _, &[&str]) = match kind {
        Kind::Tempo => ("tempo", "bpm", TEMPO, &["add", "at", "bpm", "then"]),
        _ => ("signature", "is", SIGNATURE, &["add", "at", "is"]),
    };
    only(fields, "add", all)?;
    let is_given = |name: &str| fields.get(name).filter(|value| !value.is_null());
    if is_given("at").is_none() {
        let wrong = format!("A {word} needs a place");
        return Err(Refusal::new(wrong, example));
    }
    let to = is_given(value)
        .ok_or_else(|| Refusal::new(format!("A {word} needs \"{value}\""), example))?;
    let (at, mut set, there, before) = {
        let reading = draft.reading();
        let at = reading
            .names
            .bars()
            .read_place(needed(fields, "at", example)?)?;
        let part = match kind {
            Kind::Tempo => Of::Field("bpm"),
            _ => Of::Signature,
        };
        let mut set = read(&reading, kind, part, value, to)?;
        if let Some(then) = is_given("then") {
            set.extend(read(&reading, kind, Of::Field("then"), "then", then)?);
        }
        if at == Ticks(0) {
            return Err(at_the_start(kind, to));
        }
        let mut marks = reading.song.of(kind).map(|(id, _)| id);
        let there = marks.find(|id| time_in(reading.song, *id, "at") == Some(at));
        let before = match there {
            Some(id) => shown(reading.song, id),
            None => counts_at(&reading, kind, at),
        };
        let there = there.map(|id| (id, shown(reading.song, id), glides(reading.song, id)));
        (at, set, there, before)
    };
    if kind == Kind::Tempo && there.is_none() && is_given("then").is_none() {
        set.push(("then".into(), Some("hold".into())));
    }
    let fields = kind.info().fields.iter().filter_map(|field| {
        let to = set.iter().find(|(name, _)| name == field.name)?;
        Some((field.name, to.1.clone()?))
    });
    let fields: Vec<(&'static str, Value)> = fields.collect();
    let id = from_draft(draft, |draft| draft.put_mark(kind, at, fields))?;
    Ok(Done::Put {
        id,
        was: there.map(|(_, was, glided)| (was, glided)),
        before,
    })
}

/// The song's own limits, read as `set` reads them.
fn read(
    reading: &Reading,
    kind: Kind,
    part: Of,
    name: &str,
    to: &Json,
) -> Result<values::Fields, Refusal> {
    let text = values::text_of(to).ok_or_else(|| values::one_value(&format!("\"{name}\"")))?;
    let thing = Thing {
        id: Id::new(kind, 0),
        part: Some(part),
    };
    values::read(reading, thing, to).map_err(|no| match part {
        Of::Signature => no,
        _ => Refusal::new(format!("\"{text}\" can't be \"{name}\""), no.fix),
    })
}

/// The one at the start is set, not added.
pub fn at_the_start(kind: Kind, to: &Json) -> Refusal {
    let (word, setting) = match kind {
        Kind::Tempo => ("tempo", "song.tempo"),
        _ => ("signature", "song.signature"),
    };
    Refusal::new(
        format!("The song has a {word} at its start already"),
        format!("Use {{\"set\": {{\"{setting}\": {to}}}}}"),
    )
}

/// What taking this one away will be said with. The one at the start stays.
pub fn removed(reading: &Reading, id: Id) -> Done {
    Done::Removed {
        kind: id.kind(),
        at: time_in(reading.song, id, "at").unwrap_or_default(),
        what: shown(reading.song, id),
    }
}

/// `128`, or `7/8`.
fn shown(records: &Records, id: Id) -> String {
    let field = |name| records.value(id, name).map(|value| value.to_string());
    match id.kind() {
        Kind::Signature => {
            let (top, bottom) = (field("top"), field("bottom"));
            format!("{}/{}", top.unwrap_or_default(), bottom.unwrap_or_default())
        }
        _ => field("bpm").unwrap_or_default(),
    }
}

/// `128 bpm`, or `7/8`.
fn said(kind: Kind, what: &str) -> String {
    match kind {
        Kind::Tempo => format!("{what} bpm"),
        _ => what.into(),
    }
}

/// `the tempo of 128 bpm (b7)`.
pub fn called(records: &Records, id: Id) -> String {
    let what = said(id.kind(), &shown(records, id));
    match id.kind() {
        Kind::Tempo => format!("the tempo of {what} ({id})"),
        _ => format!("the signature {what} ({id})"),
    }
}

/// What counts at a place: the signature there, or how fast it is just then, also in the middle of a glide.
fn counts_at(reading: &Reading, kind: Kind, at: Ticks) -> String {
    if kind == Kind::Signature {
        return crate::places::Bars::of_clip_at(reading.song, at).signature();
    }
    let map = stage::time_map(reading.song);
    let seconds = map.seconds(Ticks(at.0 + 1)).0 - map.seconds(at).0;
    let bpm = 60.0 / (seconds * TICKS_PER_QUARTER as f64);
    let bpm = (bpm * 10.0).round() / 10.0;
    bpm.to_string()
}

fn glides(records: &Records, id: Id) -> bool {
    let then = records.value(id, "then");
    then.as_ref().and_then(Value::text) == Some("line")
}

/// The signature changes, in order: where, and how long a bar is from there.
pub fn signatures(records: &Records) -> Vec<(Ticks, i64)> {
    let all = records.of(Kind::Signature).filter_map(|(_, record)| {
        let whole = |field| record.get(field).and_then(Value::whole);
        let bar = whole("top")? * 4 * TICKS_PER_QUARTER / whole("bottom")?;
        Some((record.get("at")?.time()?, bar))
    });
    let mut all: Vec<(Ticks, i64)> = all.collect();
    all.sort();
    all
}

fn is_on_a_bar_line(signatures: &[(Ticks, i64)], at: Ticks) -> bool {
    let last = signatures.iter().rev().find(|(from, _)| *from <= at);
    last.is_some_and(|(from, bar)| (at.0 - from.0) % bar == 0)
}

/// Whether the bar before this signature ends early for it.
pub fn cuts_a_bar_short(records: &Records, id: Id) -> bool {
    let Some(at) = time_in(records, id, "at") else {
        return false;
    };
    let mut before = signatures(records);
    before.retain(|(from, _)| *from < at);
    !before.is_empty() && !is_on_a_bar_line(&before, at)
}

pub const SHORT_BAR: &str = "It begins a new bar, so the bar before it is short";

/// The clips and sections that began on a bar line with the signatures there were, and don't with those there are.
pub fn off_the_lines(records: &Records, was: &[(Ticks, i64)]) -> Vec<Id> {
    let is = signatures(records);
    if is == was {
        return vec![];
    }
    let all = [Kind::Clip, Kind::Section].into_iter();
    let all = all.flat_map(|kind| records.of(kind).map(|(id, _)| id));
    let off = all.filter(|id| {
        let at = time_in(records, *id, "at");
        at.is_some_and(|at| is_on_a_bar_line(was, at) && !is_on_a_bar_line(&is, at))
    });
    off.collect()
}

/// `3 clips and a section don't begin on a bar line any more: Bass@37|3 …`, with the places they have now. Nothing is moved.
pub fn off_the_lines_said(reading: &Reading, ids: &[Id]) -> Option<String> {
    let records = reading.song;
    let is = signatures(records);
    // A later step may have taken one away, or put it on a line again.
    let mut still: Vec<(Kind, Ticks, Id)> = ids
        .iter()
        .filter_map(|id| Some((id.kind(), time_in(records, *id, "at")?, *id)))
        .filter(|(_, at, _)| !is_on_a_bar_line(&is, *at))
        .collect();
    still.sort_by_key(|(kind, at, id)| (*kind != Kind::Clip, *at, *id));
    if still.is_empty() {
        return None;
    }
    let how_many = |kind, noun: &str| match still.iter().filter(|one| one.0 == kind).count() {
        0 => None,
        1 => Some(format!("a {noun}")),
        n => Some(counted(n, noun)),
    };
    let sorts = [
        how_many(Kind::Clip, "clip"),
        how_many(Kind::Section, "section"),
    ];
    let sorts: Vec<String> = sorts.into_iter().flatten().collect();
    let sorts = crate::about::capital(&sorts.join(" and "));
    let mut names: Vec<String> = still
        .iter()
        .take(NAMED)
        .map(|(kind, at, id)| {
            let place = reading.names.bars().place(*at);
            let track = records.get(*id).and_then(song::Record::owner);
            match (kind, track) {
                (Kind::Clip, Some(track)) => {
                    format!("{}@{place}", reading.names.name(track))
                }
                _ => format!("{} at {place}", shown_name(records, *id)),
            }
        })
        .collect();
    if still.len() > NAMED {
        names.push(format!("{} more", still.len() - NAMED));
    }
    let names = match names.split_last() {
        Some((last, first)) if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => names.concat(),
    };
    let does = if still.len() == 1 { "doesn't" } else { "don't" };
    Some(format!(
        "{sorts} {does} begin on a bar line any more: {names}"
    ))
}

impl Done {
    pub fn lines(&self, reading: &Reading) -> Vec<String> {
        let records = reading.song;
        let place = |at| reading.names.bars().place(at);
        let (id, was, before) = match self {
            Done::Removed { kind, at, what } => {
                let what = said(*kind, what);
                let now = said(*kind, &counts_at(reading, *kind, *at));
                let word = match kind {
                    Kind::Tempo => "tempo of",
                    _ => "signature",
                };
                let at = place(*at);
                return vec![format!(
                    "Removed the {word} {what} at {at}. It's {now} there now"
                )];
            }
            Done::Put { id, was, before } => (*id, was, before),
        };
        let Some(at) = time_in(records, id, "at") else {
            return vec![];
        };
        let (kind, here) = (id.kind(), place(at));
        let what = said(kind, &shown(records, id));
        let is_gliding = glides(records, id);
        let mut tempos: Vec<(Ticks, Id)> = records
            .of(Kind::Tempo)
            .filter_map(|(one, _)| Some((time_in(records, one, "at")?, one)))
            .collect();
        tempos.sort();
        let next = tempos.iter().find(|(from, _)| *from > at);
        let next = next.filter(|_| is_gliding).map(|(from, next)| {
            let to = said(kind, &shown(records, *next));
            format!(", gliding to {to} at {}", place(*from))
        });
        let next = next.unwrap_or_default();
        let mut lines = match was {
            None => {
                let before = said(kind, before);
                let word = match kind {
                    Kind::Tempo => "a tempo of",
                    _ => "the signature",
                };
                vec![format!(
                    "Added {word} {what} ({id}) at {here}{next}. It was {before} there"
                )]
            }
            Some((was, glided)) => {
                let word = match kind {
                    Kind::Tempo => "tempo",
                    _ => "signature",
                };
                let from = format!("The {word} from {here}");
                let is = shown(records, id);
                vec![match (*was != is, *glided != is_gliding) {
                    (true, _) => {
                        format!("{from} is {what} now{next}. It was {}", said(kind, was))
                    }
                    (false, true) if is_gliding => format!("{from} glides now{next}"),
                    (false, true) => format!("{from} holds now"),
                    (false, false) => format!("{from} is {what} already"),
                }]
            }
        };
        if kind == Kind::Tempo {
            if is_gliding && next.is_empty() {
                lines.push(format!(
                    "It has no later tempo to glide to, so it stays at {what} until you add one"
                ));
            }
            let last = tempos.iter().rev().find(|(from, _)| *from < at);
            if let Some((from, one)) = last
                && was.is_none()
                && glides(records, *one)
            {
                lines.push(format!("The tempo from {} glides to it", place(*from)));
            }
        } else if was.is_none() && cuts_a_bar_short(records, id) {
            lines.push(SHORT_BAR.into());
        }
        lines
    }
}

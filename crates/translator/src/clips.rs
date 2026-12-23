//! What each track plays, and where in the song its clips are.
use crate::values::at;
use engine::{Note, NoteId, Pattern};
use song::{Id, Kind, Records, Value};
use std::collections::HashMap;
use std::sync::Arc;
use time::Ticks;

/// What one track plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Plays {
    /// Its clips on the timeline.
    #[default]
    Timeline,
    /// One clip, round and round, from where in the song it began. One that isn't on this track any more is silent.
    Clip {
        clip: Id,
        began: Ticks,
    },
    Nothing,
}

/// What each track plays. One that isn't here plays the timeline.
pub type Playing = HashMap<Id, Plays>;

/// Where in the song a clip plays, and how it goes round.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub clip: Id,
    pub from: Ticks,
    pub to: Option<Ticks>,
    pub round: Ticks,
    pub into: Ticks,
}

impl Span {
    pub fn pattern(self, notes: Arc<[Note]>) -> Pattern {
        Pattern {
            from: self.from,
            to: self.to,
            round: self.round,
            into: self.into,
            notes,
        }
    }
}

/// The clips a track plays, in order.
pub(crate) fn spans(records: &Records, track: Id, plays: Plays) -> Vec<Span> {
    let span = |clip: Id, from: Option<Ticks>| {
        let record = records.get(clip)?;
        let round = at(record, "loop")?;
        // It can be past the end of the loop, and then counts round.
        let into = Ticks(at(record, "from")?.0.rem_euclid(round.0));
        let (from, to) = match from {
            Some(began) => (began, None),
            None => {
                let from = at(record, "at")?;
                (from, Some(Ticks(from.0 + at(record, "for")?.0)))
            }
        };
        Some(Span {
            clip,
            from,
            to,
            round,
            into,
        })
    };
    match plays {
        Plays::Nothing => vec![],
        Plays::Clip { clip, began } => {
            let here = clip.kind() == Kind::Clip
                && records.get(clip).is_some_and(|r| r.owner() == Some(track));
            span(clip, Some(began))
                .filter(|_| here)
                .into_iter()
                .collect()
        }
        Plays::Timeline => {
            // A clip of the grid has no place on the timeline.
            let clips = records.naming_of(track, Kind::Clip);
            let mut spans: Vec<Span> = clips.filter_map(|clip| span(clip, None)).collect();
            spans.sort_by_key(|span| span.from);
            spans
        }
    }
}

/// The notes of a clip, in order, without those past the end of its loop.
pub(crate) fn notes(records: &Records, clip: Id) -> Option<Arc<[Note]>> {
    let end = at(records.get(clip)?, "loop")?;
    let mut notes = vec![];
    for id in records.naming_of(clip, Kind::Note) {
        let record = records.get(id)?;
        let start = at(record, "at")?;
        if start < end {
            let whole = |field| u8::try_from(record.get(field).and_then(Value::whole)?).ok();
            notes.push(Note {
                id: NoteId(id.number()),
                at: start,
                long: at(record, "len")?,
                key: whole("pitch")?,
                velocity: whole("vel")?,
            });
        }
    }
    notes.sort_by_key(|note| (note.at, note.key));
    Some(notes.into())
}

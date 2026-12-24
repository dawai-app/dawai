//! What each track plays, and where in the song its clips are.
use crate::values::at;
use engine::{Clock, Note, Pattern};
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
    /// One clip, round and round, since this running tick of whoever plays it. That can be before its first one. A clip that isn't
    /// on this track any more is silent.
    Clip {
        clip: Id,
        since: Ticks,
    },
    Nothing,
}

/// What each track plays. One that isn't here plays the timeline.
pub type Playing = HashMap<Id, Plays>;

/// Where a clip plays, and how it goes round.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub clip: Id,
    /// A launched one goes by the running clock, so it plays on evenly whatever the song does.
    pub counts: Clock,
    pub from: Ticks,
    pub to: Option<Ticks>,
    pub round: Ticks,
    pub into: Ticks,
}

impl Span {
    pub fn pattern(self, notes: Arc<[Note]>) -> Pattern {
        Pattern {
            counts: self.counts,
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
        let (counts, from, to) = match from {
            Some(since) => (Clock::Running, since, None),
            None => {
                let from = at(record, "at")?;
                let to = Ticks(from.0 + at(record, "for")?.0);
                (Clock::Song, from, Some(to))
            }
        };
        Some(Span {
            clip,
            counts,
            from,
            to,
            round,
            into,
        })
    };
    match plays {
        Plays::Nothing => vec![],
        Plays::Clip { clip, since } => {
            let here = clip.kind() == Kind::Clip
                && records.get(clip).is_some_and(|r| r.owner() == Some(track));
            span(clip, Some(since))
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

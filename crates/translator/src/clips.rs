//! What each track plays, and where in the song its clips are.
use crate::performed::Given;
use crate::values::at;
use engine::{Clock, Note, Pattern};
use song::{Id, Kind, Records, Value};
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

impl Span {
    /// The same, with what a player gives for one time round in its place. If the clip goes round otherwise by now, that has no
    /// place in it.
    pub fn with(self, given: &Given, written: Arc<[Note]>) -> Vec<Pattern> {
        let phase = |at: Ticks| (at.0 - self.from.0 + self.into.0).rem_euclid(self.round.0);
        let ends = self.to.unwrap_or(Ticks(i64::MAX));
        let from = given.from.max(self.from);
        let to = Ticks(given.from.0 + given.long.0).min(ends);
        if given.long != self.round || phase(given.from) != 0 || from >= to {
            return vec![self.pattern(written)];
        }
        let its = Span {
            from,
            to: Some(to),
            into: Ticks(from.0 - given.from.0),
            ..self
        };
        let [before, after] = self.around(from, to);
        let mut all = vec![];
        all.extend(before.map(|before| before.pattern(written.clone())));
        all.push(its.pattern(given.notes.clone()));
        all.extend(after.map(|after| after.pattern(written)));
        all
    }

    /// What's written, but for the stretches where these are heard.
    pub fn without(self, given: &[&Given], written: Arc<[Note]>) -> Vec<Pattern> {
        let mut left = vec![self];
        for one in given {
            let end = Ticks(one.from.0 + one.long.0);
            let around = left
                .into_iter()
                .flat_map(|span| span.around(one.begins, end));
            left = around.flatten().collect();
        }
        let left = left.into_iter();
        left.map(|span| span.pattern(written.clone())).collect()
    }

    /// The part of it before one tick, and the part from another on.
    fn around(self, from: Ticks, to: Ticks) -> [Option<Span>; 2] {
        let ends = self.to.unwrap_or(Ticks(i64::MAX));
        let before = Span {
            to: Some(from.min(ends)),
            ..self
        };
        let to = to.max(self.from);
        let gone = to.0 - self.from.0 + self.into.0;
        let after = Span {
            from: to,
            into: Ticks(gone.rem_euclid(self.round.0)),
            ..self
        };
        [
            (self.from < from).then_some(before),
            (to < ends).then_some(after),
        ]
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
            // One that goes on past an end that's set for the song is cut there, as if it ended there itself.
            None => {
                let (from, to) = records.plays_at(clip)?;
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
pub fn notes(records: &Records, clip: Id) -> Option<Arc<[Note]>> {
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

/// The notes that a track's clips have written from one tick to before another, by the clock that they go by. `at` counts from the
/// first, and each is as long as it's written.
pub fn notes_between(
    records: &Records,
    track: Id,
    plays: Plays,
    (from, to): (Ticks, Ticks),
) -> Vec<Note> {
    let mut all = vec![];
    for span in spans(records, track, plays) {
        let Some(notes) = notes(records, span.clip) else {
            continue;
        };
        let (start, end) = (from.max(span.from), span.to.map_or(to, |end| end.min(to)));
        let zero = span.from.0 - span.into.0;
        let mut began = zero + (start.0 - zero).div_euclid(span.round.0) * span.round.0;
        while began < end.0 {
            let place = |note: &Note| Ticks(began + note.at.0);
            let here = notes
                .iter()
                .filter(|note| (start..end).contains(&place(note)));
            all.extend(here.map(|note| Note {
                at: Ticks(place(note).0 - from.0),
                ..*note
            }));
            began += span.round.0;
        }
    }
    all.sort_by_key(|note| (note.at, note.key));
    all
}

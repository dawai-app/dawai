//! What a person or an agent does with the notes of a clip. A note with the same start and pitch is the same note: it keeps its
//! id, so someone else's change to another note is never in the way.
use super::{Deed, SongDraft, refuse};
use crate::{Id, Kind, Record, Records, Refusal, Step, Value, Why};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewNote {
    pub at: Ticks,
    pub pitch: i64,
    pub len: Ticks,
    pub vel: i64,
}

/// These notes, and no others: in the whole clip, or among those that start from the first of these moments until just before
/// the other.
#[derive(Clone, Debug)]
pub struct ReplaceNotes {
    pub clip: Id,
    pub stretch: Option<(Ticks, Ticks)>,
    pub notes: Vec<NewNote>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveNote {
    pub id: Id,
    pub at: Ticks,
    pub pitch: i64,
}

/// A drum goes to another note, and its hits in every clip on its track with it.
#[derive(Clone, Debug)]
pub struct MoveRow {
    /// Everything that says which note it's on, such as `set.note` of the row, and the lowest and highest note of its Notes box.
    /// The song doesn't know which those are, so whoever asks says it. They're all on the same note now.
    pub settings: Vec<(Id, String)>,
    pub to: i64,
}

/// By start and pitch, which is what makes a note the same one.
type ByPlace = BTreeMap<(Ticks, i64), Id>;

fn notes(records: &Records, clip: Id) -> ByPlace {
    let all = records.naming_of(clip, Kind::Note);
    let all = all.filter_map(|id| Some((place(records.get(id)?)?, id)));
    all.collect()
}

fn place(note: &Record) -> Option<(Ticks, i64)> {
    Some((note.get("at")?.time()?, note.get("pitch")?.whole()?))
}

impl SongDraft<'_> {
    pub fn replace_notes(&mut self, change: ReplaceNotes) -> Result<(), Refusal> {
        self.whole(|draft| {
            let ReplaceNotes { clip, stretch, .. } = change;
            let is_in = |at: Ticks| stretch.is_none_or(|(from, until)| (from..until).contains(&at));
            if !change.notes.iter().all(|note| is_in(note.at)) {
                return refuse(
                    "a note isn't in the stretch that's replaced",
                    "Choose a longer stretch, or leave that note out",
                    Why::NotAllowed,
                    clip,
                );
            }
            let there = draft.notes_of(clip)?;
            let new: BTreeSet<_> = change.notes.iter().map(|n| (n.at, n.pitch)).collect();
            for (place, id) in there {
                if is_in(place.0) && !new.contains(&place) {
                    draft.step(Step::Remove(id))?;
                }
            }
            draft.put_in(clip, change.notes)
        })
    }

    /// Adds notes. One where there's a note already gives that its length and velocity.
    pub fn put_notes(&mut self, clip: Id, notes: Vec<NewNote>) -> Result<(), Refusal> {
        self.whole(|draft| draft.put_in(clip, notes))
    }

    /// Moves notes, each within its clip and all at once, so they never take each other's place. What else is where they go
    /// makes way.
    pub fn move_notes(&mut self, moves: &[MoveNote]) -> Result<(), Refusal> {
        self.whole(|draft| {
            let moving: BTreeSet<Id> = moves.iter().map(|to| to.id).collect();
            let mut clips: BTreeMap<Id, ByPlace> = BTreeMap::new();
            for MoveNote { id, at, pitch } in moves.iter().copied() {
                let note = draft.records().get(id);
                let clip = note.filter(|_| id.kind() == Kind::Note);
                let Some(clip) = clip.and_then(Record::owner) else {
                    let (wrong, fix) = (format!("there's no note {id}"), "Name one that's there");
                    return refuse(wrong, fix, Why::NotThere, id);
                };
                let there = clips.entry(clip);
                let there = there.or_insert_with(|| notes(draft.records(), clip));
                let other = there.remove(&(at, pitch));
                if let Some(other) = other.filter(|other| !moving.contains(other)) {
                    draft.step(Step::Remove(other))?;
                }
                draft.set_fields(id, [("at", Value::Time(at)), ("pitch", pitch.into())])?;
            }
            Ok(())
        })
    }

    pub fn move_row(&mut self, change: MoveRow) -> Result<(), Refusal> {
        self.larger(|draft| {
            let MoveRow { settings, to } = change;
            let records = draft.records();
            let on = |(id, field): &(Id, String)| records.value(*id, field)?.whole();
            let first = settings.first().and_then(|first| {
                let track = records.track_of(first.0)?;
                Some((track, on(first)?))
            });
            let Some((track, from)) = first else {
                return refuse(
                    "nothing says which note that row is on",
                    "Name the row, and the setting that has its note",
                    Why::NotThere,
                    settings.first().map_or(Id::SONG, |(id, _)| *id),
                );
            };
            let is_other = |one: &&(Id, String)| {
                on(one) != Some(from) || records.track_of(one.0) != Some(track)
            };
            if let Some((other, field)) = settings.iter().find(is_other) {
                return refuse(
                    format!("{field} of {other} isn't on the same note of the same track"),
                    "Only name what has the row's note now",
                    Why::NotAllowed,
                    *other,
                );
            }
            if let Some((other, is_there, has_one_note)) =
                other_drum(records, track, &settings, (from, to))
            {
                let along = "another drum is on the same note, so its hits would go along";
                let (wrong, fix) = match (is_there, has_one_note) {
                    (true, _) => (
                        "another drum is on that note already",
                        "Move that one first, or choose another note",
                    ),
                    (_, true) => (along, "Name that one's settings too, to move both"),
                    // Naming it would put all of its notes on this one.
                    _ => (along, "Change which notes that one plays first"),
                };
                return refuse(wrong, fix, Why::InTheWay, other);
            }
            let deed = Deed::MovedDrums {
                settings: settings.clone(),
                from,
                to,
            };
            if to == from {
                return Ok(((), deed));
            }
            let clips = records.naming_of(track, Kind::Clip);
            let clips =
                clips.filter(|clip| records.get(*clip).and_then(Record::owner) == Some(track));
            let hits = clips.flat_map(|clip| notes(records, clip));
            let hits = hits.filter(|((_, pitch), _)| *pitch == from);
            let hits = hits.map(|((at, _), id)| MoveNote { id, at, pitch: to });
            let hits: Vec<MoveNote> = hits.collect();
            for (id, field) in settings {
                draft.step(Step::set(id, field, to))?;
            }
            draft.move_notes(&hits)?;
            Ok(((), deed))
        })
    }

    fn notes_of(&self, clip: Id) -> Result<ByPlace, Refusal> {
        match self.records().get(clip) {
            Some(_) if clip.kind() == Kind::Clip => Ok(notes(self.records(), clip)),
            _ => refuse(
                format!("there's no clip {clip}"),
                "Name a clip that's there",
                Why::NotThere,
                clip,
            ),
        }
    }

    /// Of two in one place, the later one given counts.
    fn put_in(&mut self, clip: Id, new: Vec<NewNote>) -> Result<(), Refusal> {
        let mut there = self.notes_of(clip)?;
        for NewNote {
            at,
            pitch,
            len,
            vel,
        } in new
        {
            let (len, vel) = (Value::Time(len), Value::from(vel));
            if let Some(id) = there.get(&(at, pitch)) {
                self.set_fields(*id, [("len", len), ("vel", vel)])?;
                continue;
            }
            let id = self.new_id(Kind::Note);
            let fields = [
                ("in", clip.into()),
                ("at", Value::Time(at)),
                ("pitch", pitch.into()),
                ("len", len),
                ("vel", vel),
            ];
            self.step(Step::make(id, fields))?;
            there.insert((at, pitch), id);
        }
        Ok(())
    }

    /// Only what's different, so what stays as it was isn't changed.
    pub(super) fn set_fields(
        &mut self,
        id: Id,
        fields: impl IntoIterator<Item = (&'static str, Value)>,
    ) -> Result<(), Refusal> {
        for (field, to) in fields {
            if self.records().value(id, field).as_ref() != Some(&to) {
                self.step(Step::set(id, field, to))?;
            }
        }
        Ok(())
    }
}

/// Another drum on this track that these hits would come to, or that would lose its own with them, whether it's the first, and
/// whether it has only one note. It's anything of the same kind as what moves: a line of such a list, or a node of that type,
/// with its note in the same settings. If those are a lowest and a highest note, it has all between them. One that has both
/// notes anyway, such as a layer over the whole kit, goes on as it did.
fn other_drum(
    records: &Records,
    track: Id,
    moving: &[(Id, String)],
    (from, to): (i64, i64),
) -> Option<(Id, bool, bool)> {
    let ids: BTreeSet<Id> = moving.iter().map(|(id, _)| *id).collect();
    let like = |id: Id| records.value(id, "list").or(records.value(id, "is"));
    ids.iter().find_map(|id| {
        let fields = moving.iter().filter(|(of, _)| of == id);
        let fields: Vec<&String> = fields.map(|(_, field)| field).collect();
        let others = records.of(id.kind()).map(|(other, _)| other);
        let mut others = others.filter(|other| {
            !ids.contains(other)
                && like(*other) == like(*id)
                && records.track_of(*other) == Some(track)
        });
        others.find_map(|other| {
            let notes = fields.iter();
            let notes = notes.filter_map(|field| records.value(other, field)?.whole());
            let notes: BTreeSet<i64> = notes.collect();
            let all = *notes.first()?..=*notes.last()?;
            let (is_there, goes_along) = (all.contains(&to), all.contains(&from));
            (is_there != goes_along).then_some((other, is_there, notes.len() == 1))
        })
    })
}

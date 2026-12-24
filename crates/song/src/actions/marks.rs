//! What stands along the whole song: tempos, signatures and sections. One that's put or moved where another of its kind is
//! takes its place.
use super::{SongDraft, refuse};
use crate::{Deed, Id, Kind, Record, Refusal, Step, Value, Why};
use std::collections::BTreeSet;
use time::Ticks;

const MARKS: [Kind; 3] = [Kind::Tempo, Kind::Signature, Kind::Section];

/// Every song has one of these at its start.
fn is_always_at_the_start(kind: Kind) -> bool {
    kind != Kind::Section
}

impl SongDraft<'_> {
    /// Puts a tempo, a signature or a section here, with all it needs but `at`. If there's one already, that gets these fields.
    /// The tempo and the signature at the start are never replaced.
    pub fn put_mark(
        &mut self,
        kind: Kind,
        at: Ticks,
        fields: Vec<(&'static str, Value)>,
    ) -> Result<Id, Refusal> {
        self.whole(|draft| {
            if !MARKS.contains(&kind) {
                let wrong = format!("a {kind} has no place along the song");
                let fix = "Use this for a tempo, a signature or a section";
                return refuse(wrong, fix, Why::NotAllowed, Id::SONG);
            }
            if let Some(there) = draft.marks_at(kind, at).first().copied() {
                draft.may_be_replaced(there, at)?;
                draft.set_fields(there, fields)?;
                return Ok(there);
            }
            let id = draft.new_id(kind);
            let at = ("at", Value::Time(at));
            draft.step(Step::make(id, fields.into_iter().chain([at])))?;
            Ok(id)
        })
    }

    /// Moves tempos, signatures and sections, all at once, so they never take each other's place.
    pub fn move_marks(&mut self, moves: &[(Id, Ticks)]) -> Result<(), Refusal> {
        self.larger(|draft| {
            let moving: BTreeSet<Id> = moves.iter().map(|(id, _)| *id).collect();
            for (id, to) in moves.iter().copied() {
                let is_mark = MARKS.contains(&id.kind());
                let mark = draft.records().get(id).filter(|_| is_mark);
                let Some(was) = mark.and_then(|mark| mark.get("at")?.time()) else {
                    return refuse(
                        format!("there's no tempo, signature or section {id}"),
                        "Name one that's there",
                        Why::NotThere,
                        id,
                    );
                };
                if was == to {
                    continue;
                }
                if was == Ticks(0) && is_always_at_the_start(id.kind()) {
                    return refuse(
                        format!("the {} at the start can't be moved", id.kind()),
                        "Put another one there, and set the one at the start",
                        Why::NotAllowed,
                        id,
                    );
                }
                for other in draft.marks_at(id.kind(), to) {
                    if !moving.contains(&other) {
                        draft.may_be_replaced(other, to)?;
                        draft.step(Step::Remove(other))?;
                    }
                }
                draft.step(Step::set(id, "at", Value::Time(to)))?;
            }
            let moved = moves.iter().map(|(id, _)| *id).collect();
            Ok(((), Deed::MovedMarks(moved)))
        })
    }

    fn marks_at(&self, kind: Kind, at: Ticks) -> Vec<Id> {
        let is_there = |mark: &Record| mark.get("at") == Some(&Value::Time(at));
        let all = self.records().of(kind);
        let all = all.filter(|(_, mark)| is_there(mark));
        all.map(|(id, _)| id).collect()
    }

    fn may_be_replaced(&self, there: Id, at: Ticks) -> Result<(), Refusal> {
        if at != Ticks(0) || !is_always_at_the_start(there.kind()) {
            return Ok(());
        }
        refuse(
            format!("the {} at the start can't be replaced", there.kind()),
            format!("Set {there} instead"),
            Why::InTheWay,
            there,
        )
    }
}

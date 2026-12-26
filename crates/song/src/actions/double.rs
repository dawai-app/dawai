//! Making a clip's loop twice as long, with a copy of it in the second half. "Clips" in plan/song-format.md has the rules.
use super::clips::{time_of, unfinished};
use super::curves::{CurveOf, as_kept, points, then};
use super::{Deed, NewCurve, NewNote, SongDraft, refuse};
use crate::{Id, Kind, LONGEST, Records, Refusal, Step, Timed, Value, Why};
use time::Ticks;

/// The most new notes and points in one go: each time doubles, so ten times would make a thousand of every one.
const MOST_NEW: usize = 5_000;

/// What was past the end of a clip's loop, where nobody heard it, and made way when the loop was doubled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastEnd {
    pub clip: Id,
    pub notes: usize,
    pub points: usize,
}

/// What becomes of a clip's notes.
#[derive(Default)]
struct Notes {
    /// Past the loop's end.
    gone: Vec<Id>,
    /// Those that rang past it, and how long they are now.
    cut: Vec<(Id, Ticks)>,
    new: Vec<NewNote>,
}

/// What becomes of the points of one curve.
struct Line {
    curve: Id,
    gone: Vec<Id>,
    /// The last point before the loop's end, and whether it still goes in a line to the next.
    last: Option<(Id, bool)>,
    new: Vec<Timed>,
}

impl Notes {
    fn of(records: &Records, clip: Id, end: i64) -> Notes {
        let mut all = Notes::default();
        for id in records.naming_of(clip, Kind::Note) {
            let Some(note) = records.get(id) else {
                continue;
            };
            let whole = |field| note.get(field).and_then(Value::whole);
            let times = (time_of(note, "at"), time_of(note, "len"));
            let ((Some(at), Some(long)), Some(pitch), Some(vel)) =
                (times, whole("pitch"), whole("vel"))
            else {
                continue; // an earlier step left it unfinished, so the edit is refused in the end
            };
            if at >= end {
                all.gone.push(id);
                continue;
            }
            // It has to end there in both halves, or the first would ring on into the second.
            let len = Ticks(long.min(end - at));
            if len.0 < long {
                all.cut.push((id, len));
            }
            let at = Ticks(at + end);
            all.new.push(NewNote {
                at,
                pitch,
                len,
                vel,
            });
        }
        all
    }
}

impl Line {
    /// Nothing for a curve that's empty, or whose node has no such setting: that stays as it is.
    fn of(records: &Records, curve: Id, end: i64) -> Option<Line> {
        let of = CurveOf::by(records.get(curve)?)?;
        let there = points(records, curve);
        if there.is_empty() {
            return None;
        }
        let timed = there.iter().map(|point| Timed {
            at: Ticks(point.at),
            value: point.value.clone(),
            line: point.line,
        });
        let round = NewCurve {
            node: of.node,
            setting: of.setting,
            points: timed.collect(),
        };
        let twice = records.curve_written_out(&round, Ticks(end), Ticks(0), Ticks(2 * end))?;
        let (stay, gone): (Vec<_>, Vec<_>) = there.iter().partition(|point| point.at < end);
        // Up to its last point the first half is right as it is, also where a point changes nothing.
        let last = stay.last().map(|point| (point.id, point.at));
        let is_later = |point: &Timed| last.is_none_or(|(_, at)| at < point.at.0);
        // One that isn't in what's written out only says that the value stays.
        let is_line = |at: i64| twice.iter().any(|point| point.at.0 == at && point.line);
        let new: Vec<Timed> = twice.iter().filter(|p| is_later(p)).cloned().collect();
        let last = last.filter(|_| !new.is_empty());
        Some(Line {
            curve,
            gone: gone.iter().map(|point| point.id).collect(),
            last: last.map(|(id, at)| (id, is_line(at))),
            new,
        })
    }
}

impl SongDraft<'_> {
    /// Makes a clip's loop twice as long, and its second half a copy of the first: notes and curves, but no players. It plays
    /// what it did. Where it is, how long it is and where in its loop it starts stay.
    ///
    /// What was past the loop's end makes way, or it would be heard again: [`Outcome::past_end`](crate::Outcome::past_end).
    pub fn double_loop(&mut self, clip: Id) -> Result<(), Refusal> {
        self.larger(|draft| {
            draft.repeats(clip)?;
            let records = draft.records();
            let end = records.get(clip).and_then(|clip| time_of(clip, "loop"));
            let Some(end) = end.filter(|end| *end > 0) else {
                return unfinished(clip);
            };
            if 2 * end > LONGEST {
                return refuse(
                    "that loop is too long to double",
                    "Make it shorter first",
                    Why::NotAllowed,
                    clip,
                );
            }
            let notes = Notes::of(records, clip, end);
            let curves = records.naming_of(clip, Kind::Curve);
            let lines = curves.filter_map(|curve| Line::of(records, curve, end));
            let lines: Vec<Line> = lines.collect();
            let new = notes.new.len() + lines.iter().map(|line| line.new.len()).sum::<usize>();
            if new > MOST_NEW {
                return refuse(
                    format!(
                        "doubling that loop makes {new} new notes and points, and {MOST_NEW} is the most in one go"
                    ),
                    "Copy a part of it instead",
                    Why::NotAllowed,
                    clip,
                );
            }
            let past_end = PastEnd {
                clip,
                notes: notes.gone.len(),
                points: lines.iter().map(|line| line.gone.len()).sum(),
            };
            draft.set_fields(clip, [("loop", Value::Time(Ticks(2 * end)))])?;
            for id in notes.gone {
                draft.step(Step::Remove(id))?;
            }
            for (id, len) in notes.cut {
                draft.set_fields(id, [("len", Value::Time(len))])?;
            }
            draft.put_notes(clip, notes.new)?;
            for line in lines {
                draft.double_line(line)?;
            }
            if past_end.notes + past_end.points > 0 {
                draft.past_end.push(past_end);
            }
            Ok(((), Deed::Doubled(clip)))
        })
    }

    fn double_line(&mut self, line: Line) -> Result<(), Refusal> {
        let of = self.records().get(line.curve).and_then(CurveOf::by);
        let setting = of.and_then(|of| self.curved(&of).ok());
        for id in line.gone {
            self.step(Step::Remove(id))?;
        }
        if let Some((id, is_line)) = line.last {
            self.set_fields(id, [("then", then(is_line))])?;
        }
        for point in line.new {
            let value = match &setting {
                Some(setting) => as_kept(setting, point.value),
                None => point.value,
            };
            self.new_point(line.curve, Timed { value, ..point })?;
        }
        Ok(())
    }
}

//! The song's own automation and fills, when bars are copied and it comes along. "Clips" in plan/song-format.md has the rules.
//!
//! All of it is read before anything is written, because the two places can overlap.
use super::bars::Line;
use super::clips::{CopyBars, is_a_stretch};
use super::curves::{CurveOf, as_kept, part_of};
use super::held::catches;
use super::{Ends, ReplaceStretch, SongDraft, Switched};
use crate::{Hold, Id, Records, Refusal, Timed, Value};
use time::Ticks;

/// Which of the song's own automation comes along when bars are copied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Along {
    /// None: only the clips are copied.
    #[default]
    Nothing,
    /// What's on the tracks that are copied.
    Tracks,
    /// All of it, also what's on no track, such as a macro's, and Master's.
    Song,
}

/// What's written once the clips are there.
#[derive(Default)]
pub(super) struct Lines {
    puts: Vec<ReplaceStretch>,
    /// A switch that's let go for this one tick, so that a fill is pressed again right after it.
    let_go: Vec<(Switched, Ticks)>,
}

impl Along {
    fn has(self, records: &Records, node: Id, tracks: &[Id]) -> bool {
        match self {
            Along::Nothing => false,
            Along::Tracks => {
                let track = records.track_of(node);
                track.is_some_and(|track| tracks.contains(&track))
            }
            Along::Song => true,
        }
    }
}

/// What a line does in these bars, from their first tick to their last, on its own: nothing in it depends on what's outside.
fn all_of(mut line: Line, from: i64, until: i64) -> Vec<Timed> {
    line.in_steps_at(from);
    line.in_steps_at(until);
    let mut part = part_of(&line.setting, &line.points, from, until);
    let last = until - 1;
    let (value, goes_on) = line.at(last);
    if goes_on && part.last().is_some_and(|point| point.at.0 < last) {
        part.push(Timed {
            at: Ticks(last),
            value,
            line: false,
        });
    }
    for point in &mut part {
        point.value = as_kept(&line.setting, point.value.clone());
        point.line &= point.at.0 < last;
    }
    if let Some(end) = part.last_mut() {
        end.line = false;
    }
    part
}

/// The stretch to write, and its points. A line between two whole numbers goes in steps, and cut by the copy it would take those
/// outside it at other moments. So there each step becomes a point, as when bars are put in.
fn with_steps_outside(
    line: Line,
    (from, until): (i64, i64),
    mut points: Vec<Timed>,
) -> (i64, i64, Vec<Timed>) {
    if !matches!(line.setting.holds, Hold::Whole { .. }) {
        return (from, until, points);
    }
    let before = line.points.iter().rfind(|point| point.at < from);
    let start = before
        .filter(|point| point.line)
        .map_or(from, |point| point.at + 1);
    let is_cut = line.at(until).1 && line.points.iter().all(|point| point.at != until);
    let next = line.points.iter().find(|point| point.at > until);
    let end = next.filter(|_| is_cut).map_or(until, |point| point.at);
    let mut steps = line;
    steps.in_steps_at(from);
    steps.in_steps_at(until);
    let mut outside = |from: i64, until: i64| {
        if from < until {
            points.extend(part_of(&steps.setting, &steps.points, from, until));
        }
    };
    outside(start, from);
    outside(until, end);
    points.sort_by_key(|point| point.at);
    (start, end, points)
}

/// The value that all of these have.
fn only_value(points: &[Timed]) -> Option<&Value> {
    let first = &points.first()?.value;
    let is_same = points.iter().all(|point| point.value == *first);
    is_same.then_some(first)
}

impl SongDraft<'_> {
    pub(super) fn lines_along(&self, copy: &CopyBars) -> Result<Lines, Refusal> {
        let mut found = Lines::default();
        if copy.along == Along::Nothing {
            return Ok(found);
        }
        is_a_stretch(copy.from, copy.until, Id::SONG)?;
        let (from, until, to) = (copy.from.0, copy.until.0, copy.to.0);
        let (by, end) = (to - from, to + until - from);
        let comes = |node| copy.along.has(self.records(), node, &copy.tracks);
        for (curve, line) in self.lines()? {
            let of = self.records().get(curve).and_then(CurveOf::by);
            let Some(of) = of.filter(|of| comes(of.node)) else {
                continue;
            };
            let old = line.clone();
            let there = all_of(line.clone(), to, end);
            let mut points = all_of(line, from, until);
            let value = only_value(&points);
            if value.is_some() && value == only_value(&there) {
                continue;
            }
            for point in &mut points {
                point.at.0 += by;
            }
            let (from, until, points) = with_steps_outside(old, (to, end), points);
            found.puts.push(ReplaceStretch {
                of,
                from: Ticks(from),
                until: Ticks(until),
                points,
                within: None,
                ends: Ends::AsBefore,
            });
        }
        for of in copy.fills.iter().filter(|of| comes(of.node)) {
            let all = catches(&self.held_points(of)?);
            let is_held = |at: i64| {
                let mut all = all.iter();
                all.any(|one| one.from <= at && one.until.is_none_or(|end| at < end))
            };
            let begins = |at: i64| all.iter().any(|one| one.from == at);
            // Held on both sides of an end of the copy, it would be one long catch.
            if begins(from) && to > 0 && is_held(to - 1) {
                found.let_go.push((of.clone(), Ticks(to - 1)));
            }
            if begins(end) && is_held(until - 1) {
                found.let_go.push((of.clone(), Ticks(end - 1)));
            }
        }
        Ok(found)
    }

    pub(super) fn put_lines(&mut self, lines: Lines) -> Result<(), Refusal> {
        for put in lines.puts {
            self.replace_stretch(put)?;
        }
        for (of, at) in lines.let_go {
            let off = Timed {
                at,
                value: false.into(),
                line: false,
            };
            let one_tick = (at, Ticks(at.0 + 1));
            self.put_held(&of, of.switch.clone(), vec![off], one_tick)?;
        }
        Ok(())
    }
}

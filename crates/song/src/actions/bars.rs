//! Bars that are put into the whole song, or taken out of it, so that everything after them moves along. "Larger actions" in
//! plan/song-format.md has the rules.
//!
//! The Clips grid stays as it is. Lines, which are the song's curves and its tempo, are worked out by themselves first, and only
//! then written: so all their points move at once.
use super::clips::{Span, time_of};
use super::curves::{CurveOf, Point, points as points_of, value_at};
use super::held::{catches, curve_of};
use super::{Deed, SongDraft, Switched, refuse};
use crate::nodes::Scale;
use crate::{
    Hold, Id, Kind, LONGEST, Refusal, Setting, Step, Timed, Value, Why, Written, few_points,
};
use std::collections::BTreeSet;
use time::{SignatureChange, TICKS_PER_QUARTER, TempoChange, Ticks, TimeMap};

/// Bars that a change put in at a place, or took out from there on: what was there, and everything after it, is that much later
/// now, or earlier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovedBars {
    pub at: Ticks,
    /// Below zero if they were taken out.
    pub by: Ticks,
    /// The bar that starts at the place, as bars were counted right then.
    pub bar: i64,
    /// How many, and below zero if they were taken out. It can't be worked out from `by` later, if a signature went with them.
    pub bars: i64,
}

impl MovedBars {
    /// The other way round.
    pub fn back(self) -> MovedBars {
        MovedBars {
            by: Ticks(-self.by.0),
            bars: -self.bars,
            ..self
        }
    }
}

/// What an undo of all of these moves.
pub(crate) fn all_back(moved: &[MovedBars]) -> impl Iterator<Item = MovedBars> {
    moved.iter().rev().map(|one| one.back())
}

/// Without what comes straight back where it was. A group that's started again and again would otherwise get a list that doubles
/// each time.
pub(crate) fn without_what_comes_back(
    moved: impl IntoIterator<Item = MovedBars>,
) -> Vec<MovedBars> {
    let mut left: Vec<MovedBars> = vec![];
    for one in moved {
        match left.pop_if(|last| last.back() == one) {
            Some(_) => {}
            None => left.push(one),
        }
    }
    left
}

/// A point of a line, or a tempo. A new one has no id yet.
#[derive(Clone, Debug, PartialEq)]
struct Spot {
    id: Option<Id>,
    at: i64,
    value: Value,
    line: bool,
}

/// What stays before a place, and what's from there on.
type Halves = (Vec<Spot>, Vec<Spot>);

/// A line of the song with all its points, in order. There's at least one.
#[derive(Clone)]
pub(super) struct Line {
    pub setting: Setting,
    pub points: Vec<Point>,
}

impl Line {
    pub fn at(&self, at: i64) -> (Value, bool) {
        value_at(&self.setting, &self.points, at)
    }

    /// A line between two whole numbers goes in steps. Cut in two it would take them at other moments, so where one is cut there
    /// (after its first point and before its last) each step becomes a point.
    pub fn in_steps_at(&mut self, cut: i64) {
        let next = self.points.partition_point(|point| point.at < cut);
        let is_whole = matches!(self.setting.holds, Hold::Whole { .. });
        let Some([from, to]) = next.checked_sub(1).and_then(|n| self.points.get(n..n + 2)) else {
            return;
        };
        if !is_whole || !from.line {
            return;
        }
        let ends = [from, to].map(|point| Timed {
            at: Ticks(point.at),
            value: point.value.clone(),
            line: point.line,
        });
        let id = from.id;
        let steps = few_points(&self.setting, &ends, 0.0);
        let steps = steps.into_iter().filter(|step| step.at < ends[1].at);
        let steps = steps.map(|step| Point {
            // Only the first of them is there already. See `Line::halves`.
            id,
            at: step.at.0,
            value: step.value,
            line: false,
        });
        let steps: Vec<Point> = steps.collect();
        self.points.splice(next - 1..next, steps);
    }

    fn halves(&self, at: i64) -> Halves {
        let mut known = BTreeSet::new();
        let spots = self.points.iter().map(|point| Spot {
            id: Some(point.id).filter(|id| known.insert(*id)),
            at: point.at,
            value: point.value.clone(),
            line: point.line,
        });
        let mut before: Vec<Spot> = spots.collect();
        let after = before.split_off(self.points.partition_point(|point| point.at < at));
        (before, after)
    }

    /// With a gap at `at`, in which it holds the value from just before. If a fill ends exactly there, that's the value from after
    /// the fill.
    fn with_gap(mut self, at: i64, long: i64, a_fill_ends: bool) -> Vec<Spot> {
        let is_there = self.points.iter().any(|point| point.at == at);
        if !is_there {
            self.in_steps_at(at);
        }
        let (value, goes_on) = self.at(at);
        let (mut all, mut after) = self.halves(at);
        // Before its first point a curve has that one's value anyway.
        let arrives = all.last().is_some_and(|last| last.line) && !after.is_empty();
        let stays = a_fill_ends && !all.is_empty() && after.first().is_some_and(|p| p.at == at);
        if stays && !after[0].line {
            all.push(after.remove(0));
        } else if stays || arrives {
            let line = false;
            let value = value.clone();
            all.push(Spot {
                id: None,
                at,
                value,
                line,
            });
        }
        if goes_on && !is_there {
            let line = true;
            all.push(Spot {
                id: None,
                at: at + long,
                value,
                line,
            });
        }
        all.extend(after.into_iter().map(|spot| Spot {
            at: spot.at + long,
            ..spot
        }));
        all
    }

    /// Without what's from `from` until just before `until`. What it had at `until` it has at the join, and what it had before
    /// that it still has up to there.
    fn without(mut self, from: i64, until: i64) -> Vec<Spot> {
        self.in_steps_at(until);
        let (value, line) = self.at(until);
        let is_there = self.points.iter().any(|point| point.at == from);
        let meets = |line: &Line| line.at(from).0 == value;
        if !(is_there && meets(&self)) {
            self.in_steps_at(from);
        }
        let first = self.points[0].value.clone();
        let (just_before, _) = self.at(from - 1);
        let meets = meets(&self);
        let (mut all, mut gone) = self.halves(from);
        let after = gone.split_off(gone.partition_point(|spot| spot.at < until));
        let has_more = !(gone.is_empty() && after.is_empty());
        let jumps = match all.last_mut() {
            None => from > 0 && first != value,
            Some(last) if last.line && has_more && !meets => {
                // It may be the very point that would go in.
                last.line = last.at < from - 1;
                last.line
            }
            Some(_) => false,
        };
        if jumps {
            all.push(Spot {
                id: None,
                at: from - 1,
                value: just_before,
                line: false,
            });
        }
        let next = after.first();
        let is_there = next.is_some_and(|next| next.at == until);
        let has_it_already = !line
            && match (all.last(), next) {
                (Some(last), _) if last.line && !has_more => true,
                (Some(last), _) => !last.line && last.value == value,
                (None, Some(next)) => next.value == value,
                (None, None) => false,
            };
        if !is_there && !has_it_already {
            all.push(Spot {
                id: gone.last().and_then(|spot| spot.id),
                at: from,
                value,
                line,
            });
        }
        all.extend(after.into_iter().map(|spot| Spot {
            at: spot.at - (until - from),
            ..spot
        }));
        all
    }
}

/// How the tempo goes between two marks: evenly, as a curve would for a setting like this.
fn as_a_setting() -> Setting {
    let holds = Kind::Tempo.info().field("bpm").map(|bpm| bpm.holds);
    Setting {
        id: "bpm",
        shown: None,
        holds: holds.expect("a tempo has one"),
        scale: Scale::Evenly,
        start: None,
        unit: "bpm",
        fast: false,
        amount: None,
        written: Written::default(),
        amount_written: Written::default(),
    }
}

/// A signature and where it starts, in ticks.
#[derive(Clone, Copy)]
struct Beats {
    at: i64,
    top: i64,
    bottom: i64,
}

impl Beats {
    fn bar(self) -> i64 {
        self.top * TICKS_PER_QUARTER * 4 / self.bottom
    }
}

impl SongDraft<'_> {
    /// Puts empty bars into the song at a bar line. Everything from there on goes later, also what stands exactly there. `long` is
    /// whole bars of the signature before the place.
    ///
    /// `fills` are the switches that are held for a moment, such as a stutter's, with what else is set then. They're never held in
    /// the gap: see [`SongDraft::hold_switch`]. Any other switch, such as a mute, is a line like every other.
    pub fn insert_bars(
        &mut self,
        at: Ticks,
        long: Ticks,
        fills: &[Switched],
    ) -> Result<(), Refusal> {
        self.larger(|draft| {
            let (signatures, bars) = draft.bars()?;
            let bar = bar_at(&bars, at)?;
            let before = signatures.iter().rfind(|one| one.at < at.0);
            let one_bar = before.unwrap_or(&signatures[0]).bar();
            if long.0 <= 0 || long.0 > LONGEST || long.0 % one_bar != 0 {
                return not_there(
                    "that isn't a number of whole bars",
                    format!(
                        "Give a length in bars. One is {} quarter notes there",
                        Ticks(one_bar).quarters()
                    ),
                );
            }
            let moved = MovedBars {
                at,
                by: long,
                bar,
                bars: long.0 / one_bar,
            };
            draft.moved_bars.push(moved);
            let (at, long) = (at.0, long.0);
            let mut ended = BTreeSet::new();
            let mut from_the_start = vec![];
            for of in fills {
                if at == 0 {
                    from_the_start.extend(draft.held_from_the_start(of)?);
                }
                draft.end_fill_at(of, at)?;
                let all = catches(&draft.held_points(of)?);
                if all.iter().any(|held| held.until == Some(at)) {
                    let settings = [&of.switch].into_iter().chain(&of.with);
                    let its = settings.filter_map(|s| curve_of(of, s).find(draft.records()));
                    ended.extend(its);
                }
            }
            for (curve, line) in draft.lines()? {
                let ends = ended.contains(&curve);
                draft.write_line(curve, line, |line| line.with_gap(at, long, ends))?;
            }
            for curve in from_the_start {
                let (at, value, line) = (Ticks(0), false.into(), false);
                draft.new_point(curve, Timed { at, value, line })?;
            }
            draft.write_tempos(|line| {
                let mut all = line.with_gap(at, long, false);
                if at == 0 {
                    // The one at the start stays there, and counts for the gap too.
                    let first = Spot {
                        at: 0,
                        line: false,
                        ..all[0].clone()
                    };
                    match all[0].line {
                        true => all[0].id = None,
                        false => drop(all.remove(0)),
                    }
                    all.insert(0, first);
                }
                all
            })?;
            for (id, mark) in draft.marks([Kind::Signature, Kind::Section]) {
                let is_the_first = mark == 0 && id.kind() == Kind::Signature;
                if mark >= at && !is_the_first {
                    draft.goes_to(id, mark + long)?;
                }
            }
            if let Some(cut) = before.filter(|one| (at - one.at) % one_bar != 0) {
                // The bar before was cut short by the signature that has just moved. It stays short, and isn't filled up.
                let fields = [
                    ("at", Value::Time(Ticks(at))),
                    ("top", cut.top.into()),
                    ("bottom", cut.bottom.into()),
                ];
                let id = draft.new_id(Kind::Signature);
                draft.step(Step::make(id, fields))?;
            }
            for (clip, span) in draft.on_all_timelines() {
                if span.at >= at {
                    draft.goes_to(clip, span.at + long)?;
                } else if span.until > at {
                    let second = draft.piece(clip, at, span.until, at + long)?;
                    draft.cut.push((clip, second));
                    draft.trim(clip, span.at, at)?;
                }
            }
            // What stands exactly there moves too, as a section would.
            if let Some(end) = draft.records().set_end().filter(|end| end.0 >= at) {
                draft.step(Step::set(Id::SONG, "end", Ticks(end.0 + long)))?;
            }
            Ok(((), Deed::MovedBars(moved)))
        })
    }

    /// Takes these bars out of the song, and everything after them moves up. Both are bar lines. What was in force where they end
    /// is in force at the join. `fills` as in [`SongDraft::insert_bars`]: one that goes across all of the bars goes on, shorter,
    /// and one that begins in them goes as a whole.
    pub fn remove_bars(
        &mut self,
        from: Ticks,
        until: Ticks,
        fills: &[Switched],
    ) -> Result<(), Refusal> {
        self.larger(|draft| {
            let (_, bars) = draft.bars()?;
            let (bar, end) = (bar_at(&bars, from)?, bar_at(&bars, until)?);
            if until <= from {
                return not_there("those bars end before they begin", "Choose a later end");
            }
            let moved = MovedBars {
                at: from,
                by: Ticks(from.0 - until.0),
                bar,
                bars: bar - end,
            };
            draft.moved_bars.push(moved);
            let (from, until) = (from.0, until.0);
            let mut held = vec![];
            for of in fills {
                if !catches(&draft.held_points(of)?).is_empty() {
                    draft.join_fills(of, from, until)?;
                    held.push(of);
                }
            }
            for (curve, line) in draft.lines()? {
                draft.write_line(curve, line, |line| line.without(from, until))?;
            }
            for of in held {
                draft.end_if_never_held(of)?;
            }
            draft.write_tempos(|line| {
                let first = line.points[0].id;
                let mut all = line.without(from, until);
                // There's always one at the start, and it's always the same one.
                if all[0].at > 0 {
                    let (at, line) = (0, false);
                    let first = Spot {
                        at,
                        line,
                        ..all[0].clone()
                    };
                    all.insert(0, first);
                }
                all[0].id = Some(first);
                all
            })?;
            draft.join_marks(Kind::Signature, from, until)?;
            draft.join_marks(Kind::Section, from, until)?;
            let bars = Span { at: from, until };
            let tracks: Vec<Id> = draft.records().of(Kind::Track).map(|(id, _)| id).collect();
            for track in tracks {
                draft.make_way(track, bars, &BTreeSet::new(), None)?;
            }
            for (clip, span) in draft.on_all_timelines() {
                if span.at >= until {
                    draft.goes_to(clip, span.at - (until - from))?;
                }
            }
            // One that was in these bars is at the join. A song can't end at its start, so there it's gone.
            if let Some(end) = draft.records().set_end().filter(|end| end.0 > from) {
                let end = (end.0 - (until - from)).max(from);
                draft.step(match end {
                    0 => Step::clear(Id::SONG, "end"),
                    end => Step::set(Id::SONG, "end", Ticks(end)),
                })?;
            }
            Ok(((), Deed::MovedBars(moved)))
        })
    }

    /// The signatures in order, and where the bars are by them.
    fn bars(&self) -> Result<(Vec<Beats>, TimeMap), Refusal> {
        let all = self.records().of(Kind::Signature);
        let all = all.filter_map(|(_, one)| {
            Some(Beats {
                at: time_of(one, "at")?,
                top: one.get("top")?.whole()?,
                bottom: one.get("bottom")?.whole()?,
            })
        });
        let mut all: Vec<Beats> = all.collect();
        all.sort_by_key(|one| one.at);
        let changes = all.iter().map(|one| SignatureChange {
            at: Ticks(one.at),
            top: one.top as u32,
            bottom: one.bottom as u32,
        });
        // Bars don't depend on the tempo.
        let tempo = TempoChange {
            at: Ticks(0),
            bpm: 120.0,
            glides: false,
        };
        match TimeMap::new(&changes.collect::<Vec<_>>(), &[tempo]) {
            Ok(map) => Ok((all, map)),
            Err(why) => not_there(
                format!("an earlier step left the song without bars: {why}"),
                "Do this first, or give the song its signatures back",
            ),
        }
    }

    /// The points of a switch that's held for a moment. None if it has no curve.
    pub(super) fn held_points(&self, of: &Switched) -> Result<Vec<Point>, Refusal> {
        self.is_a_switch(of)?;
        let curve = curve_of(of, &of.switch).find(self.records());
        Ok(curve.map_or(vec![], |curve| points_of(self.records(), curve)))
    }

    /// The curve of a fill that's held when the song starts, with a point there that says so. A curve has its first value before
    /// that too, so with empty bars in front it needs one more.
    fn held_from_the_start(&mut self, of: &Switched) -> Result<Option<Id>, Refusal> {
        let points = self.held_points(of)?;
        let is_held = catches(&points).iter().any(|held| held.from <= 0);
        let curve = curve_of(of, &of.switch).find(self.records());
        let curve = curve.filter(|_| is_held);
        if let Some(curve) = curve.filter(|_| points[0].at > 0) {
            let (at, value, line) = (Ticks(0), true.into(), false);
            self.new_point(curve, Timed { at, value, line })?;
        }
        Ok(curve)
    }

    /// A fill that goes across this place ends there. The rest would catch another moment than it was made for.
    fn end_fill_at(&mut self, of: &Switched, at: i64) -> Result<(), Refusal> {
        let all = catches(&self.held_points(of)?);
        let mut across = all.iter().filter(|held| held.from < at);
        let Some(held) = across.find(|held| held.until.is_none_or(|end| end > at)) else {
            return Ok(());
        };
        match held.until {
            Some(until) => {
                let [from, until, at] = [held.from, until, at].map(Ticks);
                self.resize_held(of, (from, until), (from, at))
            }
            None => self.let_go_for_good(of, at),
        }
    }

    /// For one that's never let go: from here on it is.
    fn let_go_for_good(&mut self, of: &Switched, at: i64) -> Result<(), Refusal> {
        let Some(curve) = curve_of(of, &of.switch).find(self.records()) else {
            return Ok(());
        };
        for point in points_of(self.records(), curve) {
            if point.at >= at {
                self.step(Step::Remove(point.id))?;
            }
        }
        let (at, value, line) = (Ticks(at), false.into(), false);
        self.new_point(curve, Timed { at, value, line })
    }

    /// Before these bars go: a fill that begins in them goes as a whole, and one that's held up to them isn't joined to another
    /// that begins right after them.
    fn join_fills(&mut self, of: &Switched, from: i64, until: i64) -> Result<(), Refusal> {
        let all = catches(&self.held_points(of)?);
        let at = |tick: i64| {
            let mut all = all.iter();
            all.find(|one| one.from <= tick && one.until.is_none_or(|end| tick < end))
        };
        let Some(after) = at(until) else {
            return Ok(());
        };
        if after.from >= from && after.from < until {
            return match after.until {
                Some(end) => self.release(of, (Ticks(after.from), Ticks(end))),
                None => self.let_go_for_good(of, after.from),
            };
        }
        if after.from == until && from > 0 && at(from - 1).is_some() {
            let one_tick = (Ticks(from - 1), Ticks(from));
            let off = Timed {
                at: one_tick.0,
                value: false.into(),
                line: false,
            };
            self.put_held(of, of.switch.clone(), vec![off], one_tick)?;
        }
        Ok(())
    }
}

/// Reading and writing what stands along the song.
impl SongDraft<'_> {
    /// The song's own curves. One that has no points has nothing to move.
    pub(super) fn lines(&self) -> Result<Vec<(Id, Line)>, Refusal> {
        let records = self.records();
        let curves = records.of(Kind::Curve);
        let own = curves.filter(|(_, curve)| curve.owner().is_none());
        let mut lines = vec![];
        for (id, curve) in own {
            let points = points_of(records, id);
            if let Some(of) = CurveOf::by(curve).filter(|_| !points.is_empty()) {
                let setting = self.curved(&of)?;
                lines.push((id, Line { setting, points }));
            }
        }
        Ok(lines)
    }

    fn write_line(
        &mut self,
        curve: Id,
        line: Line,
        work: impl FnOnce(Line) -> Vec<Spot>,
    ) -> Result<(), Refusal> {
        let was = line.points.clone();
        let is = work(line);
        self.remove_others(&was, &is)?;
        for spot in is {
            let Some(id) = spot.id else {
                let (at, value, line) = (Ticks(spot.at), spot.value, spot.line);
                self.new_point(curve, Timed { at, value, line })?;
                continue;
            };
            let point = Point {
                id,
                at: spot.at,
                value: spot.value,
                line: spot.line,
            };
            self.set_point(&point)?;
        }
        Ok(())
    }

    /// The same for the tempo, which goes from mark to mark as a curve does from point to point.
    fn write_tempos(&mut self, work: impl FnOnce(Line) -> Vec<Spot>) -> Result<(), Refusal> {
        let all = self.records().of(Kind::Tempo);
        let all = all.filter_map(|(id, mark)| {
            Some(Point {
                id,
                at: time_of(mark, "at")?,
                value: mark.get("bpm")?.clone(),
                line: mark.get("then")?.text()? == "line",
            })
        });
        let mut points: Vec<Point> = all.collect();
        points.sort_by_key(|point| point.at);
        if points.first().is_none_or(|first| first.at != 0) {
            return not_there(
                "an earlier step left the song without a tempo at its start",
                "Do this first, or give the song its tempo back",
            );
        }
        let was = points.clone();
        let setting = as_a_setting();
        let is = work(Line { setting, points });
        self.remove_others(&was, &is)?;
        for spot in is {
            let fields = [
                ("at", Value::Time(Ticks(spot.at))),
                ("bpm", spot.value),
                ("then", if spot.line { "line" } else { "hold" }.into()),
            ];
            match spot.id {
                Some(id) => self.set_fields(id, fields)?,
                None => {
                    let id = self.new_id(Kind::Tempo);
                    self.step(Step::make(id, fields))?;
                }
            }
        }
        Ok(())
    }

    fn remove_others(&mut self, was: &[Point], is: &[Spot]) -> Result<(), Refusal> {
        let stay: BTreeSet<Id> = is.iter().filter_map(|spot| spot.id).collect();
        for point in was.iter().filter(|point| !stay.contains(&point.id)) {
            self.step(Step::Remove(point.id))?;
        }
        Ok(())
    }

    /// Signatures or sections, when these bars go. The one in force where they end is in force at the join.
    fn join_marks(&mut self, kind: Kind, from: i64, until: i64) -> Result<(), Refusal> {
        let all = self.marks([kind]).into_iter().filter(|(_, at)| *at >= from);
        let (gone, mut after): (Vec<_>, Vec<_>) = all.partition(|(_, at)| *at < until);
        let mut gone: Vec<Id> = gone.into_iter().map(|(id, _)| id).collect();
        let next = after.first().filter(|(_, at)| *at == until);
        let next = next.map(|(id, _)| *id);
        if kind == Kind::Signature && from == 0 {
            // The first one stays, and only gets what the one in force has.
            let first = gone.remove(0);
            if next.is_some() {
                gone.push(after.remove(0).0);
            }
            if let Some(in_force) = gone.last().copied() {
                let fields = ["top", "bottom"].map(|field| {
                    let value = self.records().value(in_force, field);
                    (field, value.expect("the bars were counted by it"))
                });
                self.set_fields(first, fields)?;
            }
        } else if next.is_none()
            && let Some(in_force) = gone.pop()
        {
            // A section goes on until the next one or the song's end. If all of it was in these bars, it goes with them.
            let mut clips = self.on_all_timelines().into_iter();
            let ends_later = self.records().set_end().is_some_and(|end| end.0 > until);
            let goes_on =
                !after.is_empty() || ends_later || clips.any(|(_, clip)| clip.until > until);
            if kind == Kind::Signature || goes_on {
                self.goes_to(in_force, from)?;
            } else {
                gone.push(in_force);
            }
        }
        for id in gone {
            self.step(Step::Remove(id))?;
        }
        for (id, at) in after {
            self.goes_to(id, at - (until - from))?;
        }
        Ok(())
    }

    /// In order. One that an earlier step left without a time isn't in it.
    fn marks<const N: usize>(&self, kinds: [Kind; N]) -> Vec<(Id, i64)> {
        let all = kinds.into_iter().flat_map(|kind| self.records().of(kind));
        let all = all.filter_map(|(id, mark)| Some((id, time_of(mark, "at")?)));
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|(_, at)| *at);
        all
    }

    fn on_all_timelines(&self) -> Vec<(Id, Span)> {
        let clips = self.records().of(Kind::Clip);
        let clips = clips.filter_map(|(id, clip)| Some((id, Span::of(clip)?)));
        clips.collect()
    }

    fn goes_to(&mut self, id: Id, at: i64) -> Result<(), Refusal> {
        self.step(Step::set(id, "at", Value::Time(Ticks(at))))
    }
}

/// The number of the bar that starts here.
fn bar_at(bars: &TimeMap, at: Ticks) -> Result<i64, Refusal> {
    if !(0..=LONGEST).contains(&at.0) {
        return not_there(
            "a song has no such place",
            "Choose a bar from the first one on",
        );
    }
    let place = bars.bar_beat(at);
    if place.beat == 1.0 {
        return Ok(place.bar);
    }
    let (this, next) = (place.bar, place.bar + 1);
    not_there(
        format!("that's inside bar {this}"),
        format!("Bars are put in and taken out whole. Choose the start of bar {this} or {next}"),
    )
}

fn not_there<T>(wrong: impl Into<String>, fix: impl Into<String>) -> Result<T, Refusal> {
    refuse(wrong, fix, Why::NotAllowed, Id::SONG)
}

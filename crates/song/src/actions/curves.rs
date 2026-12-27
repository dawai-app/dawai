//! What a person or an agent does with the points of a curve. "Replacing a stretch of a curve" in plan/song-format.md has the
//! rules.
use super::clips::time_of;
use super::{SongDraft, refuse};
use crate::value::rounded;
use crate::{
    Fact, Hold, Id, Kind, Record, Records, Refusal, Setting, Step, Timed, Value, Why, few_points,
};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;

/// Which curve: the one for a setting, in a clip or in the arrangement. It doesn't have to be there yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurveOf {
    pub node: Id,
    pub setting: String,
    pub clip: Option<Id>,
}

/// New points for a stretch, in place of those that were there. Nothing changes outside it.
#[derive(Clone, Debug)]
pub struct ReplaceStretch {
    pub of: CurveOf,
    pub from: Ticks,
    /// The first moment that isn't in it any more.
    pub until: Ticks,
    /// In any order, and none outside the stretch. One exactly at its end goes one tick before it.
    pub points: Vec<Timed>,
    /// Makes few points of them first, never further off than this: see [`few_points`].
    pub within: Option<f64>,
    pub ends: Ends,
}

/// What comes after the stretch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ends {
    /// What was there before.
    #[default]
    AsBefore,
    /// The last value goes on, if the setting had no curve there before this group of edits, and only the group has changed it
    /// since. It's for recording a knob: otherwise it would jump back whenever a hand lets go. The group is its first change,
    /// from [`Song::group`](crate::Song::group), or nothing if this edit begins it.
    GoesOn { group: Option<u64> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretched {
    /// Nothing if there was no curve and no point to put in one.
    pub curve: Option<Id>,
    /// Whether the last value goes on, as [`Ends::GoesOn`] asks.
    pub goes_on: bool,
}

/// Points to add. One that's put where another is takes its place.
#[derive(Clone, Debug)]
pub struct PutPoints {
    pub of: CurveOf,
    pub points: Vec<Timed>,
    /// One that's put where another is makes a jump with it instead, if its value is different.
    pub jump: bool,
}

/// Where a point goes, and its value there.
#[derive(Clone, Debug)]
pub struct MovePoint {
    pub id: Id,
    pub at: Ticks,
    pub value: Value,
}

/// A curve that a setting has now and didn't have before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Automated {
    pub curve: Id,
    /// The arrangement's curve for the same setting. While the clip plays, that isn't heard.
    pub covers: Option<Id>,
}

/// A curve that a setting had before and doesn't have now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unautomated {
    pub of: CurveOf,
    /// The arrangement's curve, if it's that now. Otherwise it's what the setting is set to.
    pub follows: Option<Id>,
}

#[derive(Clone, Debug)]
pub(super) struct Point {
    pub id: Id,
    pub at: i64,
    pub value: Value,
    pub line: bool,
}

impl CurveOf {
    pub(super) fn by(curve: &Record) -> Option<CurveOf> {
        Some(CurveOf {
            node: curve.get("node")?.id()?,
            setting: curve.get("setting")?.text()?.into(),
            clip: curve.owner(),
        })
    }

    pub(super) fn find(&self, records: &Records) -> Option<Id> {
        let mut curves = records.naming_of(self.node, Kind::Curve);
        curves.find(|id| records.get(*id).and_then(CurveOf::by).as_ref() == Some(self))
    }

    /// The arrangement's, for one in a clip.
    fn under(&self, records: &Records) -> Option<Id> {
        self.clip?;
        let of = CurveOf {
            clip: None,
            ..self.clone()
        };
        of.find(records)
    }
}

/// In order. One that an earlier step left unfinished, or at a time that no song has, isn't in it.
pub(super) fn points(records: &Records, curve: Id) -> Vec<Point> {
    let all = records.naming_of(curve, Kind::Point);
    let all = all.filter_map(|id| {
        let point = records.get(id)?;
        Some(Point {
            id,
            at: time_of(point, "at")?,
            value: point.get("value")?.clone(),
            line: point.get("then")?.text()? == "line",
        })
    });
    let mut all: Vec<Point> = all.collect();
    all.sort_by_key(|point| point.at);
    all
}

/// What a curve comes to at a tick, and whether it's on its way to another point there. There has to be a point.
pub(super) fn value_at(setting: &Setting, points: &[Point], at: i64) -> (Value, bool) {
    let next = points.partition_point(|point| point.at <= at);
    let Some(from) = next.checked_sub(1).map(|n| &points[n]) else {
        return (points[0].value.clone(), false);
    };
    match points.get(next).filter(|_| from.line) {
        Some(to) => {
            let part = (at - from.at) as f64 / (to.at - from.at) as f64;
            (setting.between(&from.value, &to.value, part), true)
        }
        None => (from.value.clone(), false),
    }
}

fn at(points: &[Point], at: i64) -> Option<&Point> {
    points.iter().find(|point| point.at == at)
}

/// The other end of the jump that this is one end of.
fn other_end<'a>(points: &'a [Point], point: &Point) -> Option<&'a Point> {
    let after = at(points, point.at + 1).filter(|_| !point.line);
    after.or_else(|| at(points, point.at - 1).filter(|before| !before.line))
}

/// As the song will keep it: 40 for a setting that takes numbers is 40.0. Here values are compared before they're kept.
pub(super) fn as_kept(setting: &Setting, value: Value) -> Value {
    match (setting.holds, value) {
        (Hold::Number { .. }, Value::Whole(n)) => rounded(n as f64).into(),
        (_, Value::Number(x)) => rounded(x).into(),
        (_, value) => value,
    }
}

fn can_hold(setting: &Setting, value: &Value) -> bool {
    match (setting.holds, value) {
        (Hold::Number { low, high }, Value::Number(x)) => (low..=high).contains(x),
        (Hold::Whole { low, high }, Value::Whole(n)) => (low..=high).contains(n),
        (Hold::Choice(all), Value::Text(text)) => all.contains(&&**text),
        (Hold::Switch, Value::Switch(_)) => true,
        _ => false,
    }
}

pub(super) fn then(line: bool) -> Value {
    if line { "line" } else { "hold" }.into()
}

/// By time. Of two at one time, the later one given counts.
fn in_order(mut points: Vec<Timed>) -> Vec<Timed> {
    points.sort_by_key(|point| point.at);
    let mut all: Vec<Timed> = Vec::with_capacity(points.len());
    for point in points {
        all.pop_if(|before| before.at == point.at);
        all.push(point);
    }
    all
}

/// Whether a value is nearer to the first than to the second, along the setting's scale. In the middle it isn't.
fn is_nearer(setting: &Setting, value: &Value, first: &Value, second: &Value) -> bool {
    let number = |value: &Value| value.number().or(value.whole().map(|n| n as f64));
    let middle = setting.between(first, second, 0.5);
    match [value, first, second, &middle].map(number) {
        [Some(value), Some(first), Some(second), Some(middle)] => match first < second {
            true => value < middle,
            false => value > middle,
        },
        _ => value == first,
    }
}

/// The settings that have a curve now and had none there before, and the ones that had one. What's on a new node isn't told:
/// all of that is new.
pub(super) fn automation(records: &Records, facts: &[Fact]) -> (Vec<Automated>, Vec<Unautomated>) {
    let mut had: Vec<(Id, CurveOf)> = vec![];
    let (mut made, mut new_nodes) = (BTreeSet::new(), BTreeSet::new());
    for fact in facts {
        match fact {
            Fact::Made(id, _) if id.kind() == Kind::Curve => drop(made.insert(*id)),
            Fact::Made(id, _) if id.kind() == Kind::Node => drop(new_nodes.insert(*id)),
            Fact::Gone(id, curve) if id.kind() == Kind::Curve && !made.remove(id) => {
                had.extend(CurveOf::by(curve).map(|of| (*id, of)));
            }
            _ => {}
        }
    }
    let mut new = vec![];
    for curve in made {
        let of = records.get(curve).and_then(CurveOf::by);
        let Some(of) = of.filter(|of| !new_nodes.contains(&of.node)) else {
            continue;
        };
        if !had.iter().any(|(_, had)| *had == of) {
            let covers = of.under(records);
            new.push(Automated { curve, covers });
        }
    }
    had.sort_by_key(|(id, _)| *id);
    let is_there = |id: Id| records.get(id).is_some();
    let lost = had.into_iter().filter(|(_, of)| {
        is_there(of.node) && of.clip.is_none_or(is_there) && of.find(records).is_none()
    });
    let lost = lost.map(|(_, of)| Unautomated {
        follows: of.under(records),
        of,
    });
    (new, lost.collect())
}

/// What a curve does in a stretch: its points there, and first of all one where the stretch begins, with the value it has then.
/// `points` has at least one.
pub(super) fn part_of(setting: &Setting, points: &[Point], from: i64, until: i64) -> Vec<Timed> {
    let (value, line) = value_at(setting, points, from);
    let first = Timed {
        at: Ticks(from),
        value,
        line,
    };
    let more = points.iter().filter(|p| from < p.at && p.at < until);
    let more = more.map(|point| Timed {
        at: Ticks(point.at),
        value: point.value.clone(),
        line: point.line,
    });
    [first].into_iter().chain(more).collect()
}

impl SongDraft<'_> {
    pub fn replace_stretch(&mut self, change: ReplaceStretch) -> Result<Stretched, Refusal> {
        self.whole(|draft| draft.stretch(change))
    }

    /// Gives the curve, which is made if it isn't there yet. Nothing if there are no points to put and no curve.
    pub fn put_points(&mut self, put: PutPoints) -> Result<Option<Id>, Refusal> {
        self.whole(|draft| {
            let setting = draft.curved(&put.of)?;
            let mut curve = put.of.find(draft.records());
            if curve.is_none() && !put.jump && !put.points.is_empty() {
                // Nothing can be in their way, so none has to be looked at more than once.
                let new = draft.make_curve(&put.of)?;
                for point in in_order(put.points) {
                    let value = as_kept(&setting, point.value);
                    draft.new_point(new, Timed { value, ..point })?;
                }
                return Ok(Some(new));
            }
            for point in put.points {
                let on = match curve {
                    Some(curve) => curve,
                    None => draft.make_curve(&put.of)?,
                };
                curve = Some(on);
                draft.put_onto(on, None, point, put.jump)?;
            }
            Ok(curve)
        })
    }

    /// Moves points, all at once, so they never take each other's place. What else is where they go makes way. An end of a
    /// jump that goes to another time takes the other end along, by as much.
    ///
    /// With `jump`, one point that's moved by itself onto another makes a jump with it, as in [`PutPoints`].
    pub fn move_points(&mut self, moves: &[MovePoint], jump: bool) -> Result<(), Refusal> {
        self.whole(|draft| {
            let mut all: Vec<(Id, Point)> = vec![];
            let mut lines: BTreeMap<Id, Vec<Point>> = BTreeMap::new();
            for to in moves {
                let curve = draft.curve_with(to.id)?;
                let line = lines.entry(curve);
                let line = &*line.or_insert_with(|| points(draft.records(), curve));
                let Some(was) = line.iter().find(|point| point.id == to.id) else {
                    return refuse(
                        "an earlier step left that point unfinished, or at a time no song has",
                        "Give it a time, a value and what comes after it",
                        Why::NotAllowed,
                        to.id,
                    );
                };
                if to.at.0 < 0 {
                    let fix = "Move it to the start or later";
                    return refuse(
                        "a point can't be before the start",
                        fix,
                        Why::NotAllowed,
                        to.id,
                    );
                }
                let by = to.at.0 - was.at;
                let other = other_end(line, was).filter(|_| by != 0);
                if let Some(other) = other
                    && !moves.iter().any(|to| to.id == other.id)
                {
                    let at = other.at + by;
                    all.push((
                        curve,
                        Point {
                            at,
                            ..other.clone()
                        },
                    ));
                }
                let point = Point {
                    at: to.at.0,
                    value: to.value.clone(),
                    ..was.clone()
                };
                all.push((curve, point));
            }
            if let ([(curve, point)], true) = (all.as_slice(), jump) {
                let to = Timed {
                    at: Ticks(point.at),
                    value: point.value.clone(),
                    line: point.line,
                };
                return draft.put_onto(*curve, Some(point.id), to, true);
            }
            let moving: BTreeSet<Id> = all.iter().map(|(_, point)| point.id).collect();
            let mut still: BTreeMap<(Id, i64), Vec<Id>> = BTreeMap::new();
            for (curve, line) in &lines {
                for point in line.iter().filter(|point| !moving.contains(&point.id)) {
                    still.entry((*curve, point.at)).or_default().push(point.id);
                }
            }
            for (curve, point) in all {
                // At the very start there's no tick before it, so the value simply begins there.
                if point.at < 0 {
                    draft.step(Step::Remove(point.id))?;
                    continue;
                }
                for other in still.remove(&(curve, point.at)).unwrap_or_default() {
                    draft.step(Step::Remove(other))?;
                }
                draft.set_point(&point)?;
            }
            Ok(())
        })
    }

    /// Takes points away, and the curve with its last one. If the later end of a jump goes, the other goes on as that did.
    pub fn remove_points(&mut self, ids: &[Id]) -> Result<(), Refusal> {
        self.whole(|draft| {
            let mut curves = BTreeSet::new();
            for id in ids {
                curves.insert(draft.curve_with(*id)?);
            }
            for curve in curves {
                let line = points(draft.records(), curve);
                let is_gone = |point: &&Point| ids.contains(&point.id);
                let (gone, stay): (Vec<_>, Vec<_>) = line.iter().partition(is_gone);
                if stay.is_empty() {
                    draft.step(Step::Remove(curve))?;
                    continue;
                }
                for point in gone {
                    let mut before = stay.iter().filter(|before| before.at == point.at - 1);
                    if let Some(before) = before.find(|before| !before.line && point.line) {
                        draft.step(Step::set(before.id, "then", then(true)))?;
                    }
                    draft.step(Step::Remove(point.id))?;
                }
            }
            Ok(())
        })
    }

    fn stretch(&mut self, change: ReplaceStretch) -> Result<Stretched, Refusal> {
        let (of, points) = (&change.of, change.points);
        let (from, until) = (change.from.0, change.until.0);
        let setting = self.curved(of)?;
        let is_in = |point: &Timed| (from..=until).contains(&point.at.0);
        if from < 0 || until <= from || !points.iter().all(is_in) {
            return refuse(
                "a stretch begins at the start or later and ends after that, and every point is in it",
                "Choose another stretch, or leave out the points that aren't in it",
                Why::NotAllowed,
                of.node,
            );
        }
        let points = points.into_iter().map(|point| Timed {
            value: as_kept(&setting, point.value),
            ..point
        });
        let mut new = in_order(points.collect());
        if let Some(within) = change.within {
            // Between two whole numbers there's a step for each one it passes, so they have to be in the setting's range.
            if let Some(odd) = new.iter().find(|point| !can_hold(&setting, &point.value)) {
                return refuse(
                    format!("{} of {} can't be {}", of.setting, of.node, odd.value),
                    "Give each point a value that the setting can have",
                    Why::NotAllowed,
                    of.node,
                );
            }
            new = few_points(&setting, &new, within);
        }
        if let Some(mut last) = new.pop() {
            last.at = Ticks(last.at.0.min(until - 1));
            last.line = false;
            new.pop_if(|before| before.at == last.at);
            new.push(last);
        }
        let curve = of.find(self.records());
        let old = curve.map_or(vec![], |curve| self::points(self.records(), curve));
        if curve.is_none() && new.is_empty() {
            let goes_on = false;
            return Ok(Stretched { curve, goes_on });
        }
        let stored = self
            .records()
            .value(of.node, &format!("set.{}", of.setting));
        let outside = |at| match old.is_empty() {
            true => stored.clone().map(|value| (value, false)),
            false => Some(value_at(&setting, &old, at)),
        };
        let has_new = !new.is_empty();
        let mut last = new.last().map(|point| point.value.clone());
        // What was there stays until the first new point. It does by itself if it's held already.
        let before = old.iter().rfind(|point| point.at < from);
        let is_held = before.is_some_and(|point| !point.line);
        if let Some((value, _)) = (from > 0).then(|| outside(from - 1)).flatten() {
            last = last.or(Some(value.clone()));
            if !is_held {
                let (at, line) = (Ticks(from - 1), false);
                new.insert(0, Timed { at, value, line });
            }
        }
        let goes_on = match change.ends {
            Ends::AsBefore => false,
            Ends::GoesOn { group } => {
                let nothing_after = old.iter().all(|point| point.at < until);
                has_new && nothing_after && self.is_all_by(of, group)
            }
        };
        if !goes_on
            && at(&old, until).is_none()
            && let Some((value, line)) = outside(until)
            && (line || last.as_ref() != Some(&value))
        {
            let at = Ticks(until);
            new.push(Timed { at, value, line });
        }
        let curve = match curve {
            Some(curve) => curve,
            None => self.make_curve(of)?,
        };
        let is_new = |at| new.iter().any(|point| point.at.0 == at);
        let in_the_way = |p: &&Point| (from..until).contains(&p.at) && !is_new(p.at);
        for point in old.iter().filter(in_the_way) {
            self.step(Step::Remove(point.id))?;
        }
        for point in new {
            self.put_onto(curve, None, point, false)?;
        }
        Ok(Stretched {
            curve: Some(curve),
            goes_on,
        })
    }

    /// Puts a new point here, or the one that's `moving`. If another is there, it takes its place or makes a jump with it.
    fn put_onto(
        &mut self,
        curve: Id,
        moving: Option<Id>,
        to: Timed,
        jump: bool,
    ) -> Result<(), Refusal> {
        let of = self.records().get(curve).and_then(CurveOf::by);
        let setting = of.and_then(|of| self.curved(&of).ok());
        let to = Timed {
            value: match &setting {
                Some(setting) => as_kept(setting, to.value),
                None => to.value,
            },
            ..to
        };
        let mut others = points(self.records(), curve);
        others.retain(|point| Some(point.id) != moving);
        let mut line = to.line;
        let mut keeps = moving;
        if let Some(there) = at(&others, to.at.0) {
            if jump && there.value != to.value && there.at > 0 {
                if let Some(earlier) = at(&others, there.at - 1) {
                    // There's a jump already, so it takes the place of the end it's nearer to.
                    let is_earlier = setting.is_some_and(|setting| {
                        is_nearer(&setting, &to.value, &earlier.value, &there.value)
                    });
                    let end = if is_earlier { earlier } else { there };
                    self.step(Step::set(end.id, "value", to.value))?;
                    return moving.map_or(Ok(()), |id| self.step(Step::Remove(id)));
                }
                line = there.line;
                self.set_point(&Point {
                    at: there.at - 1,
                    line: false,
                    ..there.clone()
                })?;
            } else if moving.is_some() {
                self.step(Step::Remove(there.id))?;
            } else {
                keeps = Some(there.id);
            }
        }
        if let Some(id) = keeps {
            return self.set_point(&Point {
                id,
                at: to.at.0,
                value: to.value,
                line,
            });
        }
        self.new_point(curve, Timed { line, ..to })
    }

    pub(super) fn new_point(&mut self, curve: Id, point: Timed) -> Result<(), Refusal> {
        let fields = [
            ("in", curve.into()),
            ("at", Value::Time(point.at)),
            ("value", point.value),
            ("then", then(point.line)),
        ];
        let id = self.new_id(Kind::Point);
        self.step(Step::make(id, fields))
    }

    pub(super) fn set_point(&mut self, point: &Point) -> Result<(), Refusal> {
        let fields = [
            ("at", Value::Time(Ticks(point.at))),
            ("value", point.value.clone()),
            ("then", then(point.line)),
        ];
        self.set_fields(point.id, fields)
    }

    fn make_curve(&mut self, of: &CurveOf) -> Result<Id, Refusal> {
        let curve = self.new_id(Kind::Curve);
        let mut fields = vec![
            ("node", of.node.into()),
            ("setting", of.setting.as_str().into()),
        ];
        fields.extend(of.clip.map(|clip| ("in", clip.into())));
        self.step(Step::make(curve, fields))?;
        Ok(curve)
    }

    pub(super) fn curved(&self, of: &CurveOf) -> Result<Setting, Refusal> {
        let info = crate::lookup::node(self.records(), of.node);
        match info.and_then(|info| info.setting(&of.setting)) {
            Some(setting) if setting.can_be_automated() => Ok(setting.clone()),
            _ => refuse(
                format!("{} has no {} that a curve can move", of.node, of.setting),
                "Name a device that's there and one of its settings",
                Why::NotThere,
                of.node,
            ),
        }
    }

    /// The curve this point is on.
    fn curve_with(&self, id: Id) -> Result<Id, Refusal> {
        let records = self.records();
        let point = records.get(id).filter(|_| id.kind() == Kind::Point);
        match point.and_then(Record::owner) {
            Some(curve) => Ok(curve),
            None => refuse(
                format!("there's no point {id}"),
                "Name a point that's there",
                Why::NotThere,
                id,
            ),
        }
    }

    /// Whether this curve wasn't there before the group's first change, and nobody else has touched it since. What this edit
    /// did so far counts as the group's.
    fn is_all_by(&self, of: &CurveOf, group: Option<u64>) -> bool {
        let mut changes: Vec<(bool, &[Fact])> = vec![];
        if let Some(first) = group {
            if self.song.change(first).is_none() {
                return false; // the history doesn't go back that far
            }
            for change in self.song.since(first - 1) {
                let is_ours = change.group.as_ref().is_some_and(|g| g.first == first);
                changes.push((is_ours, &change.facts));
            }
        }
        changes.push((true, &self.facts));
        let all = || changes.iter().flat_map(|(_, facts)| *facts);
        let now = of.find(self.records());
        // Points and curves that aren't there any more are only known from the facts that made them or took them away.
        let known = |kind: Kind| {
            all().filter_map(move |fact| match fact {
                Fact::Made(id, record) | Fact::Gone(id, record) => {
                    (id.kind() == kind).then_some((*id, record))
                }
                Fact::Set { .. } => None,
            })
        };
        let is_it = |curve: &Record| CurveOf::by(curve).as_ref() == Some(of);
        let curves = known(Kind::Curve).filter(|(_, curve)| is_it(curve));
        let curves: BTreeSet<Id> = curves.map(|(id, _)| id).chain(now).collect();
        let points = known(Kind::Point).filter(|(_, point)| {
            let curve = point.owner();
            curve.is_some_and(|curve| curves.contains(&curve))
        });
        let mut its: BTreeSet<Id> = points.map(|(id, _)| id).collect();
        its.extend(
            now.into_iter()
                .flat_map(|curve| self.records().naming_of(curve, Kind::Point)),
        );
        its.extend(&curves);
        let theirs = changes.iter().filter(|(is_ours, _)| !is_ours);
        let mut theirs = theirs.flat_map(|(_, facts)| *facts);
        if theirs.any(|fact| its.contains(&fact.id())) {
            return false;
        }
        match all().find(|fact| curves.contains(&fact.id())) {
            Some(first) => matches!(first, Fact::Made(..)),
            None => now.is_none(),
        }
    }
}

//! What settings were heard at in the kept bars, where a hand, a ramp or a player had them, and the automation that gives the same.
//!
//! It's what each was set to, never what cables added. A clip's own curve hides the arrangement's, so a setting that the kept clip
//! moves is written into that clip, and every other into the arrangement.
use super::heard::{Heard, Moving, Says, Span, moving};
use super::{Keep, Move, Which};
use crate::log::WasSet;
use crate::taken::{Means, setting};
use crate::{IsSet, Stage};
use song::{
    CurveOf, Ends, Hold, Id, Kind, NewCurve, Records, Refusal, ReplaceStretch, Said, Scale,
    Setting, SongDraft, Timed, Value, few_points,
};
use std::collections::{BTreeMap, BTreeSet};
use time::Ticks;
use translator::Then;

/// How far off the points may be from what was heard, as a share of the setting's range: for a cutoff, a fiftieth of an octave.
pub(crate) const WITHIN: f64 = 0.002;
/// Two that are no further apart than this are the same. The song keeps six digits.
const SAME: f64 = 0.0001;
/// A hand that moves tells a new place about 60 times a second. If it takes longer than this, the hand rested, and that's no line.
const RESTS: i64 = 120;

/// What some settings were at in the kept bars, on ticks that count from where those begin.
pub(super) struct Moved {
    /// By track, and those of macros, which are on none. A setting that somebody had, or that goes to another place than where it
    /// was heard.
    pub on: BTreeMap<Option<Id>, Vec<MovedOne>>,
}

pub(super) struct MovedOne {
    pub which: Which,
    /// All of it, as a curve.
    points: Vec<Timed>,
    /// Where somebody had it: from and to.
    had: Vec<(i64, i64)>,
    /// Nobody had it, and it's only here because a clip moves it, beside one that somebody had or where clips become one. If that
    /// clip is written out, this is too, and nowhere else.
    pub is_beside: bool,
}

impl MovedOne {
    pub fn was_had(&self, (from, to): (i64, i64)) -> bool {
        self.had.iter().any(|(x, y)| *x < to && from < *y)
    }

    /// A few points for this part, on ticks that count from where it begins.
    pub fn part(&self, song: &Records, (from, to): (i64, i64)) -> Vec<Timed> {
        let Some(of) = setting(song, self.which.0, &self.which.1) else {
            return vec![];
        };
        let part = part_of(song, &self.which, &self.points, (from, to));
        few_points(of, &part, WITHIN)
    }
}

/// A curve from one of its ticks to another, on ticks that count from the first. A line that's cut ends on its last tick.
pub(crate) fn part_of(
    song: &Records,
    (node, id): &Which,
    points: &[Timed],
    (from, to): (i64, i64),
) -> Vec<Timed> {
    let Some(first) = points.first() else {
        return vec![];
    };
    let early = first.at.0.min(from).min(0);
    let points = points.iter().map(|point| Timed {
        at: Ticks(point.at.0 - early),
        ..point.clone()
    });
    let curve = NewCurve {
        node: *node,
        setting: id.clone(),
        points: points.collect(),
    };
    let once = Ticks(to - early + 1);
    let part = song.curve_written_out(&curve, once, Ticks(from - early), Ticks(to - from));
    part.unwrap_or_default()
}

/// Puts one part after another.
struct Joins<'a> {
    song: &'a Records,
    which: &'a Which,
    /// The running tick of the first.
    zero: i64,
    all: Vec<Timed>,
}

impl Joins<'_> {
    /// A curve on running ticks, for this part.
    fn curve(&mut self, points: &[Timed], (from, to): (i64, i64)) {
        let part = part_of(self.song, self.which, points, (from, to));
        self.puts(part, from);
    }

    fn stays(&mut self, value: &Value, from: i64) {
        let one = Timed {
            at: Ticks(0),
            value: value.clone(),
            line: false,
        };
        self.puts(vec![one], from);
    }

    fn puts(&mut self, part: Vec<Timed>, from: i64) {
        for one in part {
            let stays = |last: &Timed| !last.line && !one.line && last.value == one.value;
            if !self.all.last().is_some_and(stays) {
                let at = Ticks(one.at.0 + from - self.zero);
                self.all.push(Timed { at, ..one });
            }
        }
    }

    /// While something else than the song had it.
    fn was_set(&mut self, of: &Setting, was: &WasSet, (from, to): (i64, i64)) {
        let goes = matches!(of.holds, Hold::Number { .. }) && of.scale != Scale::Never;
        let hold = |at: i64, value: &Value| Timed {
            at: Ticks(at),
            value: as_kept(of, value),
            line: false,
        };
        match &was.is {
            IsSet::Still(first) => {
                // A hand can have turned it for minutes, so only its places from around here.
                let first_in = was.places.partition_point(|(at, _)| at.0 <= from);
                let after = was.places.partition_point(|(at, _)| at.0 < to);
                let until = was.places.len().min(after + 1);
                let (mut all, begins) = match first_in.checked_sub(1).map(|n| &was.places[n]) {
                    Some((at, value)) => (vec![hold(at.0, value)], first_in),
                    None => (vec![hold(was.from.0, first)], 0),
                };
                for (at, value) in &was.places[begins..until.max(begins)] {
                    if let Some(last) = all.last_mut() {
                        last.line = goes && at.0 - last.at.0 <= RESTS;
                    }
                    all.push(hold(at.0, value));
                }
                self.curve(&all, (from, to));
            }
            IsSet::Line {
                from: (begins, first),
                to: (ends, last),
            } => {
                let last = hold(ends.0, &(*last).into());
                let first = Timed {
                    line: true,
                    ..hold(begins.0, &(*first).into())
                };
                match begins < ends {
                    true => self.curve(&[first, last], (from, to)),
                    false => self.stays(&last.value, from),
                }
            }
            IsSet::Loop {
                from: begins,
                long,
                before,
                points,
            } => {
                let ends = begins.0 + long.0;
                let mut all: Vec<Timed> = vec![];
                for (at, value, then) in points.iter() {
                    all.push(Timed {
                        line: *then == Then::Line,
                        ..hold(begins.0.saturating_add(at.0), value)
                    });
                }
                all.sort_by_key(|point| point.at);
                // Of two on one tick the later counts.
                all.reverse();
                all.dedup_by_key(|point| point.at);
                all.reverse();
                if all.first().is_none_or(|first| first.at > *begins) {
                    all.insert(0, hold(begins.0, before));
                }
                if from < ends {
                    self.curve(&all, (from, to.min(ends)));
                }
                if to > ends && long.0 > 0 {
                    let last = part_of(self.song, self.which, &all, (ends - 1, ends));
                    if let Some(last) = last.last() {
                        self.stays(&last.value, from.max(ends));
                    }
                }
            }
        }
    }
}

/// Where a hand had a setting from one running tick to another, as a curve that counts from the first of them. A number past the end of
/// the range is that end, as it was heard.
pub(crate) fn had_by_hand(
    song: &Records,
    which: &Which,
    of: &Setting,
    was: &WasSet,
    (from, to): (i64, i64),
) -> Vec<Timed> {
    let mut joins = Joins {
        song,
        which,
        zero: from,
        all: vec![],
    };
    joins.was_set(of, was, (from, to));
    for point in &mut joins.all {
        let number = point.value.number();
        let number = number.or(point.value.whole().map(|n| n as f64));
        if let Some(Ok((near, _))) = number.map(|x| of.read_near(Said::Number(x))) {
            point.value = near;
        }
    }
    joins.all
}

impl Stage {
    /// The settings that something else than the song had in these running ticks, also if a hand had one for no time at all.
    pub(super) fn were_had(&self, (from, to): (i64, i64)) -> BTreeSet<Which> {
        let all = self.were_set().filter(|(node, id)| {
            let mut all = self.was_set(*node, id);
            all.any(|one| is_in(one, (from, to)))
                || self.was_left_by_hand(*node, id, (Ticks(from), Ticks(to)))
        });
        all.map(|(node, id)| (node, id.to_string())).collect()
    }

    /// What each of these was at, from one running tick to another. The ones that can't be written are given too.
    pub(super) fn moved(
        &self,
        song: &Records,
        (all, beside): (&BTreeSet<Which>, &BTreeSet<Which>),
        heard: &Heard,
        (from, to): (i64, i64),
    ) -> (Moved, Vec<Which>) {
        let mut moved = Moved {
            on: BTreeMap::new(),
        };
        let mut lost = vec![];
        for which in all {
            let (node, id) = which;
            let of = setting(song, *node, id).filter(|of| of.can_be_automated());
            let Some(of) = of else {
                // With the node, everything that was to be heard of it is gone.
                continue;
            };
            // A macro is on none.
            let track = song.track_of(*node);
            let sets = self.was_set(*node, id);
            let sets: Vec<&WasSet> = sets.filter(|one| is_in(one, (from, to))).collect();
            let is_for = |one: &&WasSet| one.means.is_like(Means::of(of));
            let within = (Ticks(from), Ticks(to));
            let mut left = self.left_by_hand(*node, id, within);
            let is_beside = beside.contains(which);
            if heard.nodes.had_another(song, which, (from, to)) {
                if !is_beside {
                    lost.push(which.clone());
                }
                continue;
            }
            if !sets.iter().all(is_for)
                || !left.all(|means| means.is_like(Means::of(of)))
                || !sets.is_empty() && self.set_goes_back_to(*node, id).0 > from
            {
                lost.push(which.clone());
                continue;
            }
            let mut joins = Joins {
                song,
                which,
                zero: from,
                all: vec![],
            };
            let mut at = from;
            let mut had = vec![];
            for one in sets {
                let x = one.from.0.max(from);
                let y = one.until.map_or(to, |until| until.0.min(to));
                if at < x {
                    songs_own(&mut joins, track, heard, (at, x));
                }
                joins.was_set(of, one, (x, y));
                had.push((x - from, y - from));
                at = y;
            }
            if at < to {
                songs_own(&mut joins, track, heard, (at, to));
            }
            let points = joins.all;
            // A choice or a number that the setting can't have any more.
            if points.is_empty() || !points.iter().all(|point| can_be(of, &point.value)) {
                if !is_beside {
                    lost.push(which.clone());
                }
                continue;
            }
            let one = MovedOne {
                which: which.clone(),
                points,
                had,
                is_beside,
            };
            moved.on.entry(track).or_default().push(one);
        }
        (moved, lost)
    }

    /// Whether a setting stays where it is once it has automation: a hand, a ramp or a player set it last, and nobody has given it
    /// back since. One that had none and was turned by hand counts as if it had been there then.
    pub(super) fn is_to_stay(&self, which: &Which) -> bool {
        let Some(line) = self.taken.0.get(which) else {
            return false;
        };
        self.is_set((which.0, &which.1), self.in_force(line))
            .is_some()
            || self.was_turned_last(which)
    }
}

fn is_in(one: &WasSet, (from, to): (i64, i64)) -> bool {
    one.from.0 < to && one.until.is_none_or(|until| from < until.0)
}

/// A ramp's ends and what a window says are numbers, whatever the setting holds.
pub(crate) fn as_kept(of: &Setting, value: &Value) -> Value {
    match (of.holds, value) {
        (Hold::Whole { .. }, Value::Number(x)) => Value::Whole(x.round() as i64),
        (Hold::Number { .. }, Value::Whole(n)) => Value::Number(*n as f64),
        _ => value.clone(),
    }
}

pub(crate) fn can_be(of: &Setting, value: &Value) -> bool {
    match (of.holds, value) {
        (Hold::Number { low, high }, Value::Number(x)) => (low..=high).contains(x),
        (Hold::Whole { low, high }, Value::Whole(n)) => (low..=high).contains(n),
        (Hold::Choice(all), Value::Text(text)) => all.contains(&&**text),
        (Hold::Switch, Value::Switch(_)) => true,
        _ => false,
    }
}

/// The other settings that clips moved on a track where somebody had one that a clip moves too, or where clips that moved them
/// otherwise can become one. `is_elsewhere`: it doesn't go where it was heard, so all of it is written.
pub(super) fn beside(
    had: &BTreeSet<Which>,
    heard: &Heard,
    (from, to): (i64, i64),
    is_elsewhere: bool,
) -> BTreeSet<Which> {
    let mut all = BTreeSet::new();
    for spans in heard.tracks.values() {
        let sources = spans
            .iter()
            .filter_map(|span| span.under.as_ref().or(span.source.as_ref()));
        let curves = sources.flat_map(|source| &source.inside.curves);
        let on: BTreeSet<Which> = curves
            .map(|curve| (curve.node, curve.setting.clone()))
            .collect();
        let is_written = is_elsewhere || spans.iter().any(|span| !span.is_song);
        let is_mixed = || !is_one(&moving(spans, (from, to), 0), (from, to));
        if !on.is_disjoint(had) || is_written && is_mixed() {
            all.extend(on);
        }
    }
    all
}

/// Whether the same automation of a clip went on all the way.
pub(super) fn is_one(played: &[Moving], (from, to): (i64, i64)) -> bool {
    matches!(played, [one] if (one.from, one.to) == (from, to))
}

/// Whether a clip's automation or its loop was changed while it played.
pub(super) fn has_changed(spans: &[&Span]) -> bool {
    let mut all = BTreeMap::new();
    let sources = spans
        .iter()
        .filter_map(|span| span.under.as_ref().or(span.source.as_ref()));
    let mut clips = sources.filter_map(|source| Some((source.clip?, source)));
    clips.any(|(clip, source)| {
        let is = (source.repeats, &source.inside.curves);
        *all.entry(clip).or_insert(is) != is
    })
}

/// The curve of a clip that moved a setting in this stretch.
pub(super) fn clips_own<'a>(span: &'a Span, which: &Which) -> Option<(&'a NewCurve, i64, i64)> {
    let source = span.under.as_ref().or(span.source.as_ref())?;
    let mut curves = source.inside.curves.iter();
    let curve = curves.find(|curve| (curve.node, &curve.setting) == (which.0, &which.1))?;
    Some((curve, source.zero, source.repeats))
}

/// What the song itself gave: the clip that played, or the arrangement, or what's stored.
fn songs_own(joins: &mut Joins, track: Option<Id>, heard: &Heard, (from, to): (i64, i64)) {
    let spans = track.and_then(|track| heard.tracks.get(&track));
    let spans = spans.map_or(&[][..], Vec::as_slice);
    let mut at = from;
    let first = spans.partition_point(|span| span.to <= from);
    for span in &spans[first..] {
        if span.from >= to {
            break;
        }
        let Some((curve, zero, repeats)) = clips_own(span, joins.which) else {
            continue;
        };
        let (x, y) = (span.from.max(at), span.to.min(to));
        if x >= y {
            continue;
        }
        if at < x {
            arrangements(joins, heard, (at, x));
        }
        let into = Ticks((x - zero).rem_euclid(repeats));
        let song = joins.song;
        let part = song.curve_written_out(curve, Ticks(repeats), into, Ticks(y - x));
        joins.puts(part.unwrap_or_default(), x);
        at = y;
    }
    if at < to {
        arrangements(joins, heard, (at, to));
    }
}

/// What the arrangement gave, wherever the song was then.
fn arrangements(joins: &mut Joins, heard: &Heard, (from, to): (i64, i64)) {
    for (since, until, says) in heard.said(joins.which) {
        let (x, y) = (since.max(from), until.min(to));
        if x >= y {
            continue;
        }
        let Says { curve, stored } = says;
        if curve.is_empty() {
            if let Some(stored) = stored {
                joins.stays(stored, x);
            }
            continue;
        }
        for pass in heard.passes(x, y) {
            let running: Vec<Timed> = curve
                .iter()
                .map(|point| Timed {
                    at: Ticks(point.at.0 + pass.apart),
                    ..point.clone()
                })
                .collect();
            joins.curve(&running, (pass.from, pass.to));
        }
    }
}

/// Whether two curves give the same from one tick to before another. Without a point it's this value.
fn give_the_same(of: &Setting, (one, other): (&[Timed], &[Timed]), (from, to): (i64, i64)) -> bool {
    let near = one.iter().chain(other).map(|point| point.at.0);
    let near = near.flat_map(|at| [at - 1, at]).chain([from, to - 1]);
    let mut near = near.filter(|at| (from..to).contains(at));
    near.all(
        |at| match (value_at(of, one, at), value_at(of, other, at)) {
            (Some(a), Some(b)) => match (of.share(&a), of.share(&b)) {
                (Some(a), Some(b)) => (a - b).abs() <= SAME,
                _ => a == b,
            },
            (a, b) => a == b,
        },
    )
}

pub(super) fn value_at(of: &Setting, points: &[Timed], at: i64) -> Option<Value> {
    let next = points.partition_point(|point| point.at.0 <= at);
    let Some(from) = next.checked_sub(1).map(|n| &points[n]) else {
        return points.first().map(|first| first.value.clone());
    };
    let to = points.get(next).filter(|_| from.line);
    Some(match to {
        Some(to) => {
            let part = (at - from.at.0) as f64 / (to.at.0 - from.at.0) as f64;
            of.between(&from.value, &to.value, part)
        }
        None => from.value.clone(),
    })
}

impl Keep {
    /// What goes into the arrangement: everything that no clip has here, where it isn't there already. `in_clips` has the parts of
    /// each setting that are in a clip.
    pub(super) fn writes_moves(
        &mut self,
        song: &Records,
        moved: &Moved,
        in_clips: &BTreeMap<Which, Vec<(i64, i64)>>,
    ) {
        let long = self.until.0 - self.at.0;
        for one in moved.on.values().flatten().filter(|one| !one.is_beside) {
            let (node, id) = &one.which;
            let Some(of) = setting(song, *node, id) else {
                continue;
            };
            let there = Says::of(song, &one.which).points();
            let mut at = 0;
            let clips = in_clips.get(&one.which).into_iter().flatten().copied();
            for (x, y) in clips.chain([(long, long)]) {
                let (from, to) = (at, x);
                at = y;
                if from >= to {
                    continue;
                }
                let points: Vec<Timed> = one
                    .part(song, (from, to))
                    .into_iter()
                    .map(|point| Timed {
                        at: Ticks(point.at.0 + from + self.at.0),
                        ..point
                    })
                    .collect();
                let place = (self.at.0 + from, self.at.0 + to);
                if !give_the_same(of, (&points, &there), place) {
                    self.moved.insert(one.which.clone(), false);
                    self.moves.push(Move {
                        node: *node,
                        setting: id.clone(),
                        from: Ticks(place.0),
                        until: Ticks(place.1),
                        points,
                    });
                }
            }
        }
    }
}

impl Move {
    pub(super) fn put(&self, draft: &mut SongDraft<'_>) -> Result<(), Refusal> {
        draft.replace_stretch(ReplaceStretch {
            of: CurveOf {
                node: self.node,
                setting: self.setting.clone(),
                clip: None,
            },
            from: self.from,
            until: self.until,
            points: self.points.clone(),
            within: None,
            ends: Ends::AsBefore,
        })?;
        Ok(())
    }
}

/// The settings that the arrangement moves.
pub(super) fn in_the_arrangement(song: &Records) -> BTreeSet<Which> {
    let all = song
        .of(Kind::Curve)
        .filter(|(_, curve)| curve.owner().is_none());
    let all = all.filter_map(|(_, curve)| {
        let id = curve.get("setting")?.text()?;
        Some((curve.get("node")?.id()?, id.to_string()))
    });
    all.collect()
}

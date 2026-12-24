//! What a curve is at any place in the song, and where it may step. Those that go round are found from where the song is,
//! as notes are, so they're never written out, however long they go on. All ticks in here are the song's, but for what's asked
//! of a [`CurvePattern`]: that goes by the clock it counts.
use crate::place::Spot;
use crate::plan::{Curve, CurvePattern, Point, Set, Then};
use kit::describe::{Moves, Setting};
use time::Ticks;

#[cfg(test)]
mod tests;

const NEVER: Ticks = Ticks(i64::MAX);

impl CurvePattern {
    fn to_or_never(&self) -> Ticks {
        self.to.unwrap_or(NEVER)
    }

    /// Where in the song the time round began that this tick is in.
    fn began(&self, at: Ticks) -> i64 {
        at.0 - (at.0 - self.from.0 + self.into.0).rem_euclid(self.round.0)
    }

    /// The first tick from this one on where something may change. It has begun before that, and not ended yet.
    fn next_mark(&self, at: Ticks) -> Ticks {
        let began = self.began(at);
        let into = at.0 - began;
        if into == 0 {
            return at;
        }
        let point = self.points.get(first_from(&self.points, Ticks(into)));
        let next = point.map_or(self.round, |p| p.at.min(self.round));
        Ticks(began + next.0).min(self.to_or_never())
    }
}

impl Curve {
    /// What to add to a tick of the song to get the one its patterns count, with what the running one needs there.
    fn on(&self, running: i64) -> i64 {
        let counts = self.patterns.first().map(|round| round.counts);
        counts.map_or(0, |counts| counts.more(running))
    }
}

/// A curve's value at a place in ticks, once everything before `end` has been reached.
pub(crate) fn value(of: &Setting, curve: &Curve, end: Spot, place: f64) -> f32 {
    let (end, on) = (end.song, curve.on(end.running));
    let last = Ticks(end.0 - 1 + on);
    let round = (curve.patterns).partition_point(|round| round.to_or_never() <= last);
    match curve.patterns.get(round).filter(|round| round.from <= last) {
        Some(round) => {
            let began = round.began(last) - on;
            let end = Ticks(end.0 - began);
            along(of, &round.points, end, place - began as f64)
        }
        None => along(of, &curve.points, end, place),
    }
}

/// What a setting is set to just before this tick of the song, where the running clock says `running`: by the same sum as the
/// sound. So whatever takes over there can begin right where it is. Nothing for a recording.
pub fn value_before(of: &Setting, set: &Set, song: Ticks, running: Ticks) -> Option<f32> {
    let at = Spot {
        song,
        running: running.0 - song.0,
    };
    match set {
        Set::Still(value) => Some(*value),
        Set::Curve(curve) => Some(value_until(of, curve, at)),
        Set::Sample(_) => None,
    }
}

/// What a curve comes to by this tick, before anything on it.
pub(crate) fn value_until(of: &Setting, curve: &Curve, at: Spot) -> f32 {
    value(of, curve, at, at.song.0 as f64)
}

/// What it is from this tick on.
pub(crate) fn value_from(of: &Setting, curve: &Curve, at: Spot) -> f32 {
    let after = Spot {
        song: Ticks(at.song.0 + 1),
        ..at
    };
    value(of, curve, after, at.song.0 as f64)
}

fn along(of: &Setting, points: &[Point], end: Ticks, place: f64) -> f32 {
    let reached = first_from(points, end);
    let Some(p) = reached.checked_sub(1).map(|i| points[i]) else {
        return points.first().map_or(of.start, |p| p.value);
    };
    // What can only be set has no line to go along.
    let line = p.then == Then::Line && of.unit.moves() != Moves::Never;
    match points.get(reached).filter(|_| line) {
        Some(next) => {
            let part = (place - p.at.0 as f64) / (next.at.0 - p.at.0) as f64;
            of.between(p.value, next.value, part as f32)
        }
        None => p.value,
    }
}

/// Which point is the first that isn't before this tick.
fn first_from(points: &[Point], at: Ticks) -> usize {
    points.partition_point(|p| p.at < at)
}

/// Every tick from one to before another where the curve may step, in order: at a point, and where a round begins, comes
/// again or ends. `running`: what to add to these ticks to get the running ones.
pub(crate) fn marks(
    curve: &Curve,
    (start, end): (Ticks, Ticks),
    running: i64,
    mut take: impl FnMut(Ticks),
) {
    let on = curve.on(running);
    let mut from = start;
    while from < end {
        let point = curve.points.get(first_from(&curve.points, from));
        let mut next = point.map_or(NEVER, |p| p.at);
        let there = Ticks(from.0 + on);
        let round = (curve.patterns).partition_point(|round| round.to_or_never() < there);
        if let Some(round) = curve.patterns.get(round) {
            let mark = if round.from < there {
                round.next_mark(there)
            } else {
                round.from
            };
            next = next.min(Ticks(mark.0 - on));
        }
        if next >= end {
            return;
        }
        take(next);
        from = Ticks(next.0 + 1);
    }
}

pub(crate) fn check(setting: &Setting, curve: &Curve) -> Result<(), String> {
    let id = setting.id;
    check_points(setting, &curve.points)?;
    if curve
        .patterns
        .windows(2)
        .any(|p| p[0].counts != p[1].counts)
    {
        return Err(format!(
            "{id} has curves that go by both clocks, and it can only have one"
        ));
    }
    for (i, round) in curve.patterns.iter().enumerate() {
        let wrong = |what: &str| {
            Err(format!(
                "{id} has a curve from tick {} on that {what}",
                round.from.0
            ))
        };
        if round.to.is_some_and(|to| to <= round.from) {
            return wrong("ends before it begins");
        }
        let next = curve.patterns.get(i + 1);
        if next.is_some_and(|next| next.from < round.to_or_never()) {
            return wrong("goes on after the next one begins");
        }
        if round.round.0 < 1 || round.into.0 < 0 {
            return wrong("has to go round in 1 tick or more, and can't begin before its start");
        }
        check_points(setting, &round.points)?;
    }
    Ok(())
}

fn check_points(setting: &Setting, points: &[Point]) -> Result<(), String> {
    let id = setting.id;
    if points.is_empty() {
        return Err(format!("{id} has an empty curve"));
    }
    if points.windows(2).any(|p| p[0].at >= p[1].at) {
        return Err(format!("{id} has a curve whose points aren't in order"));
    }
    points.iter().try_for_each(|p| setting.check(p.value))
}

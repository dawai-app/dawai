//! What's performed beside the song, as whoever knows hands it over: who did it and what wins was worked out there.
use crate::clips::Plays;
use crate::values::number;
use engine::{Clock, Curve, CurvePattern, Note, Point, Set, Then};
use kit::describe::Setting;
use song::{Id, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use time::Ticks;

/// A line is a curve that begins once and never comes round again. So this is longer than anyone plays, and still leaves room to
/// add to it.
pub(crate) const NEVER_AGAIN: Ticks = Ticks(1 << 60);

/// What's performed beside the song. An empty one is the song by itself, as it's exported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Performed {
    /// What each track plays. One that isn't here plays the timeline.
    pub tracks: HashMap<Id, Plays>,
    /// The tracks that a player gives notes for, or has.
    pub players: HashMap<Id, ByPlayer>,
    /// By node, and then by setting. One that isn't here is set by the song.
    pub settings: HashMap<Id, BTreeMap<String, IsSet>>,
    /// The settings that a player moves in its first loops, by node and then by setting. **Only a render has these,** to measure a
    /// player that nobody hears. They come before `settings`.
    pub first_loops: HashMap<Id, BTreeMap<String, InLoops>>,
}

/// What a player gives for one setting in loops that come one after the other. Before them the song sets it, and it begins where it
/// was then. In a later loop that isn't here, and after the last one, it stays where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct InLoops {
    /// They go by the running clock, as a launched clip does. Otherwise by the song's.
    pub is_launched: bool,
    /// From where on the player has it. That can be partway in the first loop.
    pub begins: Ticks,
    /// In order.
    pub each: Vec<InLoop>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct InLoop {
    pub from: Ticks,
    pub long: Ticks,
    /// As in [`IsSet::Loop`].
    pub points: Arc<[(Ticks, Value, Then)]>,
}

/// What a player does on a track.
#[derive(Clone, Debug, PartialEq)]
pub struct ByPlayer {
    /// What began before this running tick of whoever plays it is over, and rings out: its loops are other ones each time.
    pub over: Ticks,
    /// What plays now. Without any that's what's written. While it's played there's one at most, and a render of a player's first
    /// loops has one for each, in order and all without a clip.
    pub given: Vec<Given>,
}

/// The notes a player gave for one of its loops. Everywhere else what's written plays.
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    /// They're for one time round of this clip. Without one they're for the whole track, and all that's written there is silent
    /// for as long, also where no clip is.
    pub clip: Option<Id>,
    /// Where the loop begins, also if the clip begins after that: in the song, or for a track that plays a launched clip on the
    /// running clock of whoever plays it.
    pub from: Ticks,
    pub long: Ticks,
    /// Where it's first heard, for one without a clip. Until there what's written plays, and a note held since `from` plays the rest,
    /// as in a clip that begins partway in its loop.
    pub begins: Ticks,
    /// Counted from `from`, and in order.
    pub notes: Arc<[Note]>,
}

/// What a setting is set to in the place of its curves and what's stored.
#[derive(Clone, Debug, PartialEq)]
pub enum IsSet {
    /// As the song would store it.
    Still(Value),
    /// From one value to another, by the running ticks of whoever plays it, evenly on the setting's own scale. It has the first
    /// value before that, and stays at the last.
    Line {
        from: (Ticks, f64),
        to: (Ticks, f64),
    },
    /// What a player gives for one of its loops. After the loop it stays at the value it has at its end.
    Loop {
        /// Where the loop begins, on the running clock of whoever plays it. That can be before the setting is the player's.
        from: Ticks,
        long: Ticks,
        /// Where the setting is until the first point.
        before: Value,
        /// Counted from where the loop begins. One outside the loop is never heard itself, but the part inside the loop of a line to
        /// it or from it is. Of two on one tick the later one counts.
        points: Arc<[(Ticks, Value, Then)]>,
    },
}

/// So far away nothing of a point is heard, and there's still room to add to it.
const FAR: i64 = NEVER_AGAIN.0 / 4;

fn point(at: Ticks, value: f32, then: Then) -> Point {
    Point { at, value, then }
}

/// A curve that's heard once, from one tick to another. `into` is how far in it begins.
fn once(
    counts: Clock,
    (from, to): (Ticks, Option<Ticks>),
    into: Ticks,
    points: Arc<[Point]>,
) -> CurvePattern {
    CurvePattern {
        counts,
        from,
        to,
        round: NEVER_AGAIN,
        into,
        points,
    }
}

fn still(value: f32) -> Arc<[Point]> {
    Arc::from([point(Ticks(0), value, Then::Hold)])
}

/// The curve of one loop from a player's points, and how far into it the loop begins.
fn curve_of(
    of: &Setting,
    before: f32,
    points: &[(Ticks, Value, Then)],
) -> Option<(Arc<[Point]>, Ticks)> {
    let mut all: Vec<Point> = points
        .iter()
        .map(|(at, value, then)| {
            // They can be anywhere.
            let at = Ticks(at.0.clamp(-FAR, FAR));
            Some(point(at, number(of, value)?, *then))
        })
        .collect::<Option<_>>()?;
    all.sort_by_key(|point| point.at);
    all.reverse();
    all.dedup_by_key(|point| point.at);
    all.reverse();
    if all.first().is_none_or(|first| first.at.0 > 0) {
        all.insert(0, point(Ticks(0), before, Then::Hold));
    }
    // A round begins at its first point, so if that's before the loop, the loop begins so far into the round.
    let into = Ticks(-all[0].at.0);
    for point in &mut all {
        point.at.0 += into.0;
    }
    Some((all.into(), into))
}

/// What a player's points become: one time round of a curve, and then the last value for good.
fn of_a_loop(
    of: &Setting,
    (from, long): (Ticks, Ticks),
    before: f32,
    points: &[(Ticks, Value, Then)],
) -> Option<Set> {
    if long.0 <= 0 || long.0 >= FAR {
        return Some(Set::Still(before));
    }
    let (points, into) = curve_of(of, before, points)?;
    let end = Ticks(from.0 + long.0);
    let mut curve = Curve {
        points: still(before),
        patterns: vec![once(Clock::Running, (from, Some(end)), into, points)],
    };
    let last = engine::value_before(of, &Set::Curve(curve.clone()), end, end)?;
    let stays = once(Clock::Running, (end, None), Ticks(0), still(last));
    curve.patterns.push(stays);
    Some(Set::Curve(curve))
}

/// The song's own until the player begins, then each of its loops, and then the last value for good.
fn of_loops(of: &Setting, own: Option<&Set>, loops: &InLoops) -> Option<Set> {
    let mut curve = match own {
        Some(Set::Curve(curve)) => curve.clone(),
        Some(Set::Still(value)) => Curve {
            points: still(*value),
            patterns: vec![],
        },
        Some(Set::Sample(_)) => return None,
        None => Curve {
            points: still(of.start),
            patterns: vec![],
        },
    };
    let begins = loops.begins;
    curve.patterns.retain(|one| one.from < begins);
    if let Some(last) = curve.patterns.last_mut() {
        last.to = Some(last.to.map_or(begins, |to| to.min(begins)));
    }
    let was = |curve: &Curve, at| engine::value_before(of, &Set::Curve(curve.clone()), at, at);
    let counts = match loops.is_launched {
        true => Clock::Running,
        false => Clock::Song,
    };
    let mut at = begins;
    for one in &loops.each {
        let before = was(&curve, at)?;
        if at < one.from {
            let stays = once(counts, (at, Some(one.from)), Ticks(0), still(before));
            curve.patterns.push(stays);
        }
        let from = one.from.max(begins);
        let (points, into) = curve_of(of, before, &one.points)?;
        let into = Ticks(into.0 + from.0 - one.from.0);
        at = Ticks(one.from.0 + one.long.0);
        curve
            .patterns
            .push(once(counts, (from, Some(at)), into, points));
    }
    let last = was(&curve, at)?;
    curve
        .patterns
        .push(once(counts, (at, None), Ticks(0), still(last)));
    Some(Set::Curve(curve))
}

impl Performed {
    /// What the song has for this setting, or what a player's first loops make of it.
    pub(crate) fn in_first_loops(&self, node: Id, of: &Setting, own: Option<Set>) -> Option<Set> {
        let loops = self.loops_of(node, of);
        let set = loops.and_then(|loops| of_loops(of, own.as_ref(), loops));
        set.or(own)
    }

    fn loops_of(&self, node: Id, of: &Setting) -> Option<&InLoops> {
        self.first_loops.get(&node)?.get(of.id)
    }

    /// A value that isn't one of this setting's sets nothing, so the song's own is heard. One value the engine refuses would keep
    /// it from the whole plan.
    pub(crate) fn set(&self, node: Id, of: &Setting) -> Option<Set> {
        if self.loops_of(node, of).is_some() {
            return None;
        }
        match self.settings.get(&node)?.get(of.id)? {
            IsSet::Still(value) => number(of, value).map(Set::Still),
            IsSet::Loop {
                from,
                long,
                before,
                points,
            } => of_a_loop(of, (*from, *long), number(of, before)?, points),
            IsSet::Line { from, to } => {
                let [first, last] = [from.1, to.1].map(|x| number(of, &Value::Number(x)));
                let (first, last) = (first?, last?);
                let long = Ticks(to.0.0 - from.0.0);
                if long.0 <= 0 || long >= NEVER_AGAIN {
                    return Some(Set::Still(last));
                }
                let point = |at, value, then| Point { at, value, then };
                let points = Arc::from([
                    point(Ticks(0), first, Then::Line),
                    point(long, last, Then::Hold),
                ]);
                Some(Set::Curve(Curve {
                    points: Arc::from([point(Ticks(0), first, Then::Hold)]),
                    patterns: vec![CurvePattern {
                        counts: Clock::Running,
                        from: from.0,
                        to: None,
                        round: NEVER_AGAIN,
                        into: Ticks(0),
                        points,
                    }],
                }))
            }
        }
    }
}

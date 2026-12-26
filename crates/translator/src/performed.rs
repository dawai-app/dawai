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
const NEVER_AGAIN: Ticks = Ticks(1 << 60);

/// What's performed beside the song. An empty one is the song by itself, as it's exported.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Performed {
    /// What each track plays. One that isn't here plays the timeline.
    pub tracks: HashMap<Id, Plays>,
    /// The tracks that a player gives notes for, or has.
    pub players: HashMap<Id, ByPlayer>,
    /// By node, and then by setting. One that isn't here is set by the song.
    pub settings: HashMap<Id, BTreeMap<String, IsSet>>,
}

/// What a player does on a track.
#[derive(Clone, Debug, PartialEq)]
pub struct ByPlayer {
    /// What began before this running tick of whoever plays it is over, and rings out: its loops are other ones each time.
    pub over: Ticks,
    /// What plays now. Without it that's what's written.
    pub given: Option<Given>,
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
    /// Where it's first heard, for one without a clip. Between `from` and there the track is silent, and a note held since then plays
    /// the rest, as in a clip that begins partway in its loop.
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

/// What a player's points become: one time round of a curve, and then the last value for good.
fn of_a_loop(
    of: &Setting,
    (from, long): (Ticks, Ticks),
    before: f32,
    points: &[(Ticks, Value, Then)],
) -> Option<Set> {
    // Points can be anywhere. So far away nothing of them is heard, and there's still room to add to it.
    let far = NEVER_AGAIN.0 / 4;
    if long.0 <= 0 || long.0 >= far {
        return Some(Set::Still(before));
    }
    let point = |at, value, then| Point { at, value, then };
    let mut all: Vec<Point> = points
        .iter()
        .map(|(at, value, then)| {
            let at = Ticks(at.0.clamp(-far, far));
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
    let once = |from, to, into, points| CurvePattern {
        counts: Clock::Running,
        from,
        to,
        round: NEVER_AGAIN,
        into,
        points,
    };
    let end = Ticks(from.0 + long.0);
    let mut curve = Curve {
        points: Arc::from([point(Ticks(0), before, Then::Hold)]),
        patterns: vec![once(from, Some(end), into, all.into())],
    };
    let last = engine::value_before(of, &Set::Curve(curve.clone()), end, end)?;
    let stays = Arc::from([point(Ticks(0), last, Then::Hold)]);
    curve.patterns.push(once(end, None, Ticks(0), stays));
    Some(Set::Curve(curve))
}

impl Performed {
    /// A value that isn't one of this setting's sets nothing, so the song's own is heard. One value the engine refuses would keep
    /// it from the whole plan.
    pub(crate) fn set(&self, node: Id, of: &Setting) -> Option<Set> {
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

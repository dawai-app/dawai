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

/// The notes a player gave for one time round of a clip. Everywhere else the clip plays what's written.
#[derive(Clone, Debug, PartialEq)]
pub struct Given {
    pub clip: Id,
    /// Where that time round begins, also if the clip begins after that: in the song, or for a launched clip on the running
    /// clock of whoever plays it.
    pub from: Ticks,
    pub long: Ticks,
    /// Counted from there, and in order.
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
}

impl Performed {
    /// A value that isn't one of this setting's sets nothing, so the song's own is heard. One value the engine refuses would keep
    /// it from the whole plan.
    pub(crate) fn set(&self, node: Id, of: &Setting) -> Option<Set> {
        match self.settings.get(&node)?.get(of.id)? {
            IsSet::Still(value) => number(of, value).map(Set::Still),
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

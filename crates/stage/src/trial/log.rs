//! A stand-in for the log of #98.
use crate::Place;
use crate::clock::Clock;
use song::{Fact, Id};
use std::sync::Arc;

/// What a track plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plays {
    Song,
    /// A clip of the grid, and the running tick it began on.
    Clip(Id, i64),
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct N {
    pub id: Id,
    pub at: i64,
    pub len: i64,
    pub pitch: i64,
    pub vel: i64,
}

/// The notes a player gave for one loop of a clip, in place of the clip's own.
#[derive(Debug)]
pub struct Given {
    pub clip: Id,
    pub from: i64,
    pub long: i64,
    /// Their ids are made up, and different in each loop.
    pub notes: Arc<Vec<N>>,
}

#[derive(Clone, Debug)]
pub enum What {
    Landed(Vec<Fact>),
    Plays {
        track: Id,
        was: Plays,
        now: Plays,
    },
    /// A jump by hand, another stretch to go round, or a new tempo or signature.
    Course {
        was: Clock,
        now: Clock,
        jumped: bool,
    },
    /// Playing goes on after a pause.
    Resumed,
    Given {
        track: Id,
        was: Option<Arc<Given>>,
        now: Option<Arc<Given>>,
    },
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub at: Place,
    pub what: What,
}

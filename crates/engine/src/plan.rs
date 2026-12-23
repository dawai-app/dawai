//! What to play, as plain data. Whoever writes one works out what a song means. Here it's only nodes and cables.
use kit::Audio;
use kit::describe::Def;
use std::sync::Arc;
use time::{Ticks, TimeMap};

pub struct Plan {
    pub time: TimeMap,
    pub tracks: Vec<Track>,
    /// In any order. Several can go into one place: they're added up.
    pub cables: Vec<Cable>,
    /// The node whose sound goes to the speakers.
    pub heard: NodeId,
}

/// Nodes that belong together. They run next to each other where the cables allow it. A node that belongs to no track,
/// such as a macro for the whole song, goes in a track of its own.
#[derive(Default)]
pub struct Track {
    pub nodes: Vec<Node>,
}

/// The same node has the same id in every plan. Its random numbers come from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CableId(pub u64);

pub struct Node {
    pub id: NodeId,
    pub is: &'static Def,
    /// A node that's off lets sound through, just as late as when it's on. One that makes sound is silent, and a
    /// control moves nothing.
    pub on: bool,
    /// By the setting's id. One that isn't here is where its description starts it.
    pub set: Vec<(&'static str, Set)>,
    /// The entries of its list, if it has one.
    pub list: Vec<Entry>,
}

impl Node {
    /// Switched on, with every setting where it starts.
    pub fn new(id: NodeId, is: &'static Def) -> Self {
        Node {
            id,
            is,
            on: true,
            set: vec![],
            list: vec![],
        }
    }
}

/// What sets a setting, before cables move it. In its own unit.
#[derive(Clone, Debug)]
pub enum Set {
    Still(f32),
    Curve(Curve),
    /// Nothing while it's still loading.
    Sample(Option<Arc<Audio>>),
}

/// A setting that changes along the song.
#[derive(Clone, Debug, Default)]
pub struct Curve {
    /// In order, no two at one place, and at least one. Before the first it has the first one's value, and after the
    /// last the last one's.
    pub points: Vec<Point>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Ticks,
    pub value: f32,
    pub then: Then,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    /// Stays until the next point.
    Hold,
    /// Goes in a line to the next point, along the scale of the setting's unit.
    Line,
}

pub struct Entry {
    /// Stays the same while other entries come and go.
    pub id: u32,
    /// All of them, in the order of the list's description.
    pub values: Vec<EntryValue>,
}

pub enum EntryValue {
    /// In its own unit, a switch as 0 or 1, or which choice.
    Number(f32),
    Sample(Option<Arc<Audio>>),
    Text(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Cable {
    pub id: CableId,
    pub from: NodeId,
    pub to: NodeId,
    pub into: Goes,
}

/// Where a cable goes in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    Sound,
    Trigger,
    /// Into a setting, and how far it moves it, as a song writes it: 7 for "+7 st", 2 for "x2".
    Setting(&'static str, f32),
}

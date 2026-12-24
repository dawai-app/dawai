//! What to play, as plain data. Whoever writes one works out what a song means. Here it's only nodes and cables.
use kit::Audio;
use kit::describe::Def;
use std::sync::Arc;
use time::{Ticks, TimeMap};

#[derive(Clone)]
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
#[derive(Clone, Default)]
pub struct Track {
    pub nodes: Vec<Node>,
    /// The notes of every node here that takes notes, and of every box. In order, and none starts before the last one
    /// has ended.
    pub plays: Vec<Pattern>,
    /// What began on this track before this running tick, counted since the player began, is over: it rings out, whether
    /// `plays` has it or not. For a track whose notes are other ones each time round. Without it, a note that isn't in `plays`
    /// any more was taken out, and fades. A pattern that begins right there goes on with none of it: what's held plays its rest.
    pub over: Option<Ticks>,
    /// The node whose sound says how loud the track is: see [`Remote::levels`](crate::Remote::levels).
    pub loud: Option<NodeId>,
}

/// What the places of a [`Pattern`] or a [`CurvePattern`] count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Clock {
    /// The song's ticks. Where the song goes back or elsewhere, notes are let go and a curve steps.
    #[default]
    Song,
    /// The running ticks since the player began, which only go on. So it plays on evenly, whatever the song does. The song's
    /// tempo still counts, and when the song stands still it's silent.
    Running,
}

/// Notes that go round in one stretch of the song.
#[derive(Clone, Debug)]
pub struct Pattern {
    /// All of a track's have the same. A plan in which a track goes over to the other one has it begin afresh.
    pub counts: Clock,
    /// Where it begins, and where it ends if it does. Notes still held there are let go.
    pub from: Ticks,
    pub to: Option<Ticks>,
    /// How long it is before the notes come again. A note still held then is let go.
    pub round: Ticks,
    /// How far into that it begins.
    pub into: Ticks,
    /// In order of `at`. They're shared, so that a new plan needn't copy those that stay the same.
    pub notes: Arc<[Note]>,
}

/// It's known by its track, its key and where in the song it's written to begin. Its luck comes from the last two and its
/// box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Note {
    /// Counted from the start of the round. One that's past its end is never played.
    pub at: Ticks,
    pub long: Ticks,
    /// From 0 to 127. 60 is C4.
    pub key: u8,
    /// How hard it's played, from 1 to 127.
    pub velocity: u8,
}

/// The same node has the same id in every plan. Its random numbers come from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CableId(pub u64);

#[derive(Clone)]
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
    /// For a Notes box: the nodes it runs once for each note. Their cables are in the plan with all the others. Sound
    /// that goes from one of them into the box itself is where a voice leaves.
    pub holds: Vec<Node>,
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
            holds: vec![],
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
    pub points: Arc<[Point]>,
    /// Curves that go round in one stretch of the song each, and are heard there instead of `points`. In order, and none
    /// starts before the last one has ended.
    ///
    /// `points` always count the song's ticks. These may not, but then all of them.
    pub patterns: Vec<CurvePattern>,
}

/// A curve that goes round, as the notes of a [`Pattern`] do.
#[derive(Clone, Debug)]
pub struct CurvePattern {
    pub counts: Clock,
    /// Where it begins, and where it ends if it does.
    pub from: Ticks,
    pub to: Option<Ticks>,
    /// How long it is before the curve comes again.
    pub round: Ticks,
    /// How far into that it begins.
    pub into: Ticks,
    /// As in [`Curve`], but counted from the start of the round. A line to one that's past its end is cut off there.
    pub points: Arc<[Point]>,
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

#[derive(Clone)]
pub struct Entry {
    /// Stays the same while other entries come and go.
    pub id: u32,
    /// All of them, in the order of the list's description.
    pub values: Vec<EntryValue>,
}

#[derive(Clone)]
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

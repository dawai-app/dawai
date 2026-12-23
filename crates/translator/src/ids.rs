//! The song's ids and the engine's.
use engine::{CableId, NodeId};
use song::{Id, Kind};

/// A song's numbers never get this high, so the few things the translator adds itself have it set.
const ADDED: u64 = 1 << 63;

/// What the engine calls a node of the song. It's the number alone, because random numbers come from it: it mustn't
/// change when the song gets a new kind of record.
pub fn node_id(node: Id) -> NodeId {
    NodeId(node.number())
}

/// What the engine calls a cable of the song, such as one to shut for a solo.
pub fn cable_id(cable: Id) -> CableId {
    CableId(cable.number())
}

/// What the song calls a node of the engine, such as one that failed. For a node the translator added, it's the track it
/// was added to.
pub fn song_id(node: NodeId) -> Id {
    let kind = if node.0 & ADDED == 0 {
        Kind::Node
    } else {
        Kind::Track
    };
    Id::new(kind, node.0 & Id::LAST_NUMBER)
}

/// What the engine calls the node that has everything that goes into a track's mute, for a cable that leaves from there.
pub(crate) fn beside_mute(of: Id) -> NodeId {
    NodeId(ADDED | of.number())
}

/// What the engine calls the copy of a cable that goes to such a node.
pub(crate) fn copy_id(of: Id) -> CableId {
    CableId(ADDED | of.number())
}

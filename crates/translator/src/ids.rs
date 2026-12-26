//! The song's ids and the engine's.
use engine::{CableId, NodeId};
use song::{Id, Kind};

/// A song's numbers never get this high, so the few things the translator adds itself have it set.
const ADDED: u64 = 1 << 63;

/// Everything of a [`Guest`](crate::Guest) has this set, and its number above the numbers of the small song it's made in.
const GUEST: u64 = 1 << 62;
const GUESTS_NUMBER: u32 = 32;
const MOST_GUESTS: u32 = 1 << 30;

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
/// was added to. Nothing for a node of a guest, because that isn't in the song.
pub fn song_id(node: NodeId) -> Option<Id> {
    if is_guests(node) {
        return None;
    }
    let kind = if node.0 & ADDED == 0 {
        Kind::Node
    } else {
        Kind::Track
    };
    Some(Id::new(kind, node.0 & Id::LAST_NUMBER))
}

/// Whether it's a node of a guest.
pub fn is_guests(node: NodeId) -> bool {
    node.0 & GUEST != 0
}

/// What the engine calls a node of the small song that a guest is made in.
pub(crate) fn guest_node(node: NodeId, number: u32) -> NodeId {
    NodeId(guests(node.0, number))
}

pub(crate) fn guest_cable(cable: CableId, number: u32) -> CableId {
    CableId(guests(cable.0, number))
}

fn guests(id: u64, number: u32) -> u64 {
    GUEST | u64::from(number % MOST_GUESTS) << GUESTS_NUMBER | id
}

/// What the engine calls the node that has everything that goes into a track's mute, for a cable that leaves from there.
pub(crate) fn beside_mute(of: Id) -> NodeId {
    NodeId(ADDED | of.number())
}

/// What the engine calls the copy of a cable that goes to such a node.
pub(crate) fn copy_id(of: Id) -> CableId {
    CableId(ADDED | of.number())
}

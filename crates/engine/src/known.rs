//! Which nodes go on when another plan takes over. One that goes on keeps everything it has: its echo, its phase, its notes.
//! Any other one is new, and the one before it leaves.
use crate::plan::{Cable, Entry, EntryValue, Goes, Node, NodeId, Set};
use crate::settings::most;
use kit::describe::Gives;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// The nodes and cables of one plan, looked at for this.
///
/// `patch` in crates/translator/src/held.rs goes by the same rule for boxes, to tell which tracks have to begin afresh when a
/// version is opened. Change both together.
pub(crate) struct Patches<'a> {
    /// Those that aren't in a box, in the order they're given.
    pub nodes: Vec<&'a Node>,
    /// By the box, everything else that its patch is made of.
    boxes: HashMap<NodeId, Patch<'a>>,
}

/// What a box's voices are made of, besides the nodes in it. All in order, so that two can be compared.
#[derive(Default)]
struct Patch<'a> {
    /// The cables that stay in it or leave its voices.
    cables: Vec<&'a Cable>,
    /// The nodes in it that something outside follows.
    leaves: Vec<NodeId>,
    /// The settings in it that something outside moves at every sample.
    fast: Vec<(NodeId, &'static str)>,
    /// The settings of the box itself that a cable moves.
    moved: Vec<&'static str>,
}

impl<'a> Patches<'a> {
    pub fn new(
        nodes: impl IntoIterator<Item = &'a Node>,
        cables: impl IntoIterator<Item = &'a Cable>,
    ) -> Self {
        let nodes: Vec<_> = nodes.into_iter().collect();
        let holds = || nodes.iter().filter(|node| node.is.holds_nodes);
        let mut boxes: HashMap<_, _> = holds().map(|b| (b.id, Patch::default())).collect();
        // Every node there is, and the box it's in.
        let mut all: HashMap<NodeId, (&Node, Option<NodeId>)> = HashMap::new();
        for node in &nodes {
            all.insert(node.id, (node, None));
            all.extend(node.holds.iter().map(|n| (n.id, (n, Some(node.id)))));
        }
        for cable in cables {
            let (Some(&(from, out_of)), Some(&(to, within))) =
                (all.get(&cable.from), all.get(&cable.to))
            else {
                continue; // a mistake that's refused later on
            };
            let exits = out_of == Some(cable.to) && cable.into == Goes::Sound;
            if let Some(patch) = out_of.and_then(|b| boxes.get_mut(&b)) {
                if exits || out_of == within {
                    patch.cables.push(cable);
                    continue;
                }
                patch.leaves.push(cable.from);
            }
            let Goes::Setting(id, _) = cable.into else {
                continue;
            };
            if let Some(patch) = within.and_then(|b| boxes.get_mut(&b)) {
                let fast = to.is.setting(id).is_some_and(|setting| setting.fast);
                if fast && from.is.gives != Gives::Control {
                    patch.fast.push((cable.to, id));
                }
            } else if let Some(patch) = boxes.get_mut(&cable.to) {
                patch.moved.push(id);
            }
        }
        for patch in boxes.values_mut() {
            patch.cables.sort_by(|a, b| in_order(a, b));
            patch.leaves.sort_unstable();
            patch.leaves.dedup();
        }
        Patches { nodes, boxes }
    }

    /// The most notes this box could ever be set to play at once.
    pub fn voices(&self, node: &Node) -> f32 {
        let moved = self.boxes.get(&node.id).map_or(&[][..], |b| &b.moved);
        let Some(setting) = node.is.setting("voices") else {
            return 0.0;
        };
        let set = node.set.iter().rfind(|(id, _)| *id == setting.id);
        let start = Set::Still(setting.start);
        let set = set.map_or(&start, |(_, set)| set);
        most(setting, set, moved.contains(&setting.id))
    }

    /// Those in `now` that go on with what they have in `self`. `room` is how many notes a box was made for.
    pub fn go_on(&self, now: &Patches, room: impl Fn(NodeId) -> f32) -> HashSet<NodeId> {
        let was: HashMap<_, _> = self.nodes.iter().map(|node| (node.id, *node)).collect();
        let goes_on = |node: &&&Node| {
            let Some(was) = was.get(&node.id) else {
                return false;
            };
            let boxes = (self.boxes.get(&node.id), now.boxes.get(&node.id));
            is_same(was, node)
                && match boxes {
                    (Some(a), Some(b)) => {
                        same_nodes(was, node) && a.is_same(b) && now.voices(node) <= room(node.id)
                    }
                    _ => true,
                }
        };
        let on = now.nodes.iter().filter(goes_on);
        on.map(|node| node.id).collect()
    }
}

impl Patch<'_> {
    /// Whether voices made for this one can play the other. How far a cable moves a setting is only a number.
    fn is_same(&self, now: &Patch) -> bool {
        let cables = self.cables.iter().zip(&now.cables);
        self.cables.len() == now.cables.len()
            && cables.into_iter().all(|(a, b)| in_order(a, b).is_eq())
            && self.leaves == now.leaves
            // There's room for what moves a setting at every sample only where something did.
            && now.fast.iter().all(|fast| self.fast.contains(fast))
    }
}

/// By where cables go, not by their ids or how far they move something.
fn in_order(a: &Cable, b: &Cable) -> Ordering {
    let key = |cable: &Cable| {
        let into = match cable.into {
            Goes::Sound => (0, ""),
            Goes::Trigger => (1, ""),
            Goes::Setting(id, _) => (2, id),
        };
        (cable.from, cable.to, into)
    };
    key(a).cmp(&key(b))
}

/// Switched off and on again it's a new one, so one that failed tries again.
fn is_same(was: &Node, now: &Node) -> bool {
    was.is.id == now.is.id && was.on == now.on
}

/// Whether two boxes hold the same nodes, in whatever order, each with the same entries in its list.
fn same_nodes(was: &Node, now: &Node) -> bool {
    let before: HashMap<_, _> = was.holds.iter().map(|node| (node.id, node)).collect();
    let same = |now: &Node| {
        let was = before.get(&now.id);
        was.is_some_and(|was| is_same(was, now) && same_entries(&was.list, &now.list))
    };
    was.holds.len() == now.holds.len() && now.holds.iter().all(same)
}

/// Numbers and names may differ, and a recording may have arrived where there was none: no note plays it yet.
fn same_entries(was: &[Entry], now: &[Entry]) -> bool {
    let same = |now: &Entry| {
        let Some(was) = was.iter().find(|was| was.id == now.id) else {
            return false;
        };
        let mut values = was.values.iter().zip(&now.values);
        values.all(|(was, now)| match (was, now) {
            (EntryValue::Sample(Some(was)), EntryValue::Sample(Some(now))) => Arc::ptr_eq(was, now),
            (EntryValue::Sample(Some(_)), EntryValue::Sample(None)) => false,
            _ => true,
        })
    };
    was.len() == now.len() && now.iter().all(same)
}

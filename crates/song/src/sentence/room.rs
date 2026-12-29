//! One device that was added, or moved to another track, when the rest of the change only makes room for it. Then the title is
//! about the device alone, and the lines say the rest.
use super::items::{Item, Items};
use super::names::Side::{self, After, Before};
use crate::{Id, Kind};

/// Where a sound cable comes from and what it goes into.
type Way = (Id, Id);

impl Items<'_> {
    /// `added Compressor to Pad`, or `moved Drums from Bass to Track 1`. Nothing if it did anything else too.
    pub(super) fn one_device(&self, items: &[Item]) -> Option<String> {
        let is_it = |item: &&Item| {
            let id = item.id();
            let [was, is] = [Before, After].map(|side| self.sides.track(side, id));
            id.kind() == Kind::Node
                && match item {
                    Item::Made(_) => is.is_some(),
                    Item::Moved(_) => was.is_some() && is.is_some() && was != is,
                    _ => false,
                }
        };
        let device = items.iter().find(is_it)?;
        let id = device.id();
        let [was, is] = [Before, After].map(|side| self.ways(side));
        let makes_room = |item: &Item| match item {
            // The new track it's on.
            Item::Made(track) if track.kind() == Kind::Track => {
                self.sides.track(After, id) == Some(*track)
            }
            Item::Made(cable) | Item::Gone(cable) | Item::Rewired(cable)
                if cable.kind() == Kind::Cable =>
            {
                [(Before, &is), (After, &was)].iter().all(|(side, other)| {
                    let is_there = self.sides.get(*side, *cable).is_some();
                    !is_there
                        || self
                            .way(*side, *cable)
                            .is_some_and(|way| self.joins(*side, id, way, other))
                })
            }
            _ => false,
        };
        let mut rest = items.iter().filter(|item| item.id() != id);
        let is_alone = items.iter().filter(|item| item.id() == id).count() == 1;
        (is_alone && rest.all(makes_room)).then(|| self.title(device))
    }

    /// Whether this way is one into or out of the device, on the track it's on. Or else it's between two that the device is
    /// between on the other side of the change.
    fn joins(&self, side: Side, device: Id, (from, to): Way, other: &[Way]) -> bool {
        if from == device || to == device {
            let track = |id| self.sides.track(side, id);
            return track(from) == track(to);
        }
        other.contains(&(from, device)) && other.contains(&(device, to))
    }

    /// All the sound cables that were touched, as they are on this side.
    fn ways(&self, side: Side) -> Vec<Way> {
        let cables = self.sides.touched().filter(|id| id.kind() == Kind::Cable);
        cables.filter_map(|cable| self.way(side, cable)).collect()
    }

    /// Nothing for a cable that moves a setting or goes into a trigger, or if it isn't there.
    fn way(&self, side: Side, cable: Id) -> Option<Way> {
        let [from, to] = ["from", "to"].map(|field| self.sides.named(side, cable, field));
        let (from, to) = (from?, to?);
        let into = self.sides.get(side, cable)?.get("into");
        let is_sound = match self.sides.node(side, to) {
            Some(node) => into.and_then(|into| into.text()) == node.inputs.first().copied(),
            None => true,
        };
        is_sound.then_some((from, to))
    }
}

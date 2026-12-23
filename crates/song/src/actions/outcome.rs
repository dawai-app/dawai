//! What a whole edit did, as data: the song before it against the song after it, never step by step.
use super::Cleared;
use super::joining::Flow;
use crate::{Fact, Id, Kind, Part, Records, Value, lookup};
use std::collections::BTreeSet;

type Ids = BTreeSet<Id>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Everything that's new.
    pub made: Vec<Id>,
    /// Everything that's gone, also what went along with something else.
    pub gone: Vec<Id>,
    /// Each new box that was put round a new node, and that node, if both are still there like that.
    pub boxes: Vec<(Id, Id)>,
    /// New tracks that nothing comes out of: no source on them reaches their way out, and no other track goes into them.
    pub silent: Vec<Id>,
    /// New nodes that make or take sound, and whose sound goes nowhere.
    pub unheard: Vec<Id>,
    /// Tracks that went to another track before, and don't now.
    pub go_nowhere: Vec<Id>,
    /// Nodes that had a trigger before, and don't now.
    pub lost_trigger: Vec<Id>,
    /// Controls that moved something before, and don't now.
    pub move_nothing: Vec<Id>,
    /// What a swapped node had that the new one has no place for. Each was there before the edit, so its names are in the song
    /// as it was then.
    pub cleared: Vec<Cleared>,
    /// Each track or node that was copied, and its copy, if that's still there. Not what's in them.
    pub copied: Vec<(Id, Id)>,
    /// What stayed with the first one when a track was copied: its players, and cables by which its controls move something
    /// outside it.
    pub left_out: Vec<Id>,
}

/// What can be seen of a song that an outcome compares.
pub(super) struct See {
    there: Ids,
    silent: Ids,
    unheard: Ids,
    nowhere: Ids,
    triggered: Ids,
    moving: Ids,
}

impl See {
    pub fn new(records: &Records) -> See {
        let node = |id| lookup::node(records, id);
        let all = [Kind::Track, Kind::Node].into_iter();
        let there: Ids = all
            .flat_map(|kind| records.of(kind))
            .map(|(id, _)| id)
            .collect();
        let tracks = || there.iter().copied().filter(|id| id.kind() == Kind::Track);
        let nodes = || there.iter().copied().filter(|id| id.kind() == Kind::Node);
        let is_silent = |track: &Id| {
            let flow = Flow::new(records, *track);
            let out = flow.end(Part::Out);
            !flow.comes_in() && !flow.sounds(out)
        };
        let is_unheard = |id: &Id| {
            let Some(record) = records.get(*id) else {
                return false;
            };
            let Some(holder) = record.owner().filter(|_| record.get("own").is_none()) else {
                return false;
            };
            let flow = Flow::new(records, holder);
            let on: Ids = flow.next(*id).map(|(cable, _)| cable).collect();
            // One that moves a setting, triggers something or goes to another track does something with its sound.
            let mut elsewhere = records
                .cables_from(*id)
                .filter(|(cable, _)| !on.contains(cable));
            node(*id).is_some_and(|n| n.gives_sound)
                && elsewhere.next().is_none()
                && !flow.reaches(*id, flow.end(Part::Out), None)
        };
        let is_triggered = |id: &Id| {
            let trigger = node(*id).and_then(|n| n.trigger());
            let into = |cable| Some(records.get(cable)?.get("into")?.text()? == trigger?);
            let cables = records.naming_of(*id, Kind::Cable);
            let mut cables =
                cables.filter(|cable| records.value(*cable, "to") == Some(Value::Id(*id)));
            cables.any(|cable| into(cable) == Some(true))
        };
        let is_moving = |id: &Id| {
            node(*id).is_some_and(|n| !n.gives_sound) && records.cables_from(*id).next().is_some()
        };
        See {
            silent: tracks().filter(is_silent).collect(),
            nowhere: tracks().filter(|id| records.goes_nowhere(*id)).collect(),
            unheard: nodes().filter(is_unheard).collect(),
            triggered: nodes().filter(is_triggered).collect(),
            moving: nodes().filter(is_moving).collect(),
            there,
        }
    }
}

impl Outcome {
    pub(super) fn between(
        before: &See,
        after: &See,
        facts: &[Fact],
        boxes: Vec<(Id, Id)>,
    ) -> Outcome {
        let (mut made, mut gone) = (Ids::new(), Ids::new());
        for fact in facts {
            match fact {
                Fact::Made(id, _) => drop(made.insert(*id)),
                // What was made and removed again on the way was never there.
                Fact::Gone(id, _) if !made.remove(id) => drop(gone.insert(*id)),
                _ => {}
            }
        }
        let new = |all: &Ids| all.intersection(&made).copied().collect();
        let lost = |was: &Ids, is: &Ids| {
            let lost = was.difference(is).filter(|id| after.there.contains(id));
            lost.copied().collect()
        };
        let went_nowhere = after.nowhere.difference(&before.nowhere);
        Outcome {
            silent: new(&after.silent),
            unheard: new(&after.unheard),
            go_nowhere: went_nowhere
                .filter(|id| before.there.contains(id))
                .copied()
                .collect(),
            lost_trigger: lost(&before.triggered, &after.triggered),
            move_nothing: lost(&before.moving, &after.moving),
            boxes,
            cleared: vec![],
            copied: vec![],
            left_out: vec![],
            made: made.into_iter().collect(),
            gone: gone.into_iter().collect(),
        }
    }
}

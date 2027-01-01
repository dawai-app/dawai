//! What a whole edit did, as data: the song before it against the song after it, never step by step.
use super::curves::automation;
use super::joining::Flow;
use super::{Automated, Cleared, Deed, HearsAll, MovedBars, PastEnd, Unautomated};
use crate::{Fact, Id, Kind, Part, Record, Records, Value, lookup};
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
    /// What was triggered by only some of the sound that a track had, and is by all of its new one.
    pub hears_all: Vec<HearsAll>,
    /// Controls that moved something before, and don't now.
    pub move_nothing: Vec<Id>,
    /// What a swapped node had that the new one has no place for, and what a node couldn't keep when it was moved: cables, into a
    /// box or a rack or out of one, and to another track also its curves in clips. Each was there before the edit, so its names are in the song as it was then.
    pub cleared: Vec<Cleared>,
    /// Each track, rack, node or clip that was copied, and its copy, if that's still there. Not what's in them.
    pub copied: Vec<(Id, Id)>,
    /// Each clip on the timeline that was cut in two, and the new clip that's its second part, if that's still there: by a
    /// split, or because something was cleared or put in the middle of it. In the order they were cut. With
    /// [`SecondStays`](crate::SecondStays) it can be the first part that's new.
    pub cut: Vec<(Id, Id)>,
    /// What stayed with the first one when a track was copied: its players, and cables by which its controls or its
    /// sound move, trigger or feed something outside it. Of a clip that's copied or split: its players, and curves with no place
    /// on the other track. Those of a clip that's moved there are gone, so their names are in the song as it was.
    pub left_out: Vec<Id>,
    /// Each clip whose loop was doubled, if anything past the loop's end was removed for it: notes, or points of its curves.
    pub past_end: Vec<PastEnd>,
    /// Each curve for a setting that had none there before, and whether it covers the arrangement's. Not those of new nodes.
    pub automated: Vec<Automated>,
    /// Each setting that had a curve somewhere and has none there now, and what it follows instead.
    pub unautomated: Vec<Unautomated>,
    /// Each time it put bars into the song or took some out, in order. [`Song::edit_as`](crate::Song::edit_as) wants them.
    pub moved_bars: Vec<MovedBars>,
    /// The one larger action it was, if it was nothing else. It's for the title: see [`Song::edit_as`](crate::Song::edit_as).
    pub deed: Option<Deed>,
}

/// What an edit touched that an outcome asks about. So it takes as long as the edit is large, and not the song.
pub(super) struct Touched {
    made: Ids,
    gone: Ids,
    /// The nodes that can have lost or got a trigger, or something they move: each end that a changed cable had or has, and
    /// each node that's of another type now.
    nodes: Ids,
}

impl Touched {
    /// `records` is the song after these facts.
    pub fn by(facts: &[Fact], records: &Records) -> Touched {
        let (mut made, mut gone, mut nodes) = (Ids::new(), Ids::new(), Ids::new());
        for fact in facts {
            let id = fact.id();
            match fact {
                Fact::Made(..) => drop(made.insert(id)),
                // What was made and removed again on the way was never there.
                Fact::Gone(..) if !made.remove(&id) => drop(gone.insert(id)),
                _ => {}
            }
            match (id.kind(), fact) {
                (Kind::Cable, Fact::Made(_, cable) | Fact::Gone(_, cable)) => {
                    nodes.extend(ends(cable));
                }
                // If it's gone by now, that fact has the ends it had then.
                (Kind::Cable, Fact::Set { was, now, .. }) => {
                    nodes.extend([was, now].into_iter().flatten().filter_map(Value::id));
                    nodes.extend(records.get(id).into_iter().flat_map(ends));
                }
                (Kind::Node, Fact::Set { field, .. }) if field.is("is") => {
                    nodes.insert(id);
                }
                _ => {}
            }
        }
        nodes.retain(|id| id.kind() == Kind::Node);
        Touched { made, gone, nodes }
    }
}

fn ends(cable: &Record) -> impl Iterator<Item = Id> {
    let ends = ["from", "to"].into_iter();
    ends.filter_map(|end| cable.get(end)?.id())
}

/// What the touched nodes had before an edit, or have after it.
pub(super) struct Has {
    triggered: Ids,
    moving: Ids,
}

impl Has {
    pub fn new(records: &Records, touched: &Touched) -> Has {
        let node = |id| lookup::node(records, id);
        let is_triggered = |id: &&Id| {
            let trigger = node(**id).and_then(|n| n.trigger());
            let into = |cable| Some(records.get(cable)?.get("into")?.text()? == trigger?);
            let cables = records.naming_of(**id, Kind::Cable);
            let mut cables =
                cables.filter(|cable| records.value(*cable, "to") == Some(Value::Id(**id)));
            cables.any(|cable| into(cable) == Some(true))
        };
        let is_moving = |id: &&Id| {
            let goes = || records.cables_from(**id).next().is_some();
            // A macro on the tempo has no cable for that.
            let is_on_the_tempo = || records.value(**id, "tempo").is_some();
            node(**id).is_some_and(|n| !n.gives_sound) && (goes() || is_on_the_tempo())
        };
        let nodes = || touched.nodes.iter();
        Has {
            triggered: nodes().filter(is_triggered).copied().collect(),
            moving: nodes().filter(is_moving).copied().collect(),
        }
    }
}

fn is_silent(records: &Records, track: Id) -> bool {
    let flow = Flow::new(records, track);
    let out = flow.end(Part::Out);
    !flow.comes_in() && !flow.sounds(out)
}

fn is_unheard(records: &Records, id: Id) -> bool {
    let Some(record) = records.get(id) else {
        return false;
    };
    let Some(holder) = record.owner().filter(|_| record.get("own").is_none()) else {
        return false;
    };
    let flow = Flow::new(records, holder);
    let on: Ids = flow.next(id).map(|(cable, _)| cable).collect();
    // One that moves a setting, triggers something or goes to another track does something with its sound.
    let mut elsewhere = records
        .cables_from(id)
        .filter(|(cable, _)| !on.contains(cable));
    lookup::node(records, id).is_some_and(|n| n.gives_sound)
        && elsewhere.next().is_none()
        && !flow.reaches(id, flow.end(Part::Out), None)
}

impl Outcome {
    /// The same for a change that's made already, such as an undo: from the song before it, the song after it, and its facts.
    pub fn of(before: &Records, after: &Records, facts: &[Fact]) -> Outcome {
        let touched = Touched::by(facts, after);
        let mut outcome = Outcome::after(after, facts, &touched, vec![]);
        outcome.lost(&Has::new(before, &touched), &Has::new(after, &touched));
        outcome
    }

    /// All but what was lost, which [`Outcome::lost`] adds. `records` is the song after these facts.
    pub(super) fn after(
        records: &Records,
        facts: &[Fact],
        touched: &Touched,
        boxes: Vec<(Id, Id)>,
    ) -> Outcome {
        let new = |kind| {
            let made = touched.made.iter().copied();
            made.filter(move |id| id.kind() == kind)
        };
        let mut go_nowhere = records.left_going_nowhere(facts);
        go_nowhere.retain(|id| !touched.made.contains(id));
        let (automated, unautomated) = automation(records, facts);
        Outcome {
            made: touched.made.iter().copied().collect(),
            gone: touched.gone.iter().copied().collect(),
            boxes,
            silent: new(Kind::Track)
                .filter(|id| is_silent(records, *id))
                .collect(),
            unheard: new(Kind::Node)
                .filter(|id| is_unheard(records, *id))
                .collect(),
            go_nowhere,
            automated,
            unautomated,
            ..Outcome::default()
        }
    }

    /// What's gone hasn't lost anything.
    pub(super) fn lost(&mut self, before: &Has, after: &Has) {
        let lost = |was: &Ids, is: &Ids| -> Vec<Id> {
            let lost = was.difference(is).copied();
            lost.filter(|id| !self.gone.contains(id)).collect()
        };
        let lost_trigger = lost(&before.triggered, &after.triggered);
        let move_nothing = lost(&before.moving, &after.moving);
        self.lost_trigger = lost_trigger;
        self.move_nothing = move_nothing;
    }
}

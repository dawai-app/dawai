//! Several edits on top of the song as it is now, without making them: an agent's private try. The song is put back when it's
//! done, so nothing has changed.
//!
//! They're done as **one** change, because that's how they go into the song in the end. An edit can end by tidying up, so one by
//! one they could leave another song.
use crate::{Fact, Id, Kind, Records, Refusal, Song, Step, Value, Why};
use std::collections::{BTreeMap, HashSet};

/// What says where a cable goes. Its amount isn't in it: whoever turns that isn't in the way.
const ENDS: [&str; 4] = ["from", "tap", "to", "into"];

/// The cables an edit removes or gives another end, as they were in the song when it was made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Replaced {
    cables: BTreeMap<Id, [Option<Value>; ENDS.len()]>,
    /// The nodes and tracks that go. A new cable there is in the way too.
    ends: Vec<Id>,
}

/// One edit of several.
#[derive(Clone, Copy, Debug)]
pub struct OneEdit<'a> {
    pub steps: &'a [Step],
    /// From [`Song::replaced_by`]. `None` for steps made on the song as it is now.
    pub replaced: Option<&'a Replaced>,
}

fn ends(records: &Records, cable: Id) -> Option<[Option<Value>; ENDS.len()]> {
    let cable = records.get(cable)?;
    Some(ENDS.map(|end| cable.get(end).cloned()))
}

impl Replaced {
    /// The cables that aren't as they were: gone, going elsewhere, or new.
    fn changed(&self, records: &Records) -> Vec<Id> {
        let cables = self.cables.iter();
        let other = cables.filter(|(id, was)| ends(records, **id).as_ref() != Some(*was));
        let there = { self.ends.iter() }.flat_map(|id| records.naming_of(*id, Kind::Cable));
        let new = there.filter(|id| !self.cables.contains_key(id));
        other.map(|(id, _)| *id).chain(new).collect()
    }
}

impl Fact {
    /// Whether it made or removed a cable, or gave one another end.
    pub fn rewires(&self) -> bool {
        self.id().kind() == Kind::Cable
            && match self {
                Fact::Set { field, .. } => ENDS.iter().any(|end| field.is(end)),
                Fact::Made(..) | Fact::Gone(..) => true,
            }
    }
}

/// How several edits fit the song, as one change.
#[derive(Clone, Debug)]
pub struct Fit {
    /// The steps of those that fit, for [`Song::edit`]. Taking away something that's gone already is left out: that's done.
    pub steps: Vec<Step>,
    /// Those that don't fit any more, each left out whole, in order.
    pub left_out: Vec<LeftOut>,
    /// Why those that fit one by one don't as one change. Then there's nothing to be had of them.
    pub not_together: Option<Refusal>,
    /// Whether everything is already as they'd make it.
    pub is_nothing: bool,
}

/// An edit that doesn't fit the song as it is now.
#[derive(Clone, Debug)]
pub struct LeftOut {
    /// Which one, from 0.
    pub edit: usize,
    pub why: Refusal,
    /// The first edit before it that's left out too, and that makes something this one is about.
    pub hangs_on: Option<usize>,
    /// The cables it takes the place of that aren't as they were, if that's why.
    pub rewired: Vec<Id>,
}

impl LeftOut {
    fn rewired(edit: usize, cables: &[Id]) -> LeftOut {
        let wrong = "the cables it takes the place of aren't as they were";
        let fix = "Take it back, and do it again on the song as it is";
        LeftOut {
            edit,
            why: Refusal::new(wrong, fix).why(Why::ChangedSince),
            hangs_on: None,
            rewired: cables.to_vec(),
        }
    }
}

impl OneEdit<'_> {
    /// Whether it makes a cable, or gives one another end.
    fn joins(&self) -> bool {
        self.steps.iter().any(|step| match step {
            Step::Make { id, .. } => id.kind() == Kind::Cable,
            Step::Set { id, field, .. } => id.kind() == Kind::Cable && ENDS.contains(&&**field),
            Step::Remove(_) => false,
        })
    }
}

impl<'a> From<&'a [Step]> for OneEdit<'a> {
    fn from(steps: &'a [Step]) -> OneEdit<'a> {
        OneEdit {
            steps,
            replaced: None,
        }
    }
}

impl Step {
    /// Everything it names: what it's about, and what's in its fields.
    pub fn names(&self) -> impl Iterator<Item = Id> {
        let (id, values): (Id, Vec<&Value>) = match self {
            Step::Make { id, fields } => (*id, fields.iter().map(|(_, value)| value).collect()),
            Step::Set { id, to, .. } => (*id, to.iter().collect()),
            Step::Remove(id) => (*id, vec![]),
        };
        std::iter::once(id).chain(values.into_iter().filter_map(Value::id))
    }
}

fn made_by(steps: &[Step]) -> impl Iterator<Item = Id> {
    steps.iter().filter_map(|step| match step {
        Step::Make { id, .. } => Some(*id),
        _ => None,
    })
}

/// The song with those edits in it. It's put back whatever happens, or everyone would go on with a try in their song.
struct OnTop<'a> {
    song: &'a mut Song,
    facts: Vec<Fact>,
}

impl Drop for OnTop<'_> {
    fn drop(&mut self) {
        let facts = std::mem::take(&mut self.facts);
        self.song.records_mut().put_back(facts);
    }
}

impl Song {
    /// What these steps take away in the song as it is now: the cables they remove or give another end, and those of every
    /// node and track that goes. What only a try has made isn't in it, since nobody else can touch that.
    pub fn replaced_by(&self, steps: &[Step]) -> Replaced {
        let records = self.records();
        let mut replaced = Replaced::default();
        let mut cables: HashSet<Id> = HashSet::new();
        for step in steps {
            match step {
                Step::Set { id, field, .. } => {
                    if id.kind() == Kind::Cable && ENDS.contains(&&**field) {
                        cables.insert(*id);
                    }
                }
                Step::Remove(id) => {
                    let has_cables = [Kind::Cable, Kind::Node, Kind::Track].contains(&id.kind());
                    if !has_cables || records.get(*id).is_none() {
                        continue;
                    }
                    for id in records.taken_with(*id) {
                        match id.kind() {
                            Kind::Cable => {
                                cables.insert(id);
                            }
                            Kind::Node | Kind::Track => replaced.ends.push(id),
                            _ => {}
                        }
                    }
                }
                Step::Make { .. } => {}
            }
        }
        let there = |id| Some((id, ends(records, id)?));
        replaced.cables = cables.into_iter().filter_map(there).collect();
        replaced
    }

    /// Does these edits as one change, lets `work` look at the song or draft something on it, and puts everything back. An
    /// edit that no longer fits is left out whole. `None` if there's no song to look at: see [`Fit::not_together`].
    pub fn on_top<T>(
        &mut self,
        edits: &[OneEdit],
        work: impl FnOnce(&mut Song) -> T,
    ) -> (Fit, Option<T>) {
        // Before anything else, and against the song itself.
        let outdated = self.outdated(edits);
        let made: HashSet<Id> = edits.iter().flat_map(|edit| made_by(edit.steps)).collect();
        // Gone by someone else's doing, so what the step wants is so already.
        let is_done = |step: &Step| match step {
            Step::Remove(id) => self.records().get(*id).is_none() && !made.contains(id),
            _ => false,
        };
        let edits = edits.iter().map(|edit| {
            let left = edit.steps.iter().filter(|step| !is_done(step));
            left.cloned().collect()
        });
        let edits: Vec<Vec<Step>> = edits.collect();
        let without = |left_out: &[LeftOut]| -> Vec<Step> {
            let is_out = |n: usize| left_out.iter().any(|out| out.edit == n);
            let fits = edits.iter().enumerate().filter(|(n, _)| !is_out(*n));
            fits.flat_map(|(_, steps)| steps.clone()).collect()
        };
        let mut fit = Fit {
            steps: without(&outdated),
            left_out: outdated.clone(),
            not_together: None,
            is_nothing: false,
        };
        let mut done = self.done(fit.steps.clone());
        if done.is_err() {
            let left_out = self.left_out(&edits, &outdated);
            if left_out.len() > fit.left_out.len() {
                fit.steps = without(&left_out);
                fit.left_out = left_out;
                done = self.done(fit.steps.clone());
            }
        }
        match done {
            Ok(facts) => {
                fit.is_nothing = facts.is_empty();
                let on_top = OnTop { song: self, facts };
                let worked = work(&mut *on_top.song);
                (fit, Some(worked))
            }
            Err(no) => {
                fit.not_together = Some(no);
                (fit, None)
            }
        }
    }

    /// Those made for a song that's different now, whatever their steps would still do.
    ///
    /// Beside what somebody has put there since, a cable that takes the place of another would be a second way for the same
    /// sound, and so louder. One edit can take away and another join, so it's asked of all of them together.
    fn outdated(&self, edits: &[OneEdit]) -> Vec<LeftOut> {
        if !edits.iter().any(OneEdit::joins) {
            return vec![];
        }
        let edits = edits.iter().enumerate();
        let changed =
            edits.filter_map(|(n, edit)| Some((n, edit.replaced?.changed(self.records()))));
        let changed = changed.filter(|(_, cables)| !cables.is_empty());
        changed
            .map(|(n, cables)| LeftOut::rewired(n, &cables))
            .collect()
    }

    /// Those that don't fit, when each is done after the ones before it that do.
    fn left_out(&mut self, edits: &[Vec<Step>], outdated: &[LeftOut]) -> Vec<LeftOut> {
        let mut out: Vec<LeftOut> = vec![];
        let mut on_top = OnTop {
            song: self,
            facts: vec![],
        };
        for (edit, steps) in edits.iter().enumerate() {
            if let Some(one) = outdated.iter().find(|one| one.edit == edit) {
                out.push(one.clone());
                continue;
            }
            match on_top.song.done(steps.clone()) {
                Ok(facts) => on_top.facts.extend(facts),
                Err(why) => {
                    let named: HashSet<Id> = steps.iter().flat_map(Step::names).collect();
                    let makes =
                        |one: &&LeftOut| made_by(&edits[one.edit]).any(|id| named.contains(&id));
                    let hangs_on = out.iter().find(makes).map(|one| one.edit);
                    out.push(LeftOut {
                        edit,
                        why,
                        hangs_on,
                        rewired: vec![],
                    });
                }
            }
        }
        out
    }
}

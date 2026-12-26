//! Several edits on top of the song as it is now, without making them: an agent's private try. The song is put back when it's
//! done, so nothing has changed.
//!
//! They're done as **one** change, because that's how they go into the song in the end. An edit can end by tidying up, so one by
//! one they could leave another song.
use crate::{Fact, Id, Kind, Records, Refusal, Song, Step, Value, Why};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

mod timeline;
pub use timeline::MadeFor;

/// What says where a cable goes. Its amount isn't in it: whoever turns that isn't in the way.
const ENDS: [&str; 4] = ["from", "tap", "to", "into"];
type Ends = [Option<Value>; ENDS.len()];

/// What takes cables with it when it's removed.
const HAS_CABLES: [Kind; 3] = [Kind::Cable, Kind::Node, Kind::Track];

/// The cables round what an edit does with cables, as they were in the song when it was made. Another way for the same sound
/// has to leave where a cable of the edit begins, and come in where it ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Replaced {
    cables: BTreeMap<Id, Ends>,
    /// The nodes and tracks that go. A new cable there is in the way too.
    gone: BTreeSet<Id>,
    /// Where its cables begin: what comes out there counts.
    out_of: BTreeSet<Id>,
    /// The inputs its cables go into, by node: what goes into those counts.
    into: BTreeMap<Id, Vec<Option<Value>>>,
}

/// One edit of several.
#[derive(Clone, Copy, Debug)]
pub struct OneEdit<'a> {
    pub steps: &'a [Step],
    /// From [`Song::replaced_by`]. `None` for steps made on the song as it is now.
    pub replaced: Option<&'a Replaced>,
    /// `None` for steps made on the song as it is now.
    pub made_for: Option<MadeFor<'a>>,
}

fn ends(records: &Records, cable: Id) -> Option<Ends> {
    let cable = records.get(cable)?;
    Some(ENDS.map(|end| cable.get(end).cloned()))
}

impl Replaced {
    /// Both ends of a cable of the edit. What only the try has made isn't in the song, so there's nothing round it.
    fn is_beside(&mut self, records: &Records, [from, _, to, into]: &Ends) {
        let there = |end: &Option<Value>| {
            let id = end.as_ref()?.id();
            id.filter(|id| records.get(*id).is_some())
        };
        self.out_of.extend(there(from));
        // Into a track goes whatever anybody adds, such as every new track into Master.
        if let Some(to) = there(to).filter(|to| to.kind() != Kind::Track) {
            let inputs = self.into.entry(to).or_default();
            if !inputs.contains(into) {
                inputs.push(into.clone());
            }
        }
    }

    /// The cables that are at those places now.
    fn there<'a>(&'a self, records: &'a Records) -> impl Iterator<Item = Id> + 'a {
        let cables = move |id: &Id| records.naming_of(*id, Kind::Cable);
        let is = move |cable: Id, end, id: &Id| records.value(cable, end) == Some((*id).into());
        let gone = self.gone.iter().flat_map(cables);
        let out = { self.out_of.iter() }
            .flat_map(move |id| cables(id).filter(move |cable| is(*cable, "from", id)));
        let into = self.into.iter().flat_map(move |(id, inputs)| {
            cables(id).filter(move |cable| {
                is(*cable, "to", id) && inputs.contains(&records.value(*cable, "into"))
            })
        });
        gone.chain(out).chain(into)
    }

    /// The cables that aren't as they were: gone, going elsewhere, or new.
    fn changed(&self, records: &Records) -> Vec<Id> {
        let cables = self.cables.iter();
        let other = cables.filter(|(id, was)| ends(records, **id).as_ref() != Some(*was));
        let new = { self.there(records) }.filter(|id| !self.cables.contains_key(id));
        let all: BTreeSet<Id> = other.map(|(id, _)| *id).chain(new).collect();
        all.into_iter().collect()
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
    /// The newest change to the timeline, or in a clip it cuts, if that's why.
    pub changed: Option<u64>,
}

impl LeftOut {
    fn outdated(edit: usize, wrong: &str) -> LeftOut {
        let fix = "Take it back, and do it again on the song as it is";
        LeftOut {
            edit,
            why: Refusal::new(wrong, fix).why(Why::ChangedSince),
            hangs_on: None,
            rewired: vec![],
            changed: None,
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

    /// Whether it takes something with cables away, or gives a cable another end.
    fn takes(&self) -> bool {
        self.steps.iter().any(|step| match step {
            Step::Make { .. } => false,
            Step::Set { id, field, .. } => id.kind() == Kind::Cable && ENDS.contains(&&**field),
            Step::Remove(id) => HAS_CABLES.contains(&id.kind()),
        })
    }
}

/// Follows where the cables of a try go, from step to step.
fn follow(records: &Records, tried: &mut HashMap<Id, Ends>, step: &Step) {
    match step {
        Step::Make { id, fields } if id.kind() == Kind::Cable => {
            let field = |end: &str| fields.iter().find(|(name, _)| name == end);
            tried.insert(*id, ENDS.map(|end| Some(field(end)?.1.clone())));
        }
        Step::Set { id, field, to } if id.kind() == Kind::Cable => {
            if let Some(end) = ENDS.iter().position(|end| field == end) {
                let there = || ends(records, *id).unwrap_or_default();
                tried.entry(*id).or_insert_with(there)[end] = to.clone();
            }
        }
        Step::Remove(id) => {
            tried.remove(id);
        }
        _ => {}
    }
}

impl<'a> From<&'a [Step]> for OneEdit<'a> {
    fn from(steps: &'a [Step]) -> OneEdit<'a> {
        OneEdit {
            steps,
            replaced: None,
            made_for: None,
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
    /// The cables round what these steps do with cables, in the song as it is now: those they remove or give another end, those
    /// of every node and track that goes, and what's beside each cable they remove, make or give another end. `before` are
    /// the edits of the try they go on top of. What only a try has made isn't in it, since nobody else can touch that.
    pub fn replaced_by(&self, before: &[OneEdit], steps: &[Step]) -> Replaced {
        let records = self.records();
        let mut tried = HashMap::new();
        for step in before.iter().flat_map(|edit| edit.steps) {
            follow(records, &mut tried, step);
        }
        let mut replaced = Replaced::default();
        let (mut cables, mut own) = (BTreeSet::new(), BTreeSet::new());
        for step in steps {
            follow(records, &mut tried, step);
            match step {
                Step::Make { id, .. } if id.kind() == Kind::Cable => {
                    own.insert(*id);
                }
                Step::Set { id, field, .. }
                    if id.kind() == Kind::Cable && ENDS.contains(&&**field) =>
                {
                    own.insert(*id);
                    cables.insert(*id);
                }
                Step::Remove(id)
                    if HAS_CABLES.contains(&id.kind()) && records.get(*id).is_some() =>
                {
                    if id.kind() == Kind::Cable {
                        own.insert(*id);
                    }
                    let taken = records.taken_with(*id).into_iter();
                    let taken = taken.filter(|id| HAS_CABLES.contains(&id.kind()));
                    let (lost, gone): (Vec<Id>, Vec<Id>) =
                        taken.partition(|id| id.kind() == Kind::Cable);
                    cables.extend(lost);
                    replaced.gone.extend(gone);
                }
                _ => {}
            }
        }
        for id in own {
            // Where it goes in the song, and where it goes in the try.
            for ends in [ends(records, id), tried.remove(&id)].iter().flatten() {
                replaced.is_beside(records, ends);
            }
        }
        cables.extend(replaced.there(records));
        let cables = cables.into_iter();
        let cables = cables.filter_map(|id| Some((id, ends(records, id)?)));
        replaced.cables = cables.collect();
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
    /// sound, and so louder. One edit can take away and another join, so it's asked of all of them together. What
    /// else has changed since is asked of each edit by itself.
    fn outdated(&self, edits: &[OneEdit]) -> Vec<LeftOut> {
        let rewires = edits.iter().any(OneEdit::joins) && edits.iter().any(OneEdit::takes);
        let outdated = edits.iter().enumerate().filter_map(|(n, edit)| {
            let replaced = edit.replaced.filter(|_| rewires);
            let rewired = replaced.map_or(vec![], |replaced| replaced.changed(self.records()));
            if !rewired.is_empty() {
                let wrong = "the cables it takes the place of aren't as they were";
                return Some(LeftOut {
                    rewired,
                    ..LeftOut::outdated(n, wrong)
                });
            }
            let (change, wrong) = self.changed_since_made(edit.made_for?)?;
            Some(LeftOut {
                changed: Some(change),
                ..LeftOut::outdated(n, wrong)
            })
        });
        outdated.collect()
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
                        changed: None,
                    });
                }
            }
        }
        out
    }
}

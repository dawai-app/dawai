//! Several edits on top of the song as it is now, without making them: an agent's private try. The song is put back when it's
//! done, so nothing has changed.
//!
//! They're done as **one** change, because that's how they go into the song in the end. An edit can end by tidying up, so one by
//! one they could leave another song.
use crate::{Fact, Id, Refusal, Song, Step, Value};
use std::collections::HashSet;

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
    /// Does these edits as one change, lets `work` look at the song or draft something on it, and puts everything back. An
    /// edit that no longer fits is left out whole. `None` if there's no song to look at: see [`Fit::not_together`].
    pub fn on_top<T>(
        &mut self,
        edits: &[&[Step]],
        work: impl FnOnce(&mut Song) -> T,
    ) -> (Fit, Option<T>) {
        let made: HashSet<Id> = edits.iter().flat_map(|steps| made_by(steps)).collect();
        // Gone by someone else's doing, so what the step wants is so already.
        let is_done = |step: &Step| match step {
            Step::Remove(id) => self.records().get(*id).is_none() && !made.contains(id),
            _ => false,
        };
        let edits = edits.iter().map(|steps| {
            let left = steps.iter().filter(|step| !is_done(step));
            left.cloned().collect()
        });
        let edits: Vec<Vec<Step>> = edits.collect();
        let mut fit = Fit {
            steps: edits.concat(),
            left_out: vec![],
            not_together: None,
            is_nothing: false,
        };
        let mut done = self.done(fit.steps.clone());
        if done.is_err() {
            fit.left_out = self.left_out(&edits);
            if !fit.left_out.is_empty() {
                let is_out = |n: usize| fit.left_out.iter().any(|out| out.edit == n);
                let fits = edits.iter().enumerate().filter(|(n, _)| !is_out(*n));
                fit.steps = fits.flat_map(|(_, steps)| steps.clone()).collect();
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

    /// Those that don't fit, when each is done after the ones before it that do.
    fn left_out(&mut self, edits: &[Vec<Step>]) -> Vec<LeftOut> {
        let mut out: Vec<LeftOut> = vec![];
        let mut on_top = OnTop {
            song: self,
            facts: vec![],
        };
        for (edit, steps) in edits.iter().enumerate() {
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
                    });
                }
            }
        }
        out
    }
}

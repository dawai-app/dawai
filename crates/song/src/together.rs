//! Several edits that aren't in the song, worked out on it as one change: what an agent's private try is made of.
//!
//! They were made one after another, on the song as it was then. The song has gone on since, so one can have stopped fitting.
//! That's then left out, and so is whatever needs what it makes.
use crate::records::Draft;
use crate::{Fact, Id, Records, Refusal, Song, Step, Value, rules};
use std::collections::{HashMap, HashSet};

/// What came of it.
#[derive(Clone, Debug)]
pub struct Together {
    /// Those of the edits that fit, for one [`Song::edit`].
    pub steps: Vec<Step>,
    /// The song as that would leave it. `None` if it's like that already.
    pub song: Option<Records>,
    pub left_out: Vec<LeftOut>,
}

/// An edit that doesn't fit the song any more.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftOut {
    /// Which of the edits, from 0.
    pub edit: usize,
    pub why: NoFit,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NoFit {
    Refused(Refusal),
    /// It's about something that this earlier one makes, and that one is left out.
    Needs(usize),
}

impl Song {
    /// All of these as one change on the song as it is, or as many as fit. Nothing changes. What they remove and is gone
    /// already is as they want it. Refused if those that fit one by one don't go as one change.
    pub fn together(&mut self, edits: &[&[Step]]) -> Result<Together, Refusal> {
        let edits = self.still_to_do(edits);
        let steps = edits.concat();
        if let Ok(song) = self.as_if(steps.clone()) {
            return Ok(Together {
                steps,
                song,
                left_out: vec![],
            });
        }
        // Only now one by one: as one change they can go although one of them alone wouldn't.
        let left_out = self.that_dont_fit(&edits);
        let mut steps = vec![];
        for (n, edit) in edits.into_iter().enumerate() {
            if left_out.iter().all(|left| left.edit != n) {
                steps.extend(edit);
            }
        }
        Ok(Together {
            song: self.as_if(steps.clone())?,
            steps,
            left_out,
        })
    }

    /// Without what removes something that others have removed since.
    fn still_to_do(&self, edits: &[&[Step]]) -> Vec<Vec<Step>> {
        let made: HashSet<Id> = edits.iter().copied().flatten().filter_map(made).collect();
        let is_to_do = |step: &&Step| match step {
            Step::Remove(id) => made.contains(id) || self.records().get(*id).is_some(),
            _ => true,
        };
        let edits = edits.iter();
        let edits = edits.map(|steps| steps.iter().filter(is_to_do).cloned().collect());
        edits.collect()
    }

    fn that_dont_fit(&mut self, edits: &[Vec<Step>]) -> Vec<LeftOut> {
        let mut left_out = vec![];
        // What's never made, by which edit.
        let mut lost: HashMap<Id, usize> = HashMap::new();
        let mut done: Vec<Fact> = vec![];
        for (n, steps) in edits.iter().enumerate() {
            let needs = steps
                .iter()
                .flat_map(Step::names)
                .find_map(|id| lost.get(&id));
            let why = match needs {
                Some(needs) => NoFit::Needs(*needs),
                None => match self.one_more(steps) {
                    Ok(facts) => {
                        done.extend(facts);
                        continue;
                    }
                    Err(no) => NoFit::Refused(no),
                },
            };
            lost.extend(steps.iter().filter_map(made).map(|id| (id, n)));
            left_out.push(LeftOut { edit: n, why });
        }
        self.records_mut().put_back(done);
        left_out
    }

    /// On top of those before it. What sends nowhere now stays, as the change isn't over: a later one may send it somewhere.
    fn one_more(&mut self, steps: &[Step]) -> Result<Vec<Fact>, Refusal> {
        let work = |draft: &mut Draft| steps.iter().try_for_each(|step| draft.step(step.clone()));
        let done = self.records_mut().change_if(work, rules::check);
        done.map_err(|no| self.with_who(no, &[]))
    }
}

fn made(step: &Step) -> Option<Id> {
    match step {
        Step::Make { id, .. } => Some(*id),
        Step::Set { .. } | Step::Remove(_) => None,
    }
}

impl Step {
    /// Everything it's about or names, but for what it makes.
    pub fn names(&self) -> Vec<Id> {
        match self {
            Step::Make { fields, .. } => fields.iter().filter_map(|(_, v)| v.id()).collect(),
            Step::Set { id, to, .. } => {
                let to = to.as_ref().and_then(Value::id);
                std::iter::once(*id).chain(to).collect()
            }
            Step::Remove(id) => vec![*id],
        }
    }
}

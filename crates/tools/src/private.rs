//! Private tries: edits an agent builds something with that aren't in the song. Nobody else sees or hears them, and nothing
//! outside this crate knows of them but whoever keeps them, a [`Tries`] for each agent.
//!
//! A try is a list of edits on top of the song as it is, and not a copy, so it's worked out again at every call. `edit` puts
//! edits in and applies them, in edit/in_a_try.rs.
use crate::Refusal;
use crate::about::{counted, listed};
use crate::names::Numbered;
use song::{Id, Step};
use std::collections::HashSet;

/// Everybody waits while one is worked out.
const MOST_TRIES: usize = 8;
const MOST_STEPS: usize = 5_000;
const LONGEST_NAME: usize = 40;

/// All those of one agent, in the order they were made.
#[derive(Default)]
pub struct Tries(Vec<Try>);

pub(crate) struct Try {
    pub name: String,
    pub edits: Vec<Edit>,
}

/// One that fitted when it was made.
pub(crate) struct Edit {
    /// As it was worked out then, with ids of its own.
    pub steps: Vec<Step>,
    /// What the agent called it.
    pub say: Option<String>,
    /// The slices it named by a number.
    pub numbers: Vec<Numbered>,
    /// The samples it cut.
    pub cut: HashSet<Id>,
}

impl Tries {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `Your tries: swirl (3 edits), answer (1 edit)`, or nothing.
    pub(crate) fn line(&self) -> Option<String> {
        let one = |one: &Try| format!("{} ({})", one.name, counted(one.edits.len(), "edit"));
        let all: Vec<String> = self.0.iter().map(one).collect();
        (!all.is_empty()).then(|| format!("Your tries: {}", all.join(", ")))
    }

    fn place(&self, name: &str) -> Option<usize> {
        let name = name.to_lowercase();
        self.0
            .iter()
            .position(|one| one.name.to_lowercase() == name)
    }

    pub(crate) fn get(&self, name: &str) -> Result<&Try, Refusal> {
        let n = self.place(name).ok_or_else(|| self.none(name))?;
        Ok(&self.0[n])
    }

    /// The one an edit goes into. Nothing if it isn't there yet, and there's room for it.
    pub(crate) fn to_go_on(&self, name: &str) -> Result<Option<&Try>, Refusal> {
        let there = self.place(name).map(|n| &self.0[n]);
        if there.is_none() && self.0.len() >= MOST_TRIES {
            let wrong = format!("You have {MOST_TRIES} tries, the most there can be");
            return Err(Refusal::new(wrong, "Apply or drop one"));
        }
        Ok(there)
    }

    /// Puts an edit in, into a new one if there's none with this name. How many it has now.
    pub(crate) fn add(&mut self, name: &str, edit: Edit) -> usize {
        let n = self.place(name).unwrap_or_else(|| {
            self.0.push(Try {
                name: name.into(),
                edits: vec![],
            });
            self.0.len() - 1
        });
        self.0[n].edits.push(edit);
        self.0[n].edits.len()
    }

    /// Takes back the last edit, and the try with it if that was the only one. What it's called, and how many are left.
    pub(crate) fn take_back(&mut self, name: &str) -> Result<(String, usize), Refusal> {
        let n = self.place(name).ok_or_else(|| self.none(name))?;
        let one = &mut self.0[n];
        one.edits.pop();
        let left = (one.name.clone(), one.edits.len());
        if left.1 == 0 {
            self.0.remove(n);
        }
        Ok(left)
    }

    pub(crate) fn remove(&mut self, name: &str) -> Result<Try, Refusal> {
        let n = self.place(name).ok_or_else(|| self.none(name))?;
        Ok(self.0.remove(n))
    }

    fn none(&self, name: &str) -> Refusal {
        let names: Vec<String> = self.0.iter().map(|one| one.name.clone()).collect();
        let fix = match &names[..] {
            [] => "`try` in `edit` makes one".into(),
            names => format!("You have {}", listed(names)),
        };
        Refusal::new(format!("You have no try called \"{}\"", short(name)), fix)
    }
}

impl Try {
    /// Whether this many steps more still fit in.
    pub fn has_room(&self, more: usize) -> Result<(), Refusal> {
        let steps: usize = self.edits.iter().map(|edit| edit.steps.len()).sum();
        if steps + more <= MOST_STEPS {
            return Ok(());
        }
        let wrong = format!(
            "Your try \"{}\" would get too big with this, so this isn't in it",
            self.name
        );
        Err(Refusal::new(wrong, "Apply the try, and go on in a new one"))
    }
}

/// A name for a try, as an agent wrote it.
pub(crate) fn name(written: &str) -> Result<String, Refusal> {
    let name = written.trim();
    let is_right = !name.is_empty()
        && name.chars().count() <= LONGEST_NAME
        && !name.chars().any(char::is_control);
    if is_right {
        return Ok(name.into());
    }
    let wrong = format!("A try can't be called \"{}\"", short(name));
    let fix = format!("Give it a name of a word or two, {LONGEST_NAME} characters at most");
    Err(Refusal::new(wrong, fix))
}

fn short(name: &str) -> String {
    let name = name.chars().filter(|c| !c.is_control());
    name.take(LONGEST_NAME).collect()
}

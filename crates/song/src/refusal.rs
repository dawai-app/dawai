use crate::{Id, Who};
use std::fmt;

/// Why something was refused, in words for a person or an agent and as data for drawing it: where,
/// what was wrong, and how to fix it. Nothing has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub why: Why,
    pub id: Option<Id>,
    /// The field as it was given, such as `set.cutoff`.
    pub field: Option<String>,
    pub wrong: String,
    pub fix: String,
    /// What's behind it, if it's something in the song. At most [`Refusal::MOST_CAUSES`] of them.
    pub causes: Vec<Cause>,
    /// How many there are, listed or not.
    pub causes_in_all: u32,
}

/// The kind of reason. The rules on what's valid add their own here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    /// A field or value that isn't allowed, or one that's missing.
    NotAllowed,
    /// It names something that doesn't exist.
    NotThere,
    /// Something else has the place it would take.
    InTheWay,
    /// It can't be removed while something uses it.
    InUse,
    /// Someone has changed the same thing since.
    ChangedSince,
    /// Someone has removed it since, or something it needs.
    GoneSince,
    /// Someone has put something in it, or used it, since it was made.
    AddedToSince,
    AlreadyUndone,
}

/// One thing behind a refusal.
#[derive(Clone, Debug, PartialEq)]
pub struct Cause {
    /// What it is: the thing that was changed, or that's in the way.
    pub id: Option<Id>,
    pub name: Option<String>,
    /// The change that did it, and who made that. For something that's just in the way, the change
    /// that made it. Nothing if that's from before the history.
    pub change: Option<u64>,
    pub who: Option<Who>,
}

impl Refusal {
    pub const MOST_CAUSES: usize = 10;

    pub(crate) fn new(wrong: impl Into<String>, fix: impl Into<String>) -> Refusal {
        Refusal {
            why: Why::NotAllowed,
            id: None,
            field: None,
            wrong: wrong.into(),
            fix: fix.into(),
            causes: vec![],
            causes_in_all: 0,
        }
    }

    pub(crate) fn why(self, why: Why) -> Refusal {
        Refusal { why, ..self }
    }

    pub(crate) fn caused_by(self, mut causes: Vec<Cause>) -> Refusal {
        let causes_in_all = causes.len() as u32;
        causes.truncate(Refusal::MOST_CAUSES);
        Refusal {
            causes,
            causes_in_all,
            ..self
        }
    }

    pub(crate) fn on(self, id: Id) -> Refusal {
        Refusal {
            id: Some(id),
            ..self
        }
    }

    pub(crate) fn at(self, id: Id, field: impl fmt::Display) -> Refusal {
        Refusal {
            id: Some(id),
            field: Some(field.to_string()),
            ..self
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match (&self.id, &self.field) {
            (Some(id), Some(field)) => write!(f, "{id}.{field}: ")?,
            (Some(id), None) => write!(f, "{id}: ")?,
            _ => {}
        }
        write!(f, "{}. {}.", self.wrong, self.fix)
    }
}

impl std::error::Error for Refusal {}

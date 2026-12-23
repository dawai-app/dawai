use crate::Id;
use std::fmt;

/// Why something was refused, in words for a person or an agent: where, what was wrong, and how to
/// fix it. Nothing has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub id: Option<Id>,
    /// The field as it was given, such as `set.cutoff`.
    pub field: Option<String>,
    pub wrong: String,
    pub fix: String,
    /// The change that's in the way of an undo.
    pub in_the_way: Option<u64>,
}

impl Refusal {
    pub(crate) fn new(wrong: impl Into<String>, fix: impl Into<String>) -> Refusal {
        Refusal {
            id: None,
            field: None,
            wrong: wrong.into(),
            fix: fix.into(),
            in_the_way: None,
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

    pub(crate) fn because_of(self, change: u64) -> Refusal {
        Refusal {
            in_the_way: Some(change),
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

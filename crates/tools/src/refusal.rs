use std::fmt;

/// Why something wasn't done. Every one has both parts, because an agent can only go on if it knows what to do instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// What was wrong. Neither part ends in a full stop.
    pub wrong: String,
    /// What to do instead, with the right names listed.
    pub fix: String,
}

impl Refusal {
    pub fn new(wrong: impl Into<String>, fix: impl Into<String>) -> Refusal {
        Refusal {
            wrong: wrong.into(),
            fix: fix.into(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}. {}.", self.wrong, self.fix)
    }
}

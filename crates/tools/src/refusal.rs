use std::fmt;

/// Why a tool did nothing: what was wrong, and what to do instead. Neither ends in a full stop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub wrong: String,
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

impl std::error::Error for Refusal {}

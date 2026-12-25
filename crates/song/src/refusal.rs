use crate::sentence::full_name;
use crate::value::Field;
use crate::{Id, Records, Who};
use std::fmt;

/// Why something was refused, in words for a person or an agent and as data for drawing it: where,
/// what was wrong, and how to fix it. Nothing has changed.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub why: Why,
    pub id: Option<Id>,
    /// What a person calls that, as in [`Cause::name`]. Nothing for something new that never got as far as being made.
    pub name: Option<String>,
    /// The field as it was given, such as `set.cutoff`.
    pub field: Option<String>,
    pub wrong: String,
    pub fix: String,
    /// For [`Why::Loop`]: what kind it is.
    pub round: Option<Round>,
    /// What's behind it, if it's something in the song. At most [`Refusal::MOST_CAUSES`] of them.
    pub causes: Vec<Cause>,
    /// How many there are, listed or not.
    pub causes_in_all: u32,
    /// The fields it hangs on, for the history to find who last changed them. It's empty in one that
    /// comes from a song.
    pub(crate) hangs_on: Vec<(Id, Vec<Field>)>,
}

/// What a fix ends with that an agent can do in one edit. A person does one thing at a time.
pub const IN_THE_SAME_EDIT: &str = ", in the same edit if you like";

/// The kind of reason. The rules on what's valid add their own here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Why {
    /// A field or value that isn't allowed, or one that's missing.
    NotAllowed,
    /// It names something that doesn't exist.
    NotThere,
    /// Something else has the place it would take.
    InTheWay,
    /// Sound, a trigger or a control would end up feeding itself. The causes are the other cables it
    /// goes through, in order.
    Loop,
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

/// Why something can't go round.
#[derive(Clone, Debug, PartialEq)]
pub enum Round {
    /// There's sound on the way, so a Delay there would do.
    NeedsADelay,
    /// Only controls move each other.
    Controls,
    /// It goes into a Delay, but only into one of its settings.
    OnlyMovesADelay,
    /// It went through a Delay that this takes away, and this is what to call it.
    Without(String),
    /// It goes into this Notes box and out of it.
    Across(String),
}

impl Round {
    /// `way` is `Energy > Dirt > Energy`.
    pub fn wrong(&self, way: &str) -> String {
        match self {
            Round::Without(delay) => {
                format!("without {delay}, this would feed back into itself: {way}")
            }
            Round::Across(notes) => {
                format!("this would feed back across the edge of {notes}: {way}")
            }
            _ => format!("this would feed back into itself: {way}"),
        }
    }

    /// For an agent. A person can see it, and only hears that nothing was changed.
    pub fn fix(&self) -> &'static str {
        match self {
            Round::NeedsADelay => {
                "Put a Delay on the way round, or leave out one of these connections"
            }
            Round::Controls => "Leave out one of these connections",
            Round::OnlyMovesADelay => {
                "The sound itself has to go into a Delay on the way round. Otherwise leave out one of these connections"
            }
            Round::Without(_) => "Keep it, or take away one of these connections in the same edit",
            Round::Across(_) => "Keep the whole way round inside that Notes box, or outside it",
        }
    }
}

/// One thing behind a refusal.
#[derive(Clone, Debug, PartialEq)]
pub struct Cause {
    /// What it is: the thing that was changed, or that's in the way.
    pub id: Option<Id>,
    /// What a person calls it, with where it is: `Bass Cutoff`, or `"Answer" on Bass`. Nothing for a
    /// point or a line of a list.
    pub name: Option<String>,
    /// The field it's about, such as `set.cutoff`. Nothing if it's the whole thing.
    pub field: Option<String>,
    /// The change that did it, and who made that. For something that's just in the way, the change
    /// that made it or put it there. Nothing if that's from before the history.
    pub change: Option<u64>,
    pub who: Option<Who>,
}

impl Cause {
    /// Who and when is filled in by the song, which has the history.
    pub(crate) fn new(records: &Records, id: Id) -> Cause {
        Cause {
            id: Some(id),
            name: full_name(records, &[], id, None),
            field: None,
            change: None,
            who: None,
        }
    }
}

impl Refusal {
    pub const MOST_CAUSES: usize = 10;

    pub(crate) fn new(wrong: impl Into<String>, fix: impl Into<String>) -> Refusal {
        Refusal {
            why: Why::NotAllowed,
            id: None,
            name: None,
            field: None,
            wrong: wrong.into(),
            fix: fix.into(),
            round: None,
            causes: vec![],
            causes_in_all: 0,
            hangs_on: vec![],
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

    /// These things are behind it, each because of what's in these fields.
    pub(crate) fn about(self, records: &Records, things: Vec<(Id, Vec<Field>)>) -> Refusal {
        let causes = things.iter().map(|(id, _)| Cause::new(records, *id));
        let causes = causes.collect();
        Refusal {
            hangs_on: things,
            ..self.caused_by(causes)
        }
    }

    /// For a copy that gets changes in another order: if nothing is in the way, the causes are what
    /// decides whether this is allowed. One of those may be what another change is about to change.
    pub(crate) fn or_what_decides(self, records: &Records) -> Refusal {
        if !self.causes.is_empty() {
            return self;
        }
        let decides = self.hangs_on.clone();
        self.about(records, decides)
    }

    /// If the rule didn't say what's behind it, these fields are what it hangs on.
    pub(crate) fn or_hangs_on(self, fields: impl FnOnce() -> Vec<(Id, Vec<Field>)>) -> Refusal {
        if !self.hangs_on.is_empty() {
            return self;
        }
        Refusal {
            hangs_on: fields(),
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

//! When something was asked to land, and why it can't be.
use song::{Refusal, Who};
use std::fmt;
use std::str::FromStr;

/// What a person or an agent can ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Now,
    Beat,
    Bar,
    /// The next line of every four bars.
    FourBars,
    /// The next time the longest thing that's going round comes back to its start: the bars that loop, or a launched clip. It's
    /// the same whatever is asked for. With nothing going round it's [`When::FourBars`].
    Loop,
    /// The first time the song is at or past this bar.
    AtBar(i64),
}

impl fmt::Display for When {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            When::Now => f.write_str("now"),
            When::Beat => f.write_str("beat"),
            When::Bar => f.write_str("bar"),
            When::FourBars => f.write_str("4 bars"),
            When::Loop => f.write_str("loop"),
            When::AtBar(bar) => write!(f, "bar {bar}"),
        }
    }
}

impl FromStr for When {
    type Err = Refused;

    fn from_str(text: &str) -> Result<When, Refused> {
        let bar = || text.strip_prefix("bar ")?.trim().parse().ok();
        Ok(match text.trim() {
            "now" => When::Now,
            "beat" => When::Beat,
            "bar" => When::Bar,
            "4 bars" => When::FourBars,
            "loop" => When::Loop,
            _ => When::AtBar(bar().ok_or_else(|| {
                let wrong = format!("\"{text}\" isn't a moment");
                Refused::stage(wrong, "Use now, beat, bar, 4 bars, loop or bar 33")
            })?),
        })
    }
}

/// Why something was refused, and what to do about it. Nothing has changed.
#[derive(Clone, Debug, PartialEq)]
pub enum Refused {
    /// The song wouldn't have it.
    Song(Refusal),
    /// It can't be at that moment, or it isn't waiting.
    Stage { wrong: String, fix: String },
    /// An agent's loop, for the same moment as this one that a person has asked for.
    PersonsLoop { number: u64, by: Who },
}

impl Refused {
    pub(crate) fn stage(wrong: impl Into<String>, fix: impl Into<String>) -> Refused {
        Refused::Stage {
            wrong: wrong.into(),
            fix: fix.into(),
        }
    }
}

impl From<Refusal> for Refused {
    fn from(refusal: Refusal) -> Refused {
        Refused::Song(refusal)
    }
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Refused::Song(refusal) => refusal.fmt(f),
            Refused::Stage { wrong, fix } => write!(f, "{wrong}. {fix}."),
            Refused::PersonsLoop { number, .. } => {
                write!(f, "A person's loop, #{number}, is for the same moment.")
            }
        }
    }
}

impl std::error::Error for Refused {}

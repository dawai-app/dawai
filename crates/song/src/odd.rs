//! What's allowed, but probably not what someone meant. It's reported, and never refused.
use crate::{Fact, Id, Kind, Record, Records, Value};
use std::collections::BTreeSet;
use std::fmt;

/// One odd thing about a clip, a curve or a track.
#[derive(Clone, Debug, PartialEq)]
pub struct Odd {
    pub what: What,
    pub id: Id,
    pub name: Option<String>,
    /// How many notes or points. 1 for a track.
    pub count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum What {
    /// Notes in this clip start after its loop has gone round, so they're never heard.
    NotesPastTheLoop,
    /// The same for the points of this curve, in a clip.
    PointsPastTheLoop,
    /// This track's sound reaches no other track, so it's silent.
    GoesNowhere,
}

impl fmt::Display for Odd {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let id = self.id;
        let (count, plural) = (self.count, if self.count == 1 { "" } else { "s" });
        match self.name.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => write!(f, "{} ({id}) ", Value::from(name))?,
            None => write!(f, "{id} ")?,
        }
        match self.what {
            What::NotesPastTheLoop => {
                write!(f, "has {count} note{plural} past the end of its loop")
            }
            What::PointsPastTheLoop => {
                write!(
                    f,
                    "has {count} point{plural} past the end of its clip's loop"
                )
            }
            What::GoesNowhere => write!(f, "goes nowhere, so it's silent"),
        }
    }
}

/// A way round that sound takes, which always goes through a Delay.
#[derive(Clone, Debug, PartialEq)]
pub struct FeedsBack {
    /// What's on it, from a Delay on.
    pub nodes: Vec<Id>,
    /// `Delay > Filter > Delay`.
    pub way: String,
}

impl Records {
    /// The shortest way round for sound that this cable is on, if there's one.
    pub fn feeds_back(&self, cable: Id) -> Option<FeedsBack> {
        crate::rules::feeds_back(self, cable)
    }

    /// Everything odd in the song.
    pub fn odd(&self) -> Vec<Odd> {
        let ids = [Kind::Track, Kind::Clip, Kind::Curve].into_iter();
        let ids = ids.flat_map(|kind| self.of(kind)).map(|(id, _)| id);
        ids.filter_map(|id| self.odd_about(id)).collect()
    }

    /// What's odd about what these facts touched, for telling whoever did it.
    pub fn odd_after(&self, facts: &[Fact]) -> Vec<Odd> {
        let mut ids: BTreeSet<Id> = self.left_going_nowhere(facts).into_iter().collect();
        for fact in facts {
            let id = fact.id();
            match (id.kind(), fact) {
                (_, Fact::Gone(..)) => {}
                (Kind::Track, Fact::Made(..)) | (Kind::Curve, _) => drop(ids.insert(id)),
                (Kind::Clip, _) => {
                    ids.insert(id);
                    ids.extend(self.naming_of(id, Kind::Curve));
                }
                (Kind::Note | Kind::Point, _) => {
                    ids.extend(self.get(id).and_then(Record::owner));
                }
                _ => {}
            }
        }
        let odd = ids.into_iter().filter_map(|id| self.odd_about(id));
        odd.collect()
    }

    fn odd_about(&self, id: Id) -> Option<Odd> {
        let past = |clip, under| {
            let end = self.get(clip)?.get("loop")?.time()?;
            Some(self.places.from(under, end).count())
        };
        let (what, count) = match id.kind() {
            Kind::Clip => (What::NotesPastTheLoop, past(id, id)?),
            Kind::Curve => (What::PointsPastTheLoop, past(self.get(id)?.owner()?, id)?),
            Kind::Track => (What::GoesNowhere, self.goes_nowhere(id).into()),
            _ => return None,
        };
        (count > 0).then(|| Odd {
            what,
            id,
            name: self.name(id).map(str::to_string),
            count,
        })
    }
}

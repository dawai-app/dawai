use crate::{KINDS, Kind};
use std::fmt;
use std::str::FromStr;

/// A record's permanent name: a letter for its kind and a number, such as `t3`. The song itself is
/// `song` and the final mix is `main`.
///
/// Take new ones from [`Song::new_id`](crate::Song::new_id). A number is never used twice in a song.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(u64);

/// The kind is above this many bits and the number below, so ids sort by kind, then by number.
const NUMBER_BITS: u32 = 56;

impl Id {
    pub const SONG: Id = Id::new(Kind::Song, 0);
    pub const MAIN: Id = Id::new(Kind::Track, 0);
    /// The highest number that JavaScript also reads exactly.
    pub const LAST_NUMBER: u64 = (1 << 53) - 1;

    /// Comes after every other.
    pub(crate) const LAST: Id = Id(u64::MAX);

    pub const fn new(kind: Kind, number: u64) -> Id {
        assert!(number <= Id::LAST_NUMBER);
        Id(((kind as u64) << NUMBER_BITS) | number)
    }

    pub fn kind(self) -> Kind {
        KINDS[(self.0 >> NUMBER_BITS) as usize].kind
    }

    pub fn number(self) -> u64 {
        self.0 & ((1 << NUMBER_BITS) - 1)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Id::SONG => f.write_str("song"),
            Id::MAIN => f.write_str("main"),
            id => write!(f, "{}{}", id.kind().info().letter, id.number()),
        }
    }
}

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl FromStr for Id {
    type Err = String;

    fn from_str(text: &str) -> Result<Id, String> {
        let read = || {
            let mut kinds = KINDS.iter().filter(|k| k.kind != Kind::Song);
            let kind = kinds.find(|k| text.starts_with(k.letter))?.kind;
            let number: u64 = text[1..].parse().ok()?;
            if !(1..=Id::LAST_NUMBER).contains(&number) {
                return None;
            }
            let id = Id::new(kind, number);
            // There's one way to write each: not `t03` or `t+3`.
            (id.to_string() == text).then_some(id)
        };
        match text {
            "song" => Ok(Id::SONG),
            "main" => Ok(Id::MAIN),
            _ => read().ok_or_else(|| {
                format!("'{text}' isn't an id. An id is a letter and a number, such as t3")
            }),
        }
    }
}

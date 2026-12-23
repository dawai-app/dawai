//! The places in a song that only one thing can have, such as one pitch at one time in a clip, kept in
//! order so that a rule can look at one of them, and at its neighbours, without looking at the rest.
use crate::value::Field;
use crate::{Id, Kind, Nodes, Part, Record, Value};
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use time::Ticks;

/// Where a cable can leave a track. The table of kinds says the same.
const TAPS: [&str; 3] = ["raw", "before", "after"];

/// Where something is, in the record it's kept under: a clip's notes under the clip, the clips on a
/// timeline under their track.
pub(crate) type Key = (i64, i64, Option<Arc<str>>);

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Places(HashMap<Id, BTreeSet<(Key, Id)>>);

/// The fields that say which place something has. An entry only has one if it's a slice.
pub(crate) fn placed_by(kind: Kind) -> &'static [Field] {
    const AT: Field = Field::setting("at");
    match kind {
        Kind::Tempo | Kind::Signature => const { &[Field::own("at")] },
        Kind::Note => const { &[Field::own("in"), Field::own("at"), Field::own("pitch")] },
        Kind::Point => const { &[Field::own("in"), Field::own("at")] },
        Kind::Clip => {
            const {
                &[
                    Field::own("in"),
                    Field::own("row"),
                    Field::own("at"),
                    Field::own("for"),
                ]
            }
        }
        Kind::Curve => const { &[Field::own("in"), Field::own("node"), Field::own("setting")] },
        Kind::Entry => const { &[Field::own("in"), AT] },
        Kind::Cable => {
            const {
                &[
                    Field::own("from"),
                    Field::own("tap"),
                    Field::own("to"),
                    Field::own("into"),
                ]
            }
        }
        Kind::Node => const { &[Field::own("in"), Field::own("is"), Field::own("own")] },
        _ => &[],
    }
}

/// The place something has, and the record that's kept under. Nothing if it has none, or if it isn't
/// a valid record: another rule says what's wrong with it then.
pub(crate) fn place(nodes: &Nodes, id: Id, record: &Record) -> Option<(Id, Key)> {
    let named = |field| record.get(field).and_then(Value::id);
    let time = |field| record.get(field)?.time().map(|t| t.0);
    let plain = |a, b| (a, b, None);
    Some(match id.kind() {
        // No record has the number 0 but the song and the final mix.
        kind @ (Kind::Tempo | Kind::Signature) => (Id::new(kind, 0), plain(time("at")?, 0)),
        Kind::Note => {
            let pitch = record.get("pitch")?.whole()?;
            (named("in")?, plain(time("at")?, pitch))
        }
        Kind::Point => (named("in")?, plain(time("at")?, 0)),
        // A row has one clip for each track. On the timeline the rule is about more than the start.
        Kind::Clip => match named("row") {
            Some(row) => (row, plain(named("in")?.number() as i64, 0)),
            None => (named("in")?, plain(time("at")?, 0)),
        },
        Kind::Curve => {
            let clip = named("in").map_or(0, |clip| clip.number() as i64);
            let Value::Text(setting) = record.get("setting")? else {
                return None;
            };
            (named("node")?, (clip, 0, Some(setting.clone())))
        }
        Kind::Entry => {
            let sample = named("in").filter(|of| of.kind() == Kind::Sample)?;
            // Until it's set, it's where a setting starts.
            let at = record.get("set.at").map_or(Some(0), Value::whole)?;
            (sample, plain(at, 0))
        }
        // Before everything else that's kept under a node or a track.
        Kind::Cable => {
            let text = |field| match record.get(field) {
                Some(Value::Text(text)) => Some(text.clone()),
                _ => None,
            };
            let tap = TAPS
                .iter()
                .position(|tap| text("tap").as_deref() == Some(*tap));
            let tap = tap.map_or(0, |tap| tap as i64 + 1);
            let from = i64::MIN + named("from")?.number() as i64;
            (named("to")?, (from, tap, text("into")))
        }
        Kind::Node => {
            record.get("own")?;
            let track = named("in").filter(|of| of.kind() == Kind::Track)?;
            let part = nodes.part(record.get("is")?.text()?)?;
            (track, own_part(part))
        }
        _ => return None,
    })
}

/// Before every clip on the track's timeline.
fn own_part(part: Part) -> Key {
    (-1 - part as i64, 0, None)
}

impl Places {
    pub fn add(&mut self, id: Id, (under, key): (Id, Key)) {
        self.0.entry(under).or_default().insert((key, id));
    }

    pub fn remove(&mut self, id: Id, (under, key): (Id, Key)) {
        if let Some(all) = self.0.get_mut(&under) {
            all.remove(&(key, id));
            if all.is_empty() {
                self.0.remove(&under);
            }
        }
    }

    /// Everything with this place. When all is well, that's at most one.
    pub fn at(&self, under: Id, key: Key) -> impl Iterator<Item = Id> {
        let range = (key.clone(), Id::SONG)..=(key, Id::LAST);
        let all = self.0.get(&under).into_iter();
        all.flat_map(move |all| all.range(range.clone()))
            .map(|(_, id)| *id)
    }

    /// The first tempo or signature, or nothing if there's none at the start.
    pub fn at_the_start(&self, kind: Kind) -> Option<Id> {
        self.at(Id::new(kind, 0), (0, 0, None)).next()
    }

    pub fn own(&self, track: Id, part: Part) -> impl Iterator<Item = Id> {
        self.at(track, own_part(part))
    }

    /// Everything from here on.
    pub fn from(&self, under: Id, from: Ticks) -> impl Iterator<Item = Id> {
        let all = self.0.get(&under).into_iter();
        all.flat_map(move |all| all.range(((from.0, i64::MIN, None), Id::SONG)..))
            .map(|(_, id)| *id)
    }

    /// The clips on a track's timeline that start from here up to, not including, there. And before
    /// them the last one that starts sooner, because it may go on until here.
    pub fn clips_around(&self, track: Id, from: Ticks, to: Ticks) -> impl Iterator<Item = Id> {
        let key = |at| ((at, 0, None), Id::SONG);
        let all = self.0.get(&track).into_iter();
        all.flat_map(move |all| {
            let sooner = all.range(key(0)..key(from.0)).next_back();
            sooner.into_iter().chain(all.range(key(from.0)..key(to.0)))
        })
        .map(|(_, id)| *id)
    }
}

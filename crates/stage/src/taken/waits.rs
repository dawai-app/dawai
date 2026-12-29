//! What's heard of a switch, a choice, a box that's on or off, where a send is taken, a tempo, how far a macro moves the tempo, or
//! where the song ends, while an edit waits to set it. A setting that's a number, and a cable's amount, have [`Stage::moving`].
use super::{has_curve, setting};
use crate::Stage;
use song::{Fact, Hold, Id, Kind, Records, Value};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use time::Ticks;

/// One field that an edit still waits to set to something else than what's heard.
#[derive(Clone, Debug, PartialEq)]
pub struct Waits {
    /// A node, a cable, a tempo or the song.
    pub id: Id,
    /// As the song calls it: `set.mute`, `on`, `tempo`, `tap`, `bpm` or `end`.
    pub field: String,
    /// What's heard. It's the starting value if nobody has set it. Nothing for a song without an end that's set, and only there.
    pub is: Option<Value>,
    /// The edit that sets it to something else first.
    pub edit: u64,
    /// Nothing if it takes the song's end away.
    pub to: Option<Value>,
}

/// What this holds, which only for the song's end can be nothing. `None` if it's no such field.
fn holds(records: &Records, id: Id, field: &str) -> Option<Option<Value>> {
    let is_one = match (id.kind(), field.strip_prefix("set.")) {
        (Kind::Node, Some(name)) => {
            let setting = setting(records, id, name)?;
            matches!(setting.holds, Hold::Switch | Hold::Choice(_))
        }
        (Kind::Node, None) => ["on", "tempo"].contains(&field),
        (Kind::Tempo, None) => field == "bpm",
        (Kind::Cable, None) => field == "tap",
        (Kind::Song, None) => field == "end",
        _ => false,
    };
    let value = is_one.then(|| records.value(id, field))?;
    (value.is_some() || id == Id::SONG).then_some(value)
}

impl Stage {
    /// All of those. A setting that a hand, a curve, a ramp or a player can have isn't here: what the song has isn't what's heard then.
    /// Neither is one of a node that a swap makes another type.
    pub fn waits(&self) -> Vec<Waits> {
        let edits = self.queue.iter().filter(|(_, item)| item.cue.is_none());
        // Of those that land at one moment the newest is heard.
        let mut edits: Vec<(bool, Option<Ticks>, Reverse<u64>)> = edits
            .map(|(number, item)| (item.moment.is_none(), item.moment, Reverse(*number)))
            .collect();
        edits.sort_unstable();
        let (sound, song) = (self.sound(), self.song.records());
        // With the moment of the last one that sets it, until one is found.
        let mut all = BTreeMap::<(Id, String), (Option<Ticks>, Option<Waits>)>::new();
        for (_, moment, Reverse(edit)) in edits {
            // An edit can set the same twice, and the last counts.
            let mut own = BTreeMap::new();
            for fact in self
                .landing
                .still_to_do_to(&[Kind::Node, Kind::Cable, Kind::Tempo, Kind::Song], edit)
            {
                if let Fact::Set { id, field, now, .. } = fact {
                    own.insert((*id, field.to_string()), now);
                }
            }
            for ((id, field), now) in own {
                let Some(is) = holds(sound, id, &field) else {
                    continue;
                };
                let name = field.strip_prefix("set.");
                if let Some(name) = name {
                    let type_in = |records: &Records| records.get(id)?.get("is").cloned();
                    let line = self.taken.0.get(&(id, name.to_string()));
                    let line = line.map(|line| self.in_force(line));
                    let is_taken = line.is_some_and(|line| self.is_set((id, name), line).is_some());
                    if is_taken || type_in(sound) != type_in(song) || has_curve(sound, id, name) {
                        continue;
                    }
                }
                let start = || setting(sound, id, name?)?.start.clone();
                let to = now.clone().or_else(start);
                if to.is_none() && id != Id::SONG {
                    continue; // a send that will come from a node, which has no such places, or a macro that won't move the tempo any more
                };
                let (last, found) = all.entry((id, field.clone())).or_insert((None, None));
                if found.is_some() || (last.is_some() && *last == moment) {
                    continue;
                }
                *last = moment;
                *found = (is != to).then_some(Waits {
                    id,
                    field,
                    is,
                    edit,
                    to,
                });
            }
        }
        all.into_values().filter_map(|(_, found)| found).collect()
    }
}

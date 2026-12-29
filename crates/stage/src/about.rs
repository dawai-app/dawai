//! What an edit is about: which tracks and clips, and whether any of it can be heard before a moment.
use song::{Fact, Id, Kind, Record, Records, Value};
use std::collections::{BTreeSet, HashMap};
use time::Ticks;

#[cfg(test)]
mod tests;

/// Everything known about what an edit touches: as it is in the song, as it sounds, and as the edit had it.
pub(crate) struct About<'a> {
    song: &'a Records,
    sound: &'a Records,
    facts: &'a [Fact],
    /// Each thing as the edit had it, sorted by id. An edit can have thousands, and each is asked for more than once.
    had: Vec<(Id, &'a Record)>,
}

/// What could be heard before an edit's moment.
pub(crate) struct Heard<'a> {
    /// The stretches of the song that play before then. `None` if nobody can say.
    pub stretches: Option<Vec<(Ticks, Ticks)>>,
    /// Whether this clip of the grid is playing, or about to be launched.
    pub launched: &'a dyn Fn(Id) -> bool,
    /// Whether this player is running, or about to start.
    pub runs: &'a dyn Fn(Id) -> bool,
}

fn names(record: &Record, field: &str) -> Option<Id> {
    record.get(field).and_then(Value::id)
}

impl<'a> About<'a> {
    pub fn new(song: &'a Records, sound: &'a Records, facts: &'a [Fact]) -> About<'a> {
        let had = facts.iter().filter_map(|fact| match fact {
            Fact::Made(id, record) | Fact::Gone(id, record) => Some((*id, record)),
            Fact::Set { .. } => None,
        });
        let mut had: Vec<_> = had.collect();
        had.sort_by_key(|(id, _)| *id);
        About {
            song,
            sound,
            facts,
            had,
        }
    }

    fn versions(&self, id: Id) -> impl Iterator<Item = &'a Record> {
        let from = self.had.partition_point(|(of, _)| *of < id);
        let to = self.had.partition_point(|(of, _)| *of <= id);
        let had = self.had[from..to].iter().map(|(_, record)| *record);
        let now = [self.song.get(id), self.sound.get(id)];
        now.into_iter().flatten().chain(had)
    }

    fn is_a_rack_off(&self, rack: Id) -> bool {
        self.versions(rack).any(|rack| rack.get("on").is_some())
    }

    /// Whether the edit itself made or removed it.
    fn made_or_gone(&self, id: Id) -> bool {
        self.had.binary_search_by_key(&id, |(of, _)| *of).is_ok()
    }

    /// The tracks it's about. A track that comes or goes takes its cable into Master with it, which alone doesn't make the
    /// edit about Master.
    pub fn tracks(&self) -> Vec<Id> {
        let (mut tracks, mut seen) = (BTreeSet::new(), BTreeSet::new());
        let mut next: Vec<Id> = self.facts.iter().map(Fact::id).collect();
        while let Some(id) = next.pop() {
            if !seen.insert(id) {
                continue;
            }
            if id.kind() == Kind::Track {
                tracks.insert(id);
                continue;
            }
            for record in self.versions(id) {
                next.extend(
                    match id.kind() {
                        Kind::Cable => {
                            let (from, to) = (names(record, "from"), names(record, "to"));
                            let with_its_track = self.made_or_gone(id)
                                && from.is_some_and(|from| {
                                    from.kind() == Kind::Track && self.made_or_gone(from)
                                });
                            [from, to.filter(|to| *to != Id::MAIN || !with_its_track)]
                        }
                        Kind::Curve => [record.owner().or(names(record, "node")), None],
                        _ => [record.owner(), None],
                    }
                    .into_iter()
                    .flatten(),
                );
            }
        }
        tracks.into_iter().collect()
    }

    /// Whether any of it could be heard before its moment. What isn't certain counts as heard.
    pub fn heard(&self, before: &Heard) -> bool {
        let mut known = HashMap::new();
        let mut facts = self.facts.iter();
        facts.any(|fact| self.fact_heard(fact, before, &mut known))
    }

    /// `known` has the answer for each clip and curve that was asked about. Thousands of notes can be in the same one.
    fn fact_heard(&self, fact: &Fact, before: &Heard, known: &mut HashMap<Id, bool>) -> bool {
        let id = fact.id();
        let sets = |names: &[&str]| match fact {
            Fact::Set { field, .. } => names.contains(&field.to_string().as_str()),
            _ => false,
        };
        match id.kind() {
            Kind::Song => self.end_heard(fact, before),
            Kind::Row | Kind::Section => false,
            // Only one that's off makes a difference.
            Kind::Rack => sets(&["on"]) || self.made_or_gone(id) && self.is_a_rack_off(id),
            Kind::Node if sets(&["rack"]) => {
                let Fact::Set { was, now, .. } = fact else {
                    return true;
                };
                let mut racks = [was, now].into_iter().flatten().filter_map(Value::id);
                racks.any(|rack| self.is_a_rack_off(rack))
            }
            Kind::Track => !sets(&["name", "colour", "order"]),
            Kind::Node => !sets(&["name", "x", "y", "pinned"]),
            // By itself, one that has just come is only there to be used.
            Kind::Sample => !sets(&["name"]) && !matches!(fact, Fact::Made(..)),
            Kind::Clip if sets(&["name"]) => false,
            Kind::Clip | Kind::Note | Kind::Curve | Kind::Point => {
                self.part_heard(id, before, known)
            }
            Kind::Player => !sets(&["name"]) && (before.runs)(id),
            Kind::Tempo | Kind::Signature | Kind::Entry | Kind::Cable => true,
        }
    }

    /// Another end of the song is heard from the earlier of the two on. Nothing else of the song itself is ever heard.
    fn end_heard(&self, fact: &Fact, before: &Heard) -> bool {
        let Fact::Set {
            field, was, now, ..
        } = fact
        else {
            return false;
        };
        if field.to_string() != "end" {
            return false;
        }
        let ends = [was, now].into_iter().flatten().filter_map(Value::time);
        // What sounds can have another one than this change found: an earlier change can still wait.
        let first = ends.chain(self.sound.set_end()).min();
        match (first, &before.stretches) {
            (Some(first), Some(stretches)) => stretches.iter().any(|(_, to)| first < *to),
            _ => true,
        }
    }

    /// A clip, or something that may be in one.
    fn part_heard(&self, id: Id, before: &Heard, known: &mut HashMap<Id, bool>) -> bool {
        if let Some(heard) = known.get(&id) {
            return *heard;
        }
        let heard = match id.kind() {
            Kind::Clip => self.clip_heard(id, before),
            // A curve that isn't in a clip is the arrangement's.
            _ => self.versions(id).any(|record| {
                let of = record.owner();
                of.is_none_or(|of| self.part_heard(of, before, known))
            }),
        };
        if [Kind::Clip, Kind::Curve].contains(&id.kind()) {
            known.insert(id, heard);
        }
        heard
    }

    fn clip_heard(&self, id: Id, before: &Heard) -> bool {
        let Some(stretches) = &before.stretches else {
            return true;
        };
        let time = |record: &Record, field| record.get(field).and_then(Value::time);
        (before.launched)(id)
            || self.versions(id).any(|record| {
                let Some((at, long)) = time(record, "at").zip(time(record, "for")) else {
                    return false; // it's in the grid
                };
                let end = at.0.saturating_add(long.0);
                stretches.iter().any(|(from, to)| at < *to && end > from.0)
            })
    }
}

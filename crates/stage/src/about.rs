//! What an edit is about: which tracks and clips, and whether any of it can be heard before a moment.
use song::{Fact, Id, Kind, Record, Records, Step, Value};
use std::collections::BTreeSet;
use time::Ticks;

/// Everything known about what an edit touches: as it is in the song, as it sounds, and as the edit had it.
pub(crate) struct About<'a> {
    pub song: &'a Records,
    pub sound: &'a Records,
    pub facts: &'a [Fact],
}

/// What could be heard before an edit's moment.
pub(crate) struct Heard<'a> {
    /// The stretches of the song that play before then. `None` if nobody can say.
    pub stretches: Option<Vec<(Ticks, Ticks)>>,
    /// Whether this clip of the grid is playing, or about to be launched.
    pub launched: &'a dyn Fn(Id) -> bool,
}

fn names(record: &Record, field: &str) -> Option<Id> {
    record.get(field).and_then(Value::id)
}

/// The clip something is in, or is.
pub(crate) fn clip_of(records: &Records, id: Id) -> Option<Id> {
    match id.kind() {
        Kind::Clip => Some(id),
        Kind::Note | Kind::Point | Kind::Curve => clip_of(records, records.get(id)?.owner()?),
        _ => None,
    }
}

/// The clips these steps touch that are there already. Removing something touches everything that goes with it.
pub(crate) fn clips_in(records: &Records, steps: &[Step]) -> Vec<Id> {
    let mut ids = vec![];
    for step in steps {
        match step {
            Step::Make { fields, .. } => {
                let holder = fields.iter().find(|(name, _)| name == "in");
                ids.extend(holder.and_then(|(_, value)| value.id()));
            }
            Step::Set { id, field, to } => {
                ids.push(*id);
                ids.extend(to.as_ref().filter(|_| field == "in").and_then(Value::id));
            }
            Step::Remove(id) => ids.extend(records.taken_with(*id)),
        }
    }
    let clips = ids.into_iter().filter_map(|id| clip_of(records, id));
    let there = clips.filter(|clip| records.get(*clip).is_some());
    there.collect::<BTreeSet<_>>().into_iter().collect()
}

impl<'a> About<'a> {
    fn versions(&self, id: Id) -> impl Iterator<Item = &'a Record> {
        let facts = self.facts.iter().filter_map(move |fact| match fact {
            Fact::Made(of, record) | Fact::Gone(of, record) if *of == id => Some(record),
            _ => None,
        });
        let now = [self.song.get(id), self.sound.get(id)];
        now.into_iter().flatten().chain(facts)
    }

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
                        Kind::Cable => [names(record, "from"), names(record, "to")],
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
        self.facts.iter().any(|fact| self.fact_heard(fact, before))
    }

    fn fact_heard(&self, fact: &Fact, before: &Heard) -> bool {
        let id = fact.id();
        let sets = |names: &[&str]| match fact {
            Fact::Set { field, .. } => names.contains(&field.to_string().as_str()),
            _ => false,
        };
        match id.kind() {
            Kind::Song | Kind::Row | Kind::Section => false,
            Kind::Track => !sets(&["name", "colour", "order"]),
            Kind::Node => !sets(&["name", "x", "y"]),
            // By itself, one that has just come is only there to be used.
            Kind::Sample => !sets(&["name"]) && !matches!(fact, Fact::Made(..)),
            Kind::Clip if sets(&["name"]) => false,
            Kind::Clip | Kind::Note | Kind::Curve | Kind::Point => self.part_heard(id, before),
            Kind::Tempo | Kind::Signature | Kind::Entry | Kind::Cable | Kind::Player => true,
        }
    }

    /// A clip, or something that may be in one.
    fn part_heard(&self, id: Id, before: &Heard) -> bool {
        let mut versions = self.versions(id);
        if id.kind() != Kind::Clip {
            // A curve that isn't in a clip is the arrangement's.
            return versions.any(|r| r.owner().is_none_or(|of| self.part_heard(of, before)));
        }
        let Some(stretches) = &before.stretches else {
            return true;
        };
        let time = |record: &Record, field| record.get(field).and_then(Value::time);
        (before.launched)(id)
            || versions.any(|record| {
                let Some((at, long)) = time(record, "at").zip(time(record, "for")) else {
                    return false; // it's in the grid
                };
                let end = at.0.saturating_add(long.0);
                stretches.iter().any(|(from, to)| at < *to && end > from.0)
            })
    }
}

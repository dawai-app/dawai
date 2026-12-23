//! What an agent has seen of what others did, so that it's told of everything once, and never changes something without
//! knowing that someone else has.
use song::{Change, Id, Song, Who};
use std::collections::HashMap;

/// What one agent has seen of one song.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Every change by others up to this number was listed in a reply.
    listed: u64,
    /// For each record a reply showed in full, the number of the newest change at that moment.
    shown: HashMap<Id, u64>,
}

impl Seen {
    /// For an agent that's new here: everything so far counts as seen.
    pub fn from_now(song: &Song) -> Seen {
        Seen::up_to(newest(song))
    }

    /// For one that comes back, with the number that was kept. Every change after it counts as not seen.
    pub fn up_to(listed: u64) -> Seen {
        Seen {
            listed,
            shown: HashMap::new(),
        }
    }

    /// The number to keep.
    pub fn listed(&self) -> u64 {
        self.listed
    }

    /// What there is to tell this agent, oldest first.
    pub fn news<'a>(&self, song: &'a Song, me: &Who) -> Vec<&'a Change> {
        song.others_since(me, self.listed).collect()
    }

    /// A reply listed what others did, all of it up to this change.
    pub fn has_listed(&mut self, number: u64) {
        self.listed = self.listed.max(number);
        let listed = self.listed;
        self.shown.retain(|_, shown| *shown > listed);
    }

    /// A reply listed everything others did.
    pub fn has_listed_all(&mut self, song: &Song) {
        self.has_listed(newest(song));
    }

    /// A reply showed these records in full, as they are in the song now.
    pub fn has_shown(&mut self, song: &Song, records: impl IntoIterator<Item = Id>) {
        let now = newest(song);
        if now > self.listed {
            let shown = records.into_iter().map(|id| (id, now));
            self.shown.extend(shown);
        }
    }

    /// The newest change to this field, if it's someone else's and this agent hasn't seen it. A field is called as in
    /// [`song::Record`], such as `set.cutoff`.
    pub fn unseen<'a>(&self, song: &'a Song, me: &Who, id: Id, field: &str) -> Option<&'a Change> {
        let change = song.last_changed(id, field);
        change.filter(|change| self.is_unseen(me, id, change))
    }

    /// The newest change by someone else to something, or to anything that would go with it, that this agent hasn't seen.
    /// What others added counts. For taking something away.
    pub fn unseen_in<'a>(&self, song: &'a Song, me: &Who, id: Id) -> Option<&'a Change> {
        let mut newest: Option<&Change> = None;
        for id in song.records().taken_with(id) {
            let record = song.records().get(id).into_iter();
            let fields = record.flat_map(|record| record.fields());
            let changes = fields.filter_map(|(field, _)| song.last_changed(id, &field.to_string()));
            let changes = changes.chain(song.made_by(id));
            let unseen = changes.filter(|change| self.is_unseen(me, id, change));
            newest = newest.into_iter().chain(unseen).max_by_key(|c| c.number);
        }
        newest
    }

    fn is_unseen(&self, me: &Who, id: Id, change: &Change) -> bool {
        let shown = self.shown.get(&id).copied().unwrap_or(0);
        change.by.who != *me && change.number > self.listed.max(shown)
    }
}

fn newest(song: &Song) -> u64 {
    let newest = song.since(0).next_back();
    newest.map_or(0, |change| change.number)
}

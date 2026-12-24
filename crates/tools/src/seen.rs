//! What an agent has seen of what others did, so that it's told of everything once, and never changes something without
//! knowing that someone else has.
use song::{Change, Id, Kind, Song, Value, Who};
use std::collections::HashMap;

#[cfg(test)]
mod tests;

/// What one agent has seen of one song.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    /// Every change by others up to this number was listed in a reply.
    listed: u64,
    /// For each record a reply showed in full, the number of the newest change at that moment.
    shown: HashMap<Id, u64>,
    /// The same for a single field of one.
    fields: HashMap<(Id, String), u64>,
    /// Up to this change it isn't known what the agent has been told, so there only what a reply shows counts as seen.
    forgotten: u64,
    /// Whether the agent still has to be told so.
    say_forgotten: bool,
}

/// What a reply showed, as it is in the song.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub records: Vec<Id>,
    /// Called as in [`song::Record`], such as `set.cutoff`.
    pub fields: Vec<(Id, String)>,
}

impl Seen {
    /// For an agent that's new here: everything so far counts as seen.
    pub fn from_now(song: &Song) -> Seen {
        Seen::up_to(newest(song))
    }

    /// For one that was here before dawai was started again, when nothing of what it had seen was kept. None of what's there
    /// is news, because nobody knows which of it would be. But what others changed counts as not seen.
    pub fn forgotten(song: &Song) -> Seen {
        Seen {
            forgotten: newest(song),
            say_forgotten: true,
            ..Seen::from_now(song)
        }
    }

    fn up_to(listed: u64) -> Seen {
        Seen::kept(listed, 0)
    }

    /// For one that comes back, with the numbers that were kept. Every change after the first counts as not seen. Of those up to
    /// the second it still isn't known, and the agent has been told that.
    pub fn kept(listed: u64, forgotten: u64) -> Seen {
        Seen {
            listed,
            forgotten,
            ..Seen::default()
        }
    }

    /// Whether an outline still has to say that nobody knows what others changed before dawai was started again.
    pub fn has_to_say_forgotten(&self) -> bool {
        self.say_forgotten
    }

    pub fn has_said_forgotten(&mut self) {
        self.say_forgotten = false;
    }

    /// The numbers to keep, for [`Seen::kept`]. Nothing while the agent hasn't been told that something was forgotten: it's told
    /// after the next restart then.
    pub fn to_keep(&self) -> Option<(u64, u64)> {
        (!self.say_forgotten).then_some((self.listed, self.forgotten))
    }

    /// What there is to tell this agent, oldest first.
    pub fn news<'a>(&self, song: &'a Song, me: &Who) -> Vec<&'a Change> {
        song.others_since(me, self.listed).collect()
    }

    /// A reply listed what others did, all of it up to this change.
    pub fn has_listed(&mut self, number: u64) {
        self.listed = self.listed.max(number);
        // Being listed later says nothing about what was forgotten, so there it still counts that something was shown.
        if self.forgotten == 0 {
            let listed = self.listed;
            self.shown.retain(|_, shown| *shown > listed);
            self.fields.retain(|_, shown| *shown > listed);
        }
    }

    /// A reply listed everything others did.
    pub fn has_listed_all(&mut self, song: &Song) {
        self.has_listed(newest(song));
    }

    /// A reply showed these, as they are in the song now.
    pub fn has_shown(&mut self, song: &Song, shown: Shown) {
        let now = newest(song);
        if now > self.listed || self.forgotten > 0 {
            let records = shown.records.into_iter().map(|id| (id, now));
            self.shown.extend(records);
            let fields = shown.fields.into_iter().map(|field| (field, now));
            self.fields.extend(fields);
        }
    }

    /// A reply named this change to a field, or the one that made the thing if there's no field. What came after it, or was
    /// changed beside it, wasn't told.
    pub fn has_named(&mut self, song: &Song, id: Id, field: Option<&str>, number: u64) {
        if number <= self.listed && number > self.forgotten {
            return;
        }
        let shown = match field {
            Some(field) => self.fields.entry((id, field.into())).or_default(),
            None if song.made_by(id).is_some_and(|made| made.number == number) => {
                self.shown.entry(id).or_default()
            }
            None => return,
        };
        *shown = number.max(*shown);
    }

    /// The newest change to this field, if it's someone else's and this agent hasn't seen it. A field is called as in
    /// [`song::Record`], such as `set.cutoff`.
    pub fn unseen<'a>(&self, song: &'a Song, me: &Who, id: Id, field: &str) -> Option<&'a Change> {
        let change = song.last_changed(id, field);
        change.filter(|change| self.is_unseen(me, id, field, change))
    }

    /// The newest change by someone else to something, or to anything that would go with it, that this agent hasn't seen.
    /// What others added counts. For taking something away.
    pub fn unseen_in<'a>(&self, song: &'a Song, me: &Who, id: Id) -> Option<&'a Change> {
        let all = self.all_unseen_in(song, me, id).into_iter();
        let changes = all.map(|(_, change)| change);
        changes.max_by_key(|change| change.number)
    }

    /// Each of them, with the field it's about. That's an empty one for having made the record. A setting that plays a slice
    /// counts too: it would be emptied.
    pub fn all_unseen_in<'a>(
        &self,
        song: &'a Song,
        me: &Who,
        id: Id,
    ) -> Vec<((Id, String), &'a Change)> {
        let mut unseen = vec![];
        if song.records().is_slice(id) {
            for node in song.records().naming_of(id, Kind::Node) {
                let fields = song.records().get(node).into_iter();
                let fields = fields.flat_map(|node| node.fields());
                let plays = fields.filter(|(_, value)| **value == Value::Id(id));
                for field in plays.map(|(field, _)| field.to_string()) {
                    if let Some(change) = self.unseen(song, me, node, &field) {
                        unseen.push(((node, field), change));
                    }
                }
            }
        }
        for id in song.records().taken_with(id) {
            let record = song.records().get(id).into_iter();
            let fields = record.flat_map(|record| record.fields());
            for field in fields.map(|(field, _)| field.to_string()) {
                if let Some(change) = self.unseen(song, me, id, &field) {
                    unseen.push(((id, field), change));
                }
            }
            let made = song.made_by(id);
            if let Some(change) = made.filter(|change| self.is_unseen(me, id, "", change)) {
                unseen.push(((id, String::new()), change));
            }
        }
        unseen
    }

    fn is_unseen(&self, me: &Who, id: Id, field: &str, change: &Change) -> bool {
        let whole = self.shown.get(&id).copied().unwrap_or(0);
        let one = self.fields.get(&(id, field.to_string()));
        let listed = match change.number <= self.forgotten {
            true => 0,
            false => self.listed,
        };
        let seen = listed.max(whole).max(one.copied().unwrap_or(0));
        change.by.who != *me && change.number > seen
    }
}

fn newest(song: &Song) -> u64 {
    let newest = song.since(0).next_back();
    newest.map_or(0, |change| change.number)
}

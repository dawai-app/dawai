//! What an agent has seen of what others did, so that it's told of everything once, and never changes something without
//! knowing that someone else has.
use crate::look::written::ABOUT;
use crate::names::Numbered;
use song::{Change, Fact, Id, Kind, Record, Song, Value, Who};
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
    /// Every change by others up to this number that put bars in or took them out was told. See `moved`.
    moved_told: u64,
    /// The change that left the text about the song as this agent last read it, or 0 if that's from before the history.
    /// Nothing before it has read it. Not kept when the song is saved: it may be another session that comes back.
    about: Option<u64>,
    /// Its own edits and cues that were waiting, and that it hasn't been told the end of. Not kept when the song is saved.
    pub(crate) waiting: std::collections::BTreeSet<u64>,
}

/// What a sample's slices are called where they count as one thing.
pub const SLICES: &str = "slices";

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
        Seen::kept(newest(song), 0)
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

    /// For one that comes back, with the numbers that were kept. Every change after the first counts as not seen. Of those up to
    /// the second it still isn't known, and the agent has been told that.
    pub fn kept(listed: u64, forgotten: u64) -> Seen {
        Seen {
            listed,
            forgotten,
            moved_told: listed,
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

    /// What others did that put bars into the song or took some out, and that wasn't told yet, oldest first.
    pub(crate) fn moved_since<'a>(
        &self,
        song: &'a Song,
        me: &Who,
    ) -> impl Iterator<Item = &'a Change> {
        let others = song.others_since(me, self.moved_told);
        others.filter(|change| !change.moved_bars.is_empty())
    }

    pub(crate) fn has_told_moved(&mut self, number: u64) {
        self.moved_told = self.moved_told.max(number);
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

    /// Whether this agent has been given the text about the song as it is now. That it changed isn't enough: it would write
    /// over words it never read.
    pub(crate) fn knows_about(&self, song: &Song) -> bool {
        self.about == Some(about_changed(song))
    }

    /// Whether it has read one in this song, or that there's none.
    pub(crate) fn has_read_about(&self) -> bool {
        self.about.is_some()
    }

    /// A reply had all of it, or this agent wrote it.
    pub(crate) fn has_read(&mut self, song: &Song) {
        self.about = Some(about_changed(song));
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

    /// Every change by someone else that this agent hasn't seen to the slices of this sample, newest first, if this number
    /// meant another slice before them, or none.
    pub fn renumbered<'a>(&self, song: &'a Song, me: &Who, one: Numbered) -> Vec<&'a Change> {
        let Numbered {
            sample,
            number,
            slice,
        } = one;
        let records = song.records();
        if records.get(sample).is_none() {
            return vec![];
        }
        let at = |slice: &Record| slice.get("set.at").and_then(|at| at.whole()).unwrap_or(0);
        let of = |slice: &Record| slice.owner() == Some(sample);
        let slices = records.naming_of(sample, Kind::Entry);
        let slices = slices.filter_map(|id| Some((id, records.get(id)?)));
        // Where each starts, going back from how it is now.
        let mut was: HashMap<Id, i64> = slices
            .filter(|(_, slice)| of(slice))
            .map(|(id, slice)| (id, at(slice)))
            .collect();
        // A slice that's gone can't be shown, so all of them count as one thing: the sample, or its slices.
        let changes = song.others_since(me, self.all_told_up_to()).rev();
        let unseen = changes.filter(|c| self.is_unseen(me, sample, SLICES, c));
        let mut all = vec![];
        for change in unseen {
            let mut is_about = false;
            for fact in change.facts.iter().rev() {
                is_about |= match fact {
                    Fact::Made(id, _) => was.remove(id).is_some(),
                    Fact::Gone(id, slice) if id.kind() == Kind::Entry && of(slice) => {
                        was.insert(*id, at(slice));
                        true
                    }
                    Fact::Set {
                        id, field, was: to, ..
                    } if field.to_string() == "set.at" => {
                        let to = to.as_ref().and_then(|at| at.whole());
                        let there = was.get_mut(id).zip(to);
                        there.map(|(there, to)| *there = to).is_some()
                    }
                    _ => false,
                };
            }
            if is_about {
                all.push(change);
            }
        }
        let mut was: Vec<(i64, Id)> = was.into_iter().map(|(id, at)| (at, id)).collect();
        was.sort();
        let meant = number.checked_sub(1).and_then(|n| was.get(n));
        match meant.is_some_and(|(_, id)| *id == slice) {
            true => vec![],
            false => all,
        }
    }

    /// Every change up to this one counts as seen, whatever it did.
    pub(crate) fn all_told_up_to(&self) -> u64 {
        match self.forgotten {
            0 => self.listed,
            _ => 0,
        }
    }

    /// Whether this change to a field is someone else's and this agent hasn't seen it. An empty field is the record being
    /// there or not.
    pub(crate) fn is_unseen(&self, me: &Who, id: Id, field: &str, change: &Change) -> bool {
        if (id, field) == (Id::SONG, ABOUT) {
            return change.by.who != *me && self.about != Some(change.number);
        }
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

fn about_changed(song: &Song) -> u64 {
    let last = song.last_changed(Id::SONG, ABOUT);
    last.map_or(0, |change| change.number)
}

fn newest(song: &Song) -> u64 {
    let newest = song.since(0).next_back();
    newest.map_or(0, |change| change.number)
}

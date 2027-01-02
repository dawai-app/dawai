use crate::actions::{all_back, without_what_comes_back};
use crate::aside::{Aside, Numbers};
use crate::history::{History, UNDO_CHANGE};
use crate::records::Draft;
use crate::sentence::{
    cut, full_name, what_an_undo_changed, what_changed, what_changed_then, what_sound_and_clip,
    what_was_done, what_was_made,
};
use crate::value::Field;
use crate::{
    Cause, Deed, Fact, Id, Kind, MovedBars, Nodes, Records, Refusal, Step, Value, Why, lookup,
    rules,
};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

/// The permanent id of a person or an agent. Their name is in [`People`](crate::People), because it can change.
///
/// A person's starts with `p`, and an agent's with `a`. It's the same in every song.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Who(Arc<str>);

impl Who {
    /// Every dawai called its person this before they had ids of their own. Whose it was isn't known any more.
    pub const ANY_PERSON: &str = "p1";
    /// dawai itself: neither a person nor an agent, so nobody's undo takes what it did for their own.
    pub const DAWAI: &str = "d1";

    pub fn new(id: &str) -> Who {
        Who(id.into())
    }

    pub fn id(&self) -> &str {
        &self.0
    }

    pub fn is_person(&self) -> bool {
        self.0.starts_with('p')
    }

    pub fn is_agent(&self) -> bool {
        self.0.starts_with('a')
    }

    /// Whether what this one did is `you`'s own: it's the same one, or it's [`ANY_PERSON`](Self::ANY_PERSON), who counts as
    /// the person who has the song open.
    pub fn counts_as(&self, you: &Who) -> bool {
        self == you || (self.id() == Who::ANY_PERSON && you.is_person())
    }
}

impl fmt::Display for Who {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Several changes by one person that are undone as one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The number of its first change. A name can be used again later, for another group.
    pub first: u64,
    /// What whoever made it calls it.
    pub name: Arc<str>,
    /// Which one of the group this is, from 1. A gap means that part of the group is missing.
    pub place: u64,
}

/// Who made a change, when, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct By {
    /// If a player made it, whoever started that player.
    pub who: Who,
    pub player: Option<Id>,
    /// Milliseconds since the start of 1970, UTC.
    pub date: i64,
    /// Where the song was.
    pub bar: i64,
    /// What an agent calls it, in its own words.
    pub title: Option<String>,
}

impl By {
    pub fn new(who: &Who, date: i64, bar: i64) -> By {
        By {
            who: who.clone(),
            player: None,
            date,
            bar,
            title: None,
        }
    }
}

/// The one way a song changes: a list of small facts, done together or not at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Never used twice.
    pub number: u64,
    pub by: By,
    /// An undo is never in one.
    pub group: Option<Group>,
    /// What it did, in dawai's words, to go after a person's name: `changed Bass Cutoff from 400 Hz
    /// to 900 Hz`. [`Change::shown_title`] is the one to show.
    pub title: String,
    /// One for each thing it changed, such as `Bass/Answer: 4 notes → 16`. At most ten, and then how
    /// many more there are.
    pub lines: Vec<String>,
    /// The changes this undoes, newest first. More than one when it undoes a group.
    pub undoes: Vec<u64>,
    /// The first change of the group this undo ended, so the name starts a new group. Cancelling a change
    /// doesn't end its group.
    pub ends: Option<u64>,
    /// Each time it put bars into the whole song or took some out, in order, so whoever goes by bar numbers can follow. Nearly
    /// always there's none. An undo has what it undoes the other way round, last first.
    pub moved_bars: Vec<MovedBars>,
    /// In the order they were done.
    pub facts: Vec<Fact>,
}

impl Change {
    /// The agent's own title if it gave one, and otherwise dawai's.
    pub fn shown_title(&self) -> &str {
        self.by.title.as_deref().unwrap_or(&self.title)
    }
}

/// What became of changes that were cancelled together. Each list has the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CancelledAll {
    /// The change that undid them. Nothing if none could be, or if all had been undone before.
    pub undo: Option<u64>,
    pub cancelled: Vec<u64>,
    /// Something else needs these.
    pub stay: Vec<u64>,
}

/// What a change is to whoever made it: something new, going back over what they did, or doing that again.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Course {
    New,
    Back,
    Again,
}

/// What an undo did, for whoever wants to name the changes: its title has no numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Undid {
    /// It undid an undo, so something is back.
    pub is_back: bool,
    /// The changes that are gone or back, the oldest first.
    pub changes: Vec<u64>,
    /// What they did, as the title says it after the colon.
    pub words: String,
}

/// A song and everything that was done to it.
///
/// ```
/// use song::*;
/// use std::sync::Arc;
///
/// let mut song = Song::new(Arc::new(Nodes::new(vec![])));
/// let anna = By::new(&Who::new("p1"), 0, 1);
///
/// let bass = song.new_id(Kind::Track);
/// let fields = [("name", "Bass".into()), ("colour", 4i64.into()), ("order", 3.0.into())];
/// song.edit(vec![Step::make(bass, fields)], anna.clone())?;
/// let change = song.edit(vec![Step::set(bass, "name", "Sub")], anna.clone())?.unwrap();
/// assert_eq!(song.change(change).unwrap().title, "renamed Bass to Sub");
///
/// song.undo(change, anna.clone())?;
/// assert_eq!(song.records().get(bass).unwrap().get("name"), Some(&"Bass".into()));
///
/// let refused = song.edit(vec![Step::set(bass, "colour", 13i64)], anna).unwrap_err();
/// assert_eq!(
///     refused.to_string(),
///     "t3.colour: it can't be 13. It can be a whole number from 1 to 12."
/// );
/// # Ok::<(), Refusal>(())
/// ```
#[derive(Clone, Debug)]
pub struct Song {
    records: Records,
    history: History,
    /// Ids before this are from before the history, so nobody can make them any more.
    first_new: u64,
    /// But for these: they were given out then and never used. Only in memory.
    still_to_make: Arc<HashSet<Id>>,
    next_id: u64,
    next_number: u64,
    /// The group each person's next change with a name goes in: the last change in it so far.
    groups: HashMap<(Who, Arc<str>), Group>,
    /// How far both counts may go, for a song that's being saved.
    aside: Option<Aside>,
    /// The last group that was started again. Only in memory: without it, starting again takes longer and does the same.
    started: Option<Arc<Started>>,
}

/// How a group that was started again left the song. If nothing has been done since, it can be taken back in one go, however
/// often it was started again. A knob in a panel does that for every turn.
#[derive(Debug)]
struct Started {
    who: Who,
    /// The first change of the group.
    first: u64,
    /// The change that this is about.
    last: u64,
    /// What the whole group comes to: from the song without it to the song after that change.
    did: Vec<Fact>,
}

impl Song {
    pub fn new(nodes: Arc<Nodes>) -> Song {
        let records = Records::new(nodes);
        let highest = records.iter().map(|(id, _)| id.number()).max();
        let next = highest.unwrap_or(0) + 1;
        Song {
            records,
            history: History::default(),
            first_new: next,
            still_to_make: Arc::default(),
            next_id: next,
            next_number: 1,
            groups: HashMap::new(),
            aside: None,
            started: None,
        }
    }

    /// An opened song: its own records, everything that was done to it after one change, and the last
    /// numbers that may have been given out.
    pub(crate) fn opened(
        records: Records,
        after: u64,
        changes: Vec<Change>,
        given: Numbers,
    ) -> Song {
        let mut song = Song {
            records,
            history: History::after(after),
            first_new: given.ids + 1,
            still_to_make: Arc::default(),
            next_id: given.ids + 1,
            next_number: given.changes + 1,
            groups: HashMap::new(),
            aside: None,
            started: None,
        };
        for change in changes {
            if let Some(group) = &change.group {
                let key = (change.by.who.clone(), group.name.clone());
                song.groups.insert(key, group.clone());
            }
            if let Some(first) = change.ends {
                song.groups.retain(|_, group| group.first != first);
            }
            song.history.add(Arc::new(change));
        }
        // One that can't be undone any more doesn't go on.
        let history = &song.history;
        song.groups
            .retain(|_, group| history.has_all_of(group.first));
        song
    }

    /// These were given out before the song was last closed, for steps that haven't been done yet, such as those of a private try. So
    /// they can still be made: otherwise nobody could know that an id from before then was never used.
    pub fn can_still_make(&mut self, ids: impl IntoIterator<Item = Id>) {
        self.still_to_make = Arc::new(ids.into_iter().collect());
    }

    /// This song was closed and has been `opened` again, and this one goes on in place of what was read. So whoever still has it
    /// needn't begin anew, and it's saved by whoever saves that one. Only if both are the same: where the history starts, the
    /// newest change with all that's in it, and every record. Otherwise it says no, and is as it was.
    pub fn goes_on_as(&mut self, opened: &Song) -> bool {
        let is_same = self.starts_after() == opened.starts_after()
            && self.since(0).next_back() == opened.since(0).next_back()
            && self.given().is_within(opened.given())
            && self.records == opened.records;
        if is_same {
            // All three together: what this one counted is what was set aside on the disk for the saver that's gone.
            (self.next_id, self.next_number) = (opened.next_id, opened.next_number);
            self.aside = opened.aside.clone();
        }
        is_same
    }

    /// The same song, as if all of it is from before its history. No id or number it has used is given out again.
    /// It isn't saved anywhere yet.
    pub fn without_history(&self) -> Song {
        let given = self.given();
        Song::opened(self.records.clone(), given.changes, vec![], given)
    }

    /// From here on, numbers are only given out once they've been set aside.
    pub(crate) fn set_aside(&mut self, aside: Aside) {
        self.aside = Some(aside);
    }

    /// The last change before its history.
    pub(crate) fn starts_after(&self) -> u64 {
        self.history.starts_after()
    }

    /// The last numbers given out.
    pub(crate) fn given(&self) -> Numbers {
        Numbers {
            changes: self.next_number - 1,
            ids: self.next_id - 1,
        }
    }

    /// Call it before giving out what has just been counted.
    fn counted(&mut self) {
        let given = self.given();
        if let Some(aside) = &mut self.aside {
            aside.reach(given);
        }
    }

    pub fn records(&self) -> &Records {
        &self.records
    }

    /// For a draft, which leaves everything as it was.
    pub(crate) fn records_mut(&mut self) -> &mut Records {
        &mut self.records
    }

    /// An id for something about to be made. It's never given out again, even if it isn't used.
    /// A private try takes its ids here too: see [`Song::on_top`].
    pub fn new_id(&mut self, kind: Kind) -> Id {
        let id = Id::new(kind, self.next_id);
        self.next_id += 1;
        self.counted();
        id
    }

    /// The steps that make a track with the nodes it always has, joined up and going to the final mix.
    /// More can go in the same edit. Without the cable to the final mix, it's silent.
    pub fn new_track(&mut self, name: &str, colour: i64, order: f64) -> (Id, Vec<Step>) {
        let track = self.new_id(Kind::Track);
        let mut steps = vec![Step::make(
            track,
            [
                ("name", name.into()),
                ("colour", colour.into()),
                ("order", order.into()),
            ],
        )];
        steps.extend(self.records.nodes().own_nodes(track, self.next_id));
        self.next_id += self.records.nodes().numbers_for_a_track();
        self.counted();
        let fields = [
            ("from", Value::Id(track)),
            ("tap", "after".into()),
            ("to", Id::MAIN.into()),
        ];
        steps.push(Step::make(self.new_id(Kind::Cable), fields));
        (track, steps)
    }

    /// Does every step or none, and returns the change's number. `None` if everything was already
    /// as asked, so there's nothing to undo.
    pub fn edit(&mut self, steps: Vec<Step>, by: By) -> Result<Option<u64>, Refusal> {
        self.edit_in(None, steps, by, None, vec![])
    }

    /// The song as [`edit`](Song::edit) would leave it with these steps, or its refusal of them. Nothing changes, and it takes no
    /// number. `None` if everything is already as asked.
    pub fn as_if(&mut self, steps: Vec<Step>) -> Result<Option<Records>, Refusal> {
        let facts = self.done(steps)?;
        if facts.is_empty() {
            return Ok(None);
        }
        let then = self.records.clone();
        self.records.put_back(facts);
        Ok(Some(then))
    }

    /// Does every step or none to the records, with who's behind it if it's refused.
    pub(crate) fn done(&mut self, steps: Vec<Step>) -> Result<Vec<Fact>, Refusal> {
        self.done_after(steps, &[])
    }

    /// The same once these changes have been taken back, so they aren't behind anything.
    fn done_after(&mut self, steps: Vec<Step>, gone: &[u64]) -> Result<Vec<Fact>, Refusal> {
        for step in &steps {
            if let Step::Make { id, .. } = step {
                self.check_new(*id)?;
            }
        }
        let facts = self.records.edit(steps);
        facts.map_err(|mut refusal| {
            let hangs_on = std::mem::take(&mut refusal.hangs_on);
            self.name_causes(refusal, &hangs_on, gone, true)
        })
    }

    /// The same as [`edit`](Song::edit), as part of a group. It's this person's own group, even if someone else uses the
    /// same name. Undoing a group ends it, and the name then starts a new one.
    pub fn edit_group(
        &mut self,
        group: &str,
        steps: Vec<Step>,
        by: By,
    ) -> Result<Option<u64>, Refusal> {
        self.edit_in(Some(group.into()), steps, by, None, vec![])
    }

    /// The same as both, for an edit that may have been one larger action: [`Outcome::deed`](crate::Outcome::deed). Only its
    /// title is made with that. Its words are kept, and the action isn't.
    ///
    /// `moved_bars` is [`Outcome::moved_bars`](crate::Outcome::moved_bars), and is kept with the change.
    ///
    /// What the steps set to what it was already isn't kept, as in every edit, but for the fields in `also_the_same`. Only the
    /// stage knows those: an older change still waits to set them, and this one has to be heard before it.
    pub fn edit_as(
        &mut self,
        deed: Option<&Deed>,
        moved_bars: Vec<MovedBars>,
        also_the_same: &[(Id, Field)],
        group: Option<&str>,
        steps: Vec<Step>,
        by: By,
    ) -> Result<Option<u64>, Refusal> {
        self.check_by(&by)?;
        let mut facts = self.done(steps)?;
        for (id, field) in also_the_same {
            self.keep_the_same(&mut facts, *id, *field);
        }
        Ok(self.log_edit(group.map(Arc::from), facts, by, deed, moved_bars))
    }

    /// If all of these facts leave this field as it was before them, they say so from here on, with one that sets it to that.
    fn keep_the_same(&self, facts: &mut Vec<Fact>, of: Id, its: Field) {
        let Some(record) = self.records.get(of) else {
            return;
        };
        let is_it =
            |fact: &Fact| matches!(fact, Fact::Set { id, field, .. } if (*id, *field) == (of, its));
        // One that was made or removed just now has nothing from before.
        if facts
            .iter()
            .any(|fact| fact.id() == of && !matches!(fact, Fact::Set { .. }))
        {
            return;
        }
        let now = record.at(its).cloned();
        let first = facts.iter().find(|fact| is_it(fact));
        if matches!(first, Some(Fact::Set { was, .. }) if *was != now) {
            return;
        }
        facts.retain(|fact| !is_it(fact));
        facts.push(Fact::Set {
            id: of,
            field: its,
            was: now.clone(),
            now,
        });
    }

    /// Becomes another state of this same song, such as one of its versions, in one change that's called `title`: everything but
    /// the song's name. What's the same in both isn't touched, and ids stay what they were there. `None` if nothing is different.
    ///
    /// An edit can't do this, because it never makes something with an id that was used before. So only whoever opens a version
    /// may call it, and never with steps or records from outside.
    pub fn becomes(
        &mut self,
        those: &Records,
        title: &str,
        by: By,
    ) -> Result<Option<u64>, Refusal> {
        self.check_by(&by)?;
        let facts = self.records.to_become(those);
        let put = |draft: &mut Draft| facts.into_iter().try_for_each(|fact| draft.put(fact));
        let facts = self.records.change(put)?;
        if facts.is_empty() {
            return Ok(None);
        }
        // They were all given out in this song. But if its counts were lost since, nothing new may get one of these.
        let highest = self.records.iter().map(|(id, _)| id.number()).max();
        self.next_id = self.next_id.max(highest.unwrap_or(0) + 1);
        let lines = what_was_done(&self.records, &facts, None).lines;
        let number = self.new_number();
        self.log(Change {
            number,
            by,
            group: None,
            title: title.into(),
            lines,
            undoes: vec![],
            ends: None,
            moved_bars: vec![],
            facts,
        });
        Ok(Some(number))
    }

    /// The next number from the one count that changes, cues and landings share. Never given out
    /// again.
    pub fn new_number(&mut self) -> u64 {
        self.next_number += 1;
        self.counted();
        self.next_number - 1
    }

    /// The number that's given next, for [`Song::give_back`].
    pub fn next_number(&self) -> u64 {
        self.next_number
    }

    /// After a look ahead: this number and those after it weren't given to anyone, and no change has one.
    pub fn give_back(&mut self, from: u64) {
        debug_assert!(from <= self.next_number && self.change(from).is_none());
        self.next_number = from;
    }

    fn edit_in(
        &mut self,
        group: Option<Arc<str>>,
        steps: Vec<Step>,
        by: By,
        deed: Option<&Deed>,
        moved_bars: Vec<MovedBars>,
    ) -> Result<Option<u64>, Refusal> {
        self.check_by(&by)?;
        let facts = self.done(steps)?;
        Ok(self.log_edit(group, facts, by, deed, moved_bars))
    }

    /// For facts that have just been done. `None` if there are none.
    fn log_edit(
        &mut self,
        group: Option<Arc<str>>,
        facts: Vec<Fact>,
        by: By,
        deed: Option<&Deed>,
        moved_bars: Vec<MovedBars>,
    ) -> Option<u64> {
        if facts.is_empty() {
            return None;
        }
        let words = what_was_done(&self.records, &facts, deed);
        let number = self.new_number();
        let group = group.map(|name| {
            let key = (by.who.clone(), name.clone());
            let last = self.groups.entry(key).or_insert(Group {
                first: number,
                name,
                place: 0,
            });
            last.place += 1;
            last.clone()
        });
        self.log(Change {
            number,
            by,
            group,
            title: words.title,
            lines: words.lines,
            undoes: vec![],
            ends: None,
            moved_bars,
            facts,
        });
        Some(number)
    }

    /// Starts this person's group again: takes back everything it has done, and does these steps instead. What's kept is one
    /// ordinary change in the same group, with only the difference from how the song is now. `None` if there is none.
    ///
    /// Refused if undoing the group would be, or if the steps would be after that. Without such a group, or once it was
    /// undone, it's [`edit_group`](Song::edit_group). Its title is about that difference, and never about a larger action.
    ///
    /// If it brings back something the group had removed, the history names this change as what made that and its fields, and
    /// not what first did: whoever has the group did take it out and put it back. [`draft_again`](Song::draft_again) is for
    /// making the steps.
    ///
    /// `moved_bars` is what these steps move, as in [`edit_as`](Song::edit_as). In the change, what the group had moved comes before
    /// that, the other way round. What the steps only put back as it was isn't in it.
    pub fn edit_again(
        &mut self,
        group: &str,
        steps: Vec<Step>,
        moved_bars: Vec<MovedBars>,
        by: By,
    ) -> Result<Option<u64>, Refusal> {
        self.check_by(&by)?;
        let (back, undoes) = self.take_back(&by.who, group)?;
        let done = match self.done_after(steps, &undoes) {
            Ok(done) => done,
            Err(refusal) => {
                self.records.put_back(back);
                return Err(refusal);
            }
        };
        let did = done.clone();
        let facts = self.records.as_one(back, done);
        // All of it at once, because that's how it lands and how it's read from the disk.
        let put = |draft: &mut Draft| facts.into_iter().try_for_each(|fact| draft.put(fact));
        let facts = self.records.change(put);
        let facts = facts.map_err(|r| self.with_who(r, &[]))?;
        let who = by.who.clone();
        let back = self.bars_moved_back(&undoes).into_iter();
        let moved_bars = without_what_comes_back(back.chain(moved_bars));
        let number = self.log_edit(Some(group.into()), facts, by, None, moved_bars);
        // If nothing was different, what's known about the change before still holds.
        if let Some(last) = number {
            self.started = self.group(&who, group).map(|first| {
                let started = Started {
                    who,
                    first,
                    last,
                    did,
                };
                Arc::new(started)
            });
        }
        Ok(number)
    }

    /// Takes back what a group has done, without saying so in the history. Gives what that did, and which changes it was.
    /// Nothing if there's no such group, or none of it still counts.
    pub(crate) fn take_back(
        &mut self,
        who: &Who,
        group: &str,
    ) -> Result<(Vec<Fact>, Vec<u64>), Refusal> {
        let first = self.group(who, group);
        let all = first.map_or(&[][..], |first| self.history.with_its_group(first));
        if all.iter().all(|n| self.undone_by(*n).is_some()) {
            return Ok((vec![], vec![]));
        }
        // The song was valid then, and nobody has touched it since, so there's nothing to look at again.
        let newest = self.history.newest();
        let started = self.started.as_ref();
        let started =
            started.filter(|s| s.who == *who && Some(s.first) == first && Some(s.last) == newest);
        if let Some(started) = started {
            let counts = all.iter().rev().copied();
            let counts = counts.filter(|n| self.undone_by(*n).is_none()).collect();
            let back = started.did.iter().rev();
            let back = back.map(|fact| fact.clone().reversed()).collect();
            self.records.put_back(started.did.clone());
            return Ok((back, counts));
        }
        let (all, history, mut undoes) = (all.to_vec(), &self.history, vec![]);
        let facts = self.records.change(|draft| {
            undoes = history.undo(draft, &all)?;
            Ok(())
        });
        let facts = facts.map_err(|r| self.with_who(r, &undoes))?;
        Ok((facts, undoes))
    }

    /// Undoes a change by making a new one, and returns its number. If the change is in a group,
    /// this undoes everything in the group that isn't undone yet, and ends the group. Undoing an
    /// undo is a redo.
    ///
    /// Refused if anyone has changed the same thing since, unless that has been undone too, or if
    /// the song wouldn't be valid.
    pub fn undo(&mut self, number: u64, by: By) -> Result<u64, Refusal> {
        let group = self.history.with_its_group(number).to_vec();
        let targets = if group.is_empty() {
            vec![number]
        } else {
            group
        };
        let ends = self.change(number).and_then(|c| c.group.as_ref());
        self.undo_all(&targets, ends.map(|group| group.first), by)
    }

    /// Works something out on the song as it would be with this change undone, or its whole group. Nothing is changed by it.
    /// Refused as the undo would be.
    pub fn without<T>(
        &mut self,
        number: u64,
        work: impl FnOnce(&mut Song) -> T,
    ) -> Result<T, Refusal> {
        let targets = match self.history.with_its_group(number) {
            [] => vec![number],
            group => group.to_vec(),
        };
        let mut undoes = vec![];
        let history = &self.history;
        let facts = self.records.change(|draft| {
            undoes = history.undo(draft, &targets)?;
            Ok(())
        });
        let facts = facts.map_err(|no| self.with_who(no, &undoes))?;
        let done = work(self);
        self.records.put_back(facts);
        Ok(done)
    }

    /// Undoes just this change, and leaves the rest of its group as it is. For cancelling one that
    /// hasn't been heard yet.
    pub fn cancel(&mut self, number: u64, by: By) -> Result<u64, Refusal> {
        self.undo_all(&[number], None, by)
    }

    /// Cancels many changes in one, which nobody has heard yet. They come oldest first. If something else needs some of them, those
    /// stay, with what they need in turn, and all others are cancelled. One undo of it brings them all back.
    pub fn cancel_all(&mut self, numbers: &[u64], by: By) -> Result<CancelledAll, Refusal> {
        self.check_by(&by)?;
        let all = self.history.standing(numbers);
        if all.is_empty() {
            return Ok(CancelledAll::default());
        }
        if let Ok(undo) = self.undo_all(&all, None, by.clone()) {
            return Ok(CancelledAll {
                undo: Some(undo),
                cancelled: all,
                stay: vec![],
            });
        }
        let mut cancelled = self.history.those_that_can(&mut self.records, &all);
        let undo = match cancelled.is_empty() {
            true => None,
            // Each of them fitted on top of the others, so all of them do.
            false => self.undo_all(&cancelled, None, by).ok(),
        };
        if undo.is_none() {
            cancelled.clear();
        }
        let is_gone: HashSet<u64> = cancelled.iter().copied().collect();
        // What only a change that stays has undone is still undone, so nothing is left of it.
        let stay = all.into_iter().filter(|number| !is_gone.contains(number));
        let stay = stay.filter(|number| self.undone_by(*number).is_none());
        Ok(CancelledAll {
            undo,
            stay: stay.collect(),
            cancelled,
        })
    }

    /// Cancels all of these in one change, which nobody has heard yet, or none of them. Refused if something else needs one.
    pub fn cancel_together(&mut self, numbers: &[u64], by: By) -> Result<u64, Refusal> {
        let all = self.history.standing(numbers);
        self.undo_all(&all, None, by)
    }

    fn undo_all(&mut self, targets: &[u64], ends: Option<u64>, by: By) -> Result<u64, Refusal> {
        self.check_by(&by)?;
        let mut undoes = vec![];
        // The words for a drag are made from the song as the drag left it: that's now, if this undoes it, and after this if
        // it brings it back.
        let still = targets.iter().filter(|n| self.undone_by(**n).is_none());
        let still: Vec<u64> = still.copied().collect();
        // Among several there can be undos, and then no two values say what all of it was.
        let is_undo = |n: &u64| self.change(*n).is_some_and(|c| !c.undoes.is_empty());
        let as_it_is = match targets.len() > 1 && targets.iter().any(is_undo) {
            true => None,
            false => self.as_one(&self.really(&still).1),
        };
        let history = &self.history;
        let facts = self.records.change(|draft| {
            undoes = history.undo(draft, targets)?;
            Ok(())
        });
        let facts = facts.map_err(|r| self.with_who(r, &undoes))?;
        let title = self.title_of_undoing(&undoes, as_it_is);
        let moved_bars = self.bars_moved_back(&undoes);
        let lines = what_an_undo_changed(&self.records, &facts);
        let number = self.new_number();
        self.groups.retain(|_, group| Some(group.first) != ends);
        self.log(Change {
            number,
            by,
            group: None,
            title,
            lines,
            undoes,
            ends,
            moved_bars,
            facts,
        });
        Ok(number)
    }

    /// What undoing these changes moves, the newest first.
    fn bars_moved_back(&self, undoes: &[u64]) -> Vec<MovedBars> {
        let undone = undoes.iter().filter_map(|number| self.change(*number));
        undone
            .flat_map(|change| all_back(&change.moved_bars))
            .collect()
    }

    /// The first change of the group that this person's next change with this name goes in.
    pub fn group(&self, who: &Who, name: &str) -> Option<u64> {
        let group = self.groups.get(&(who.clone(), name.into()));
        group.map(|g| g.first)
    }

    pub fn change(&self, number: u64) -> Option<&Change> {
        self.history.change(number)
    }

    /// Every change after this number, oldest first. From 0 it's all of them.
    pub fn since(&self, number: u64) -> impl DoubleEndedIterator<Item = &Change> {
        self.history.since(number).map(|change| &**change)
    }

    /// The same, to be kept without copying what they did.
    pub(crate) fn shared_since(&self, number: u64) -> impl Iterator<Item = &Arc<Change>> {
        self.history.since(number)
    }

    /// What everyone else has done after this number.
    pub fn others_since(&self, who: &Who, number: u64) -> impl DoubleEndedIterator<Item = &Change> {
        self.since(number).filter(move |c| c.by.who != *who)
    }

    /// The newest change to touch a field. `None` if it's as it was before the history.
    pub fn last_changed(&self, id: Id, field: &str) -> Option<&Change> {
        let record = self.records.get(id)?;
        let field = rules::field(&self.records, id, record, field).ok()?;
        self.change(self.history.last_changed(id, field))
    }

    /// The change that made this record, or that last brought it back. `None` if it's from before
    /// the history, or isn't there.
    pub fn made_by(&self, id: Id) -> Option<&Change> {
        self.records.get(id)?;
        self.change(self.history.last_there(id))
    }

    /// Which of their own changes this person's next undo takes back, and which the next redo.
    ///
    /// Taking back what someone else did is something they did themselves, like an edit. Only undoing their own is
    /// going back, and bringing that back again is a redo. Nothing is left to redo once they've done something new.
    pub fn next_undo(&self, who: &Who) -> (Option<u64>, Option<u64>) {
        let own = (self.since(0).rev()).filter(|c| c.by.who.counts_as(who));
        let (mut undo, mut redo, mut new) = (None, None, false);
        for change in own {
            let counts = self.undone_by(change.number).is_none();
            match self.course(change, who) {
                Course::Back if counts && !new => redo = redo.or(Some(change.number)),
                Course::Back => {}
                Course::Again | Course::New if counts => undo = undo.or(Some(change.number)),
                Course::Again | Course::New => {}
            }
            new |= self.course(change, who) == Course::New;
            if undo.is_some() && (new || redo.is_some()) {
                break;
            }
        }
        (undo, redo)
    }

    /// What this person's undo would take back if this change of theirs weren't there: the one before it. For when that one
    /// can't be undone. `None` if it's somebody else's, or what a redo takes back.
    pub fn undo_before(&self, who: &Who, number: u64) -> Option<u64> {
        let asked = self.change(number)?;
        if !asked.by.who.counts_as(who) || self.course(asked, who) == Course::Back {
            return None;
        }
        let own = (self.since(0).rev()).filter(|c| c.by.who.counts_as(who));
        let mut counts = own
            .filter(|c| self.undone_by(c.number).is_none() && self.course(c, who) != Course::Back);
        // A group is undone whole, by its newest change. And what was redone is undone by its redo. So the older ones are no
        // steps of their own.
        let mut steps = HashSet::new();
        let before = counts.find(|c| {
            let (did, _) = self.went_back_to(c, who);
            let step = did.group.as_ref().map_or(did.number, |g| g.first);
            steps.insert(step) && c.number < number
        });
        before.map(|c| c.number)
    }

    /// What one of `who`'s own changes was to them.
    fn course(&self, change: &Change, who: &Who) -> Course {
        match self.went_back_to(change, who).1 {
            0 => Course::New,
            n if n % 2 == 1 => Course::Back,
            _ => Course::Again,
        }
    }

    /// The new thing that one of `who`'s own changes goes back to, by undoing their own, and over how many undos.
    fn went_back_to<'a>(&'a self, mut change: &'a Change, who: &Who) -> (&'a Change, usize) {
        let mut back = 0;
        while let Some(undone) = change.undoes.first().and_then(|n| self.change(*n))
            && undone.by.who.counts_as(who)
        {
            back += 1;
            change = undone;
        }
        (change, back)
    }

    /// The change that undid this one, if it's undone now.
    pub fn undone_by(&self, number: u64) -> Option<u64> {
        self.history.undone_by(number)
    }

    fn log(&mut self, change: Change) {
        self.history.add(Arc::new(change));
    }

    /// The rules only know what's in the way. The history knows who put it there, and when.
    fn with_who(&self, mut refusal: Refusal, undoing: &[u64]) -> Refusal {
        let hangs_on = std::mem::take(&mut refusal.hangs_on);
        if let Some(oldest) = undoing.iter().min() {
            refusal = self.changed_since(refusal, &hangs_on, *oldest, undoing);
        }
        self.name_causes(refusal, &hangs_on, undoing, false)
    }

    fn name_causes(
        &self,
        mut refusal: Refusal,
        hangs_on: &[(Id, Vec<Field>)],
        undoing: &[u64],
        taken_back: bool,
    ) -> Refusal {
        for cause in refusal.causes.iter_mut().filter(|c| c.change.is_none()) {
            let fields = hangs_on.iter().find(|(id, _)| cause.id == Some(*id));
            if let Some((id, fields)) = fields {
                let put = self.history.put_there(*id, fields, undoing, taken_back);
                self.say_who(cause, put);
            }
        }
        for cause in &mut refusal.causes {
            let change = cause.change.and_then(|change| self.change(change));
            let facts = change.map_or(&[][..], |change| &change.facts);
            let field = cause.field.as_deref();
            let name = cause
                .id
                .and_then(|id| full_name(&self.records, facts, id, field));
            // The refused edit itself may have made what's in the way, and then the rule named it.
            cause.name = name.or(cause.name.take());
        }
        refusal
    }

    fn say_who(&self, cause: &mut Cause, put: Option<(Option<Field>, u64)>) {
        let Some((field, change)) = put else { return };
        cause.field = field.map(|field| field.to_string());
        cause.change = Some(change);
        cause.who = self.change(change).map(|c| c.by.who.clone());
    }

    /// An undo goes back to something that was fine once, so if a rule refuses it, something has
    /// changed since. That may be the very thing the rule refused, or something that decides what it
    /// can be, which an edit's refusal doesn't list.
    fn changed_since(
        &self,
        refusal: Refusal,
        hangs_on: &[(Id, Vec<Field>)],
        oldest: u64,
        undoing: &[u64],
    ) -> Refusal {
        let mut since = vec![];
        let listed = |id| refusal.causes.iter().any(|c| c.id == Some(id));
        let own = refusal.id.map(|id| {
            let its = hangs_on.iter().filter(|(of, _)| *of == id);
            let its = its.flat_map(|(_, fields)| fields).copied();
            (
                id,
                its.chain(rules::placed_by(id.kind()).iter().copied())
                    .collect::<Vec<_>>(),
            )
        });
        for (id, fields) in own.iter().chain(hangs_on) {
            // All its fields together: what only brought it back has no say if one of them was put back since.
            // If one change set several, it's the last that's named.
            let fields: Vec<_> = fields.iter().rev().copied().collect();
            let put = self.history.put_there(*id, &fields, undoing, false);
            let known = since.iter().any(|c: &Cause| c.id == Some(*id)) || listed(*id);
            if !known && put.is_some_and(|(_, change)| change > oldest) {
                let mut cause = Cause::new(&self.records, *id);
                self.say_who(&mut cause, put);
                since.push(cause);
            }
        }
        let later = since.len() as u32;
        let newest = |causes: &[Cause]| causes.iter().filter_map(|c| c.change).max();
        let listed = hangs_on.iter().filter(|(id, _)| listed(*id));
        let listed = listed.filter_map(|(id, fields)| {
            let (_, change) = self.history.put_there(*id, fields, undoing, false)?;
            (change > oldest).then_some(change)
        });
        // What to do about an edit isn't what to do about an undo.
        let fix = match newest(&since).max(listed.max()) {
            Some(change) => format!("{UNDO_CHANGE}{change} first"),
            None => refusal.fix.clone(),
        };
        since.extend(refusal.causes.iter().cloned());
        since.truncate(Refusal::MOST_CAUSES);
        Refusal {
            fix,
            causes_in_all: refusal.causes_in_all + later,
            causes: since,
            ..refusal
        }
    }

    fn check_by(&self, by: &By) -> Result<(), Refusal> {
        if let Some(player) = by.player
            && (player.kind() != Kind::Player || self.records.get(player).is_none())
        {
            let wrong = format!("there's no player {player}");
            let refusal = Refusal::new(wrong, "Name one that's in the song");
            return Err(refusal.why(Why::NotThere));
        }
        Ok(())
    }

    /// Ids are never used again, even after an undo.
    fn check_new(&self, id: Id) -> Result<(), Refusal> {
        if id.kind() == Kind::Song {
            let refusal = Refusal::new("there's only ever one song", "Change that one instead");
            return Err(refusal.on(id));
        }
        let wrong = if self.records.get(id).is_some() {
            "it's already there"
        } else if self.history.was_ever_there(id)
            || id.number() < self.first_new && !self.still_to_make.contains(&id)
        {
            "that id has been used before"
        } else if id.number() >= self.next_id {
            "that id hasn't been given out"
        } else {
            return Ok(());
        };
        Err(Refusal::new(wrong, "Take a new id for it").on(id))
    }

    /// The words for this change and those of its group before it, if they were one move, such as a drag: from where that
    /// began to where this left it, or that it was added, if the first of them made it. Nothing once anyone has set the same
    /// thing again: the words come from the song as it is now, so they'd say that value.
    pub fn group_in_words(&self, change: &Change) -> Option<String> {
        change.group.as_ref()?;
        let all = self.history.with_its_group(change.number).iter();
        let so_far = all.filter(|n| **n <= change.number && self.undone_by(**n).is_none());
        let so_far: Vec<u64> = so_far.copied().collect();
        if let Some(added) = self.sound_and_clip(&so_far) {
            return Some(added);
        }
        let Some(Fact::Set { id, field, .. }) = change.facts.last() else {
            return None;
        };
        if self.history.last_changed(*id, *field) != change.number {
            return None;
        }
        self.as_one(&so_far)
    }

    /// The same for a list of what was done before: the words there were right after this change, whatever has been done since.
    /// Names are as they are now. Nothing once the thing itself is gone, unless this group made it: then it's told as it was.
    pub fn group_in_words_then(&self, change: &Change) -> Option<String> {
        change.group.as_ref()?;
        let all = self.history.with_its_group(change.number).iter();
        let counted = |n: &u64| {
            let undo = self.undone_by(*n);
            *n <= change.number && undo.is_none_or(|undo| undo > change.number)
        };
        let so_far = all.filter(|n| counted(n));
        let so_far: Vec<u64> = so_far.copied().collect();
        let made = self.made_and_set(&so_far);
        if let Some(made) = made.or_else(|| self.sound_and_clip(&so_far)) {
            return Some(made);
        }
        let one = self.one_move(&so_far)?;
        self.records.get(one.id())?;
        Some(what_changed_then(&self.records, &[one]))
    }

    /// What an undo really did: not that it undid an undo, but that something is back. `None` for any other change.
    pub fn undid(&self, change: &Change) -> Option<Undid> {
        if change.undoes.is_empty() {
            return None;
        }
        let (is_back, changes) = self.really(&change.undoes);
        let words = change.title.split_once(": ").map_or("", |(_, words)| words);
        Some(Undid {
            is_back,
            changes,
            words: words.into(),
        })
    }

    /// Whether undoing these brings something back, and the changes it's about in the end, the oldest first.
    fn really(&self, undoes: &[u64]) -> (bool, Vec<u64>) {
        let (mut undoes, mut is_back) = (undoes, false);
        while let [one] = undoes
            && let Some(change) = self.change(*one)
            && !change.undoes.is_empty()
        {
            undoes = &change.undoes;
            is_back = !is_back;
        }
        let mut changes = undoes.to_vec();
        changes.sort();
        (is_back, changes)
    }

    /// The words for several changes that were one move, such as a drag. If the first made something and the others only set
    /// that, it was added. Or they all set the same field: from how it was before the first to how it was after the last,
    /// and the song has to be as it was then. Nothing if they weren't, if it ended where it began, or if someone gave one a title of their own.
    fn as_one(&self, changes: &[u64]) -> Option<String> {
        let made = self.made_and_set(changes);
        if let Some(made) = made.or_else(|| self.sound_and_clip(changes)) {
            return Some(made);
        }
        let one = self.one_move(changes)?;
        Some(what_changed(&self.records, &[one]).title)
    }

    /// The words for making something and then only setting that, as the first turn of an unused send's knob does. They say what
    /// the first change would have said if it had made the thing as the last one left it.
    fn made_and_set(&self, changes: &[u64]) -> Option<String> {
        let all = self.without_own_titles(changes)?;
        let (first, later) = all.split_first()?;
        let mut later = later.iter().flat_map(|change| &change.facts);
        let id = later.clone().next()?.id();
        let makes_it = |fact: &Fact| matches!(fact, Fact::Made(made, _) if *made == id);
        let sets_it = |fact: &Fact| matches!(fact, Fact::Set { id: of, .. } if *of == id);
        if !first.facts.iter().any(makes_it) || !later.all(sets_it) {
            return None;
        }
        let facts = all.iter().flat_map(|change| &change.facts).cloned();
        what_was_made(&self.records, &facts.collect::<Vec<_>>(), id)
    }

    /// The words for giving a track a sound from a sample and then a clip that plays it, as one drop on an empty slot does.
    fn sound_and_clip(&self, changes: &[u64]) -> Option<String> {
        let [sound, clip] = self.without_own_titles(changes)?[..] else {
            return None;
        };
        let facts: Vec<Fact> = [sound, clip]
            .iter()
            .flat_map(|c| &c.facts)
            .cloned()
            .collect();
        what_sound_and_clip(&self.records, &facts)
    }

    /// Several changes that nobody gave a title of their own.
    fn without_own_titles(&self, changes: &[u64]) -> Option<Vec<&Change>> {
        let all: Option<Vec<&Change>> = changes.iter().map(|n| self.change(*n)).collect();
        all.filter(|all| all.len() > 1 && all.iter().all(|c| c.by.title.is_none()))
    }

    /// What such changes come to. Nothing if they weren't one move.
    fn one_move(&self, changes: &[u64]) -> Option<Fact> {
        let all = self.without_own_titles(changes)?;
        let mut facts = all.iter().flat_map(|change| &change.facts);
        let Fact::Set {
            id,
            field,
            was,
            now,
        } = facts.next()?
        else {
            return None;
        };
        let mut last = now;
        for fact in facts {
            match fact {
                Fact::Set {
                    id: of,
                    field: its,
                    now,
                    ..
                } if (of, its) == (id, field) => last = now,
                _ => return None,
            }
        }
        let one = Fact::Set {
            id: *id,
            field: *field,
            was: was.clone(),
            now: last.clone(),
        };
        // A setting that nobody has set is where it starts.
        let start = || {
            let record = self.records.get(*id).filter(|_| field.setting)?;
            let setting = lookup::setting(&self.records, id.kind(), record, field.name)?;
            setting.start.clone()
        };
        let [from, to] = [was, last].map(|value| value.clone().or_else(start));
        (from != to).then_some(one)
    }

    /// Undoing an undo says what's back, instead of "undid the undoing of the undoing". There are no numbers in it: those are in
    /// [`Song::undid`].
    fn title_of_undoing(&self, undoes: &[u64], as_it_was: Option<String>) -> String {
        let (is_back, changes) = self.really(undoes);
        let did = if is_back { "brought back" } else { "undid" };
        let as_one = if is_back {
            self.as_one(&changes)
        } else {
            as_it_was
        };
        if let Some(words) = as_one {
            return cut(&format!("{did}: {words}"));
        }
        let Some(last) = changes.last().and_then(|n| self.change(*n)) else {
            return format!("{did} an earlier change");
        };
        let title = last.shown_title();
        cut(&match changes.len() {
            1 => format!("{did}: {title}"),
            count => format!("{did} {count} changes, the last: {title}"),
        })
    }
}

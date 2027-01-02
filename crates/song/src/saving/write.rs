//! Writing a song's files, in an order that leaves a song that opens wherever it stops:
//!
//! 1. Numbers are set aside before they're given out.
//! 2. Someone new, or a new name, is written before their change.
//! 3. A change goes at the end of the history.
//! 4. Lines beside the history come after the change they name.
//! 5. The song is written beside the old one, and swapped in. It never has a change that the history hasn't.
//!
//! Anything that fails can be asked for again: nothing counts as written until all of it is on disk.
use super::beside::Beside;
use super::disk::{Disk, half, swap_in};
use super::text::{put_change, put_people, put_record};
use super::versions::{
    CantVersion, Kept, MadeVersion, NewVersion, ReadVersion, Versions, remove_half,
};
use super::{BESIDE, HISTORY, NUMBERS, PEOPLE, SONG, VERSION, is_full};
use crate::aside::Numbers;
use crate::{Change, People, Records, Song};
use std::io;
use std::sync::Arc;

/// What the files hold as they were found or made.
pub(super) struct Start {
    /// The song as far as the history goes.
    pub records: Records,
    /// The last change in the history.
    pub last: u64,
    /// The last change in the song's own file.
    pub in_song: u64,
    /// How long the history is, up to the end of its last whole line.
    pub history: u64,
    pub mend: Option<Mend>,
    pub people: People,
    /// What was there for them and couldn't be read, to be kept beside the new one.
    pub people_unread: Option<Vec<u8>>,
    pub beside: Beside,
    /// The same for the lines beside the history.
    pub beside_unread: Option<Vec<u8>>,
}

/// All of a song that isn't only in its folder, as it was at one change. It has everything its files have, but for those that couldn't
/// be read. Taking it copies no change, so the song's own thread can.
#[derive(Clone, Debug)]
pub struct Whole {
    pub(super) records: Records,
    /// The change its history starts after, and all that came since.
    pub(super) after: u64,
    pub(super) changes: Vec<Arc<Change>>,
    pub(super) given: Numbers,
    pub(super) people: People,
    pub(super) beside: Beside,
}

impl Whole {
    pub fn of(song: &Song, people: &People, beside: &Beside) -> Whole {
        Whole {
            records: song.records().clone(),
            after: song.starts_after(),
            changes: song.shared_since(0).cloned().collect(),
            given: song.given(),
            people: people.clone(),
            beside: beside.clone(),
        }
    }
}

/// A history that isn't right, or that may not all be on disk.
pub(super) struct Mend {
    /// What was there, to be kept beside the new one. Nothing, if there was no file.
    pub old: Option<Vec<u8>>,
    /// All of the new one.
    pub new: Vec<u8>,
    /// It has everything the old one had.
    pub whole: bool,
}

/// Has a copy of the song of its own, so whoever edits never has to wait for it.
pub(super) struct Writer<D> {
    pub disk: D,
    now: Start,
    /// Whoever wrote the history last may have been stopped before it was synced. It can be read, and still be lost.
    synced: bool,
    /// The last change done to the copy. Later than what's in the history if that couldn't be written.
    done: u64,
    /// The edition of the people that's certain to be on disk, if any is.
    people_saved: Option<u64>,
    /// The edition of the lines beside the history that's on disk, or that isn't to be written.
    beside_saved: u64,
    versions: Kept,
}

pub(super) fn history_starts(after: u64) -> Vec<u8> {
    let start = format!("{{\"dawai\":\"history\",\"version\":{VERSION},\"after\":{after}}}\n");
    start.into_bytes()
}

impl<D: Disk> Writer<D> {
    pub fn new(disk: D, start: Start) -> Writer<D> {
        Writer {
            disk,
            done: start.last,
            synced: false,
            people_saved: None,
            beside_saved: start.beside.edition(),
            versions: Kept::default(),
            now: start,
        }
    }

    /// Everything a new song has, in an empty folder. Its history starts after this change.
    pub fn make(disk: D, records: Records, after: u64, numbers: Numbers) -> io::Result<Writer<D>> {
        let whole = Whole {
            records,
            after,
            changes: vec![],
            given: numbers,
            people: People::default(),
            beside: Beside::default(),
        };
        Writer::make_whole(disk, whole, numbers)
    }

    /// The same, with its history and everything else. Lines beside that which only a newer dawai can read aren't written.
    pub fn make_whole(disk: D, whole: Whole, numbers: Numbers) -> io::Result<Writer<D>> {
        let (mut history, mut last) = (history_starts(whole.after), whole.after);
        for change in &whole.changes {
            put_change(&mut history, last, change);
            history.push(b'\n');
            last = change.number;
        }
        let start = Start {
            records: whole.records,
            last,
            in_song: last,
            history: history.len() as u64,
            mend: None,
            people: whole.people,
            people_unread: None,
            beside: whole.beside,
            beside_unread: None,
        };
        let mut writer = Writer::new(disk, start);
        writer.set_aside(numbers)?;
        writer.write_people()?;
        swap_in(&mut writer.disk, HISTORY, &history)?;
        writer.synced = true;
        let beside = &writer.now.beside;
        if !beside.is_empty() && !beside.is_left_alone() {
            let all = beside.written();
            swap_in(&mut writer.disk, BESIDE, all.as_bytes())?;
        }
        writer.saw(whole.changes.iter().map(|change| &**change));
        writer.write_song()?;
        Ok(writer)
    }

    /// This one was made of `old` before, and gets all that came since: `more` are the changes after its last. Once this returns, all of it
    /// is on disk, and `old` is as it was. Gives the versions that can't be read there, by their names. Any other error is this disk's.
    pub fn catches_up(
        &mut self,
        old: &mut Writer<impl Disk>,
        more: &[Arc<Change>],
        numbers: Numbers,
    ) -> io::Result<Vec<String>> {
        self.set_aside(numbers)?;
        self.set_people(old.people().clone());
        self.write_people()?;
        // Before the changes, as always: one of those can undo the opening of a version.
        self.set_beside(old.beside().clone());
        self.add(more)?;
        self.write_beside()?;
        self.find_versions()?;
        let left_out = self
            .versions
            .takes_over(&mut self.disk, &old.versions, &mut old.disk)?;
        self.follow_versions();
        self.write_song()?;
        Ok(left_out)
    }

    /// The same writer with its disk as another sort of thing.
    pub fn on<E>(self, disk: impl FnOnce(D) -> E) -> Writer<E> {
        Writer {
            disk: disk(self.disk),
            now: self.now,
            synced: self.synced,
            done: self.done,
            people_saved: self.people_saved,
            beside_saved: self.beside_saved,
            versions: self.versions,
        }
    }

    /// The song as it's being saved.
    pub fn records(&self) -> &Records {
        &self.now.records
    }

    pub fn last(&self) -> u64 {
        self.now.last
    }

    /// The last change that's certain to be on disk.
    pub fn saved(&self) -> u64 {
        match self.synced {
            true => self.now.last,
            false => 0,
        }
    }

    pub fn people(&self) -> &People {
        &self.now.people
    }

    /// The people as they are now. They're written when that's asked for.
    pub fn set_people(&mut self, people: People) {
        self.now.people = people;
    }

    /// The edition of the people that's on disk.
    pub fn people_saved(&self) -> u64 {
        self.people_saved.unwrap_or(0)
    }

    pub fn people_cant_wait(&self) -> bool {
        let urgent = |saved| self.now.people.is_urgent_after(saved);
        self.people_saved.is_none_or(urgent)
    }

    /// Whether anything about them isn't on disk yet, such as how far an agent has seen.
    pub fn people_are_behind(&self) -> bool {
        self.people_saved != Some(self.now.people.edition())
    }

    /// Writes them, unless they're on disk already.
    pub fn write_people(&mut self) -> io::Result<()> {
        if !self.people_are_behind() {
            return Ok(());
        }
        if let Some(old) = &self.now.people_unread {
            keep_beside(&mut self.disk, PEOPLE, old)?;
            self.now.people_unread = None;
        }
        let mut all = vec![];
        put_people(&mut all, &self.now.people);
        swap_in(&mut self.disk, PEOPLE, &all)?;
        self.people_saved = Some(self.now.people.edition());
        Ok(())
    }

    /// Removes every list of the people that couldn't be read and was kept beside, also one that's only half written. A
    /// person's old name can be in it.
    pub fn remove_unread_people(&mut self) -> io::Result<()> {
        for name in self.disk.names("")? {
            let its = name.strip_suffix(".new").unwrap_or(&name);
            let its = its.strip_prefix("people-unread-");
            let number = its.and_then(|its| its.strip_suffix(".json"));
            if number.is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())) {
                self.disk.remove(&name)?;
            }
        }
        self.disk.sync_names("")
    }

    pub fn beside(&self) -> &Beside {
        &self.now.beside
    }

    /// The lines beside the history as they are now. They're written when that's asked for.
    pub fn set_beside(&mut self, beside: Beside) {
        self.versions.knows_opened(&beside);
        self.now.beside = beside;
    }

    pub fn beside_saved(&self) -> u64 {
        self.beside_saved
    }

    pub fn beside_is_behind(&self) -> bool {
        self.beside_saved != self.now.beside.edition() || self.now.beside_unread.is_some()
    }

    /// Writes them, unless they're on disk already or the file is to be left alone. A song that never had any gets no file.
    pub fn write_beside(&mut self) -> io::Result<()> {
        if !self.beside_is_behind() {
            return Ok(());
        }
        if !self.now.beside.is_left_alone() {
            if let Some(old) = &self.now.beside_unread {
                keep_beside(&mut self.disk, BESIDE, old)?;
                self.now.beside_unread = None;
            }
            let all = self.now.beside.written();
            swap_in(&mut self.disk, BESIDE, all.as_bytes())?;
        }
        self.beside_saved = self.now.beside.edition();
        Ok(())
    }

    pub fn song_is_behind(&self) -> bool {
        self.now.in_song < self.now.last
    }

    pub fn set_aside(&mut self, numbers: Numbers) -> io::Result<()> {
        let Numbers { changes, ids } = numbers;
        let all = format!(
            "{{\"dawai\":\"numbers\",\"version\":{VERSION},\"changes\":{changes},\"ids\":{ids}}}\n"
        );
        swap_in(&mut self.disk, NUMBERS, all.as_bytes())
    }

    /// Puts right what was wrong when it was opened. Nothing else is written before that, but for numbers.
    pub fn mend(&mut self) -> io::Result<()> {
        if self.synced {
            return Ok(());
        }
        // What a crash left half written. It's no use, and takes room.
        for name in [SONG, HISTORY, NUMBERS, PEOPLE, BESIDE] {
            let _ = self.disk.remove(&half(name));
        }
        remove_half(&mut self.disk);
        let Some(mend) = &self.now.mend else {
            self.disk.sync(HISTORY)?;
            self.synced = true;
            return Ok(());
        };
        if let Some(old) = &mend.old {
            keep_beside(&mut self.disk, HISTORY, old)?;
        }
        match swap_in(&mut self.disk, HISTORY, &mend.new) {
            // There's no room for it twice. What's there is most likely fine, and more can still be added to it.
            Err(e) if mend.whole && is_full(&e) => {
                self.disk.sync(HISTORY)?;
            }
            done => {
                done?;
                self.now.history = mend.new.len() as u64;
            }
        }
        self.now.mend = None;
        self.synced = true;
        Ok(())
    }

    /// Adds these changes to the history: all of them, or if it fails, none that count. Ones it already has are
    /// passed over.
    pub fn add(&mut self, changes: &[Arc<Change>]) -> io::Result<()> {
        self.mend()?;
        let (mut more, mut last) = (vec![], self.now.last);
        for change in changes.iter().filter(|c| c.number > self.now.last) {
            if change.number > self.done {
                // Doing it here first is a last check that it can be done again when the song is opened.
                let did = self.now.records.apply_again(change.facts.clone());
                did.map_err(|refusal| {
                    let number = change.number;
                    io::Error::other(format!(
                        "change {number} doesn't fit what's saved: {refusal}"
                    ))
                })?;
                self.done = change.number;
                self.versions.changed(&self.now.records, &change.facts);
                self.versions.saw(change);
            }
            put_change(&mut more, last, change);
            more.push(b'\n');
            last = change.number;
        }
        if more.is_empty() {
            return Ok(());
        }
        self.disk.add(HISTORY, self.now.history, &more)?;
        self.disk.sync(HISTORY)?;
        self.now.history += more.len() as u64;
        self.now.last = last;
        Ok(())
    }

    /// Writes the whole song, with everything that's in the history.
    pub fn write_song(&mut self) -> io::Result<()> {
        self.mend()?;
        if self.done > self.now.last {
            let why = "the song has changes that aren't in the history yet";
            return Err(io::Error::other(why));
        }
        let last = self.now.last;
        swap_in(&mut self.disk, SONG, &written(&self.now.records, last))?;
        self.now.in_song = last;
        Ok(())
    }

    /// Looks which versions there are, if that hasn't been done.
    pub fn find_versions(&mut self) -> io::Result<()> {
        let now = &self.now;
        self.versions.find(&mut self.disk, &now.records, self.done)
    }

    /// Tells it every change that's in the history, before any other comes: one can have undone the opening of a version.
    pub fn saw<'a>(&mut self, changes: impl Iterator<Item = &'a Change>) {
        self.versions.knows_opened(&self.now.beside);
        changes.for_each(|change| self.versions.saw(change));
    }

    /// Once changes or lines have come: the song can be on another version.
    pub fn follow_versions(&mut self) {
        let records = &self.now.records;
        self.versions.follow(&mut self.disk, records, self.done);
    }

    pub fn read_version(&mut self, number: u64) -> Result<ReadVersion, CantVersion> {
        self.find_versions()?;
        let like = &self.now.records;
        self.versions.give(&mut self.disk, number, like)
    }

    pub fn versions(&self) -> Option<Versions> {
        self.versions.now()
    }

    /// Makes a version of the song with everything that's in the history.
    pub fn make_version(&mut self, new: &NewVersion) -> Result<MadeVersion, CantVersion> {
        self.mend()?;
        if self.done > self.now.last {
            let why = "the song has changes that aren't saved yet";
            return Err(CantVersion::Couldnt(why.into()));
        }
        let (records, last) = (&self.now.records, self.now.last);
        let song = || written(records, last);
        let disk = &mut self.disk;
        self.versions.make(disk, (records, last), song, new)
    }

    pub fn name_version(&mut self, number: u64, name: Option<String>) -> Result<(), CantVersion> {
        self.find_versions()?;
        self.versions.name(&mut self.disk, number, name)
    }
}

/// The song's own file, with every change up to `last`.
fn written(records: &Records, last: u64) -> Vec<u8> {
    let count = records.len();
    let start = format!(
        "{{\"dawai\":\"song\",\"version\":{VERSION},\"last\":{last},\"records\":{count}}}\n"
    );
    let mut all = start.into_bytes();
    for (id, record) in records.iter() {
        put_record(&mut all, id, record);
        all.push(b'\n');
    }
    all
}

/// Under the first name that's free, and only once.
fn keep_beside(disk: &mut impl Disk, name: &str, old: &[u8]) -> io::Result<()> {
    let (start, end) = name.split_once('.').unwrap_or((name, ""));
    for n in 1.. {
        let name = format!("{start}-unread-{n}.{end}");
        match disk.read(&name)? {
            Some(there) if there == old => return Ok(()),
            Some(_) => {}
            None => return swap_in(disk, &name, old),
        }
    }
    unreachable!("there's always a free name")
}

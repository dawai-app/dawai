//! Versions of a song: each is the whole song as it was at one change. Once it's made nothing in it changes but its name, and
//! none is ever removed. "Versions" in plan/song-format.md has the decisions.
//!
//! ```text
//! versions/3/song.jsonl     the song, as its own file has it
//! versions/3/version.json   {"dawai":"version","version":1,"change":412,"date":1798453200000,"who":"a7","called":"Moss",
//!                            "name":"Warmer bass","from":2,"bytes":51234,"sum":"9f86d0…"}
//! ```
//!
//! It's made in `versions/new`, and that folder gets its number once everything in it is on disk. So one that has a number is
//! whole, wherever a crash came. The recordings it names are on disk already: each is before the edit that uses it.
//!
//! Which one the song is on is told by the newest change that made or opened one, of those that the song has. A change that
//! opened one and is undone doesn't count. Which did is a line in `beside.jsonl`; without it, it's the one that was made last.
use super::beside::Beside;
use super::disk::{Disk, is_being_moved, swap_in};
use super::read::{read_song, read_start};
use super::samples::in_letters;
use super::text::{NotRead, Reader, as_text};
use super::{Because, SONG, VERSION, in_words, is_full};
use crate::value::Field;
use crate::{Change, Fact, Id, Record, Records, Who};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io;

pub(super) const VERSIONS: &str = "versions";
pub(super) const ABOUT: &str = "version.json";
/// What one is called until it's all there.
const HALF: &str = "versions/new";
/// A folder with a higher number isn't one of ours.
const HIGHEST: u64 = 1_000_000_000;
/// How long a version's name can be.
const LONGEST: usize = 80;

/// One of a song's versions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub number: u64,
    /// Nothing, if that can't be read.
    pub about: Option<About>,
    /// Why this dawai can't use it. Then it's left exactly as it is.
    pub cant: Option<CantUse>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    /// Without one it's called by its number.
    pub name: Option<String>,
    /// When it was made, in milliseconds since the start of 1970.
    pub date: i64,
    pub who: Who,
    /// What the agent was called that made it. Never there for a person: whoever changes their name may not want the old one
    /// passed on.
    pub called: Option<String>,
    /// The song's newest change in it.
    pub change: u64,
    /// The version that the song had grown from.
    pub from: Option<u64>,
    /// How long its song's file is, and the fingerprint of it.
    pub(super) bytes: u64,
    sum: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CantUse {
    Damaged,
    Newer,
}

/// All of a song's versions, as they are now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Versions {
    /// Newest first.
    pub all: Vec<Version>,
    pub on: Option<OnVersion>,
    /// Another number each time any of this is different, and never 0.
    pub edition: u64,
}

/// The version that the song was last the same as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnVersion {
    pub version: u64,
    /// Whether anything in the song is different from it now, but for the song's own name.
    pub changed: bool,
}

/// What a new one is to have beside the song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersion {
    /// From [`version_name`].
    pub name: Option<String>,
    pub date: i64,
    pub who: Who,
    /// What the agent is called that makes it, if it's one.
    pub called: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadeVersion {
    pub version: u64,
    /// Nothing had changed since this one, so no other was made.
    pub same: bool,
}

/// A version that was read, to be opened.
#[derive(Clone, Debug)]
pub struct ReadVersion {
    pub number: u64,
    pub name: Option<String>,
    /// The song in it.
    pub song: Records,
}

/// Why a version wasn't made or read, or didn't get its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CantVersion {
    /// There's none with this number.
    NotThere,
    Cant(CantUse),
    DiskFull,
    /// In words for a person, without a full stop.
    Couldnt(String),
}

impl From<&io::Error> for CantVersion {
    fn from(e: &io::Error) -> CantVersion {
        match is_full(e) {
            true => CantVersion::DiskFull,
            false => CantVersion::Couldnt(in_words(e).0),
        }
    }
}

impl From<io::Error> for CantVersion {
    fn from(e: io::Error) -> CantVersion {
        CantVersion::from(&e)
    }
}

/// What somebody typed, as a version's name. Nothing if it's empty: then it's called by its number.
pub fn version_name(typed: &str) -> Result<Option<String>, String> {
    let name = typed.trim();
    if name.chars().any(char::is_control) {
        return Err("A name is one line of plain text".into());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("A name has {LONGEST} characters at most"));
    }
    Ok((!name.is_empty()).then(|| name.into()))
}

/// What the thread that saves knows of them.
#[derive(Default)]
pub(super) struct Kept {
    /// They have been looked for.
    found: bool,
    all: BTreeMap<u64, Version>,
    on: Option<On>,
    /// The changes that opened one, each with which.
    opened: BTreeMap<u64, u64>,
    /// Of those, and of the changes that undid one or brought it back: what undid each last.
    undone: BTreeMap<u64, Option<u64>>,
}

struct On {
    number: u64,
    /// The song in it. Nothing if that can't be read, and then the song counts as changed.
    base: Option<Records>,
    /// The records that the song has otherwise now.
    differs: BTreeSet<Id>,
}

impl On {
    fn has_changed(&self) -> bool {
        self.base.is_none() || !self.differs.is_empty()
    }
}

/// Why the song in one couldn't be read.
enum Unread {
    Cant(CantUse),
    /// Another time it may be.
    Disk(io::Error),
}

pub(super) fn song_in(number: u64) -> String {
    format!("{VERSIONS}/{number}/{SONG}")
}

pub(super) fn about_in(number: u64) -> String {
    format!("{VERSIONS}/{number}/{ABOUT}")
}

/// The numbers of those among these names.
pub(super) fn numbers(names: &[String]) -> impl Iterator<Item = u64> + '_ {
    names.iter().filter_map(|name| {
        let number: u64 = name.parse().ok()?;
        let is_ours = (1..=HIGHEST).contains(&number) && number.to_string() == *name;
        is_ours.then_some(number)
    })
}

/// Whether this record is the same in both. What the song is called doesn't count.
fn is_alike(id: Id, one: Option<&Record>, other: Option<&Record>) -> bool {
    if id != Id::SONG {
        return one == other;
    }
    let without_name = |record: Option<&Record>| {
        let mut record = record.cloned().unwrap_or_default();
        record.put(Field::own("name"), None);
        record
    };
    without_name(one) == without_name(other)
}

fn differing(one: &Records, other: &Records) -> BTreeSet<Id> {
    let ids = one.iter().chain(other.iter()).map(|(id, _)| id);
    ids.filter(|id| !is_alike(*id, one.get(*id), other.get(*id)))
        .collect()
}

impl About {
    fn written(&self) -> Vec<u8> {
        let text = |text: &str| Json::from(text).to_string();
        let mut all = format!(
            "{{\"dawai\":\"version\",\"version\":{VERSION},\"change\":{},\"date\":{},\"who\":{}",
            self.change,
            self.date,
            text(self.who.id())
        );
        for (field, value) in [("called", &self.called), ("name", &self.name)] {
            if let Some(value) = value {
                all += &format!(",\"{field}\":{}", text(value));
            }
        }
        if let Some(from) = self.from {
            all += &format!(",\"from\":{from}");
        }
        let (bytes, sum) = (self.bytes, &self.sum);
        all += &format!(",\"bytes\":{bytes},\"sum\":{}}}\n", text(sum));
        all.into_bytes()
    }

    pub(super) fn read(all: &[u8]) -> Result<About, NotRead> {
        let mut line = read_start(all, "version")?;
        let who = Who::new(&line.text("who")?);
        let called = line.may_have("called").map(as_text).transpose()?;
        let from = line.may_have("from").map(|from| {
            let number = from.as_u64();
            number.ok_or_else(|| format!("\"from\" can't be {from}"))
        });
        let read = About {
            change: line.number("change")?,
            date: line.whole("date")?,
            called: called.filter(|_| who.is_agent()),
            who,
            name: line.may_have("name").map(as_text).transpose()?,
            from: from.transpose()?,
            bytes: line.number("bytes")?,
            sum: line.text("sum")?,
        };
        line.is_done()?;
        Ok(read)
    }
}

/// What can be told of one without reading its song. An error only if that can't be said just now.
fn look_at(disk: &mut impl Disk, number: u64) -> io::Result<Version> {
    let about = known(disk.read(&about_in(number)))?;
    let mut cant = None;
    let one = Version::looked_at(number, about.as_deref(), || {
        let bytes = known(disk.size(&song_in(number)));
        bytes.unwrap_or_else(|e| {
            cant = Some(e);
            None
        })
    });
    cant.map_or(Ok(one), Err)
}

/// A file that can't be read is as good as none, unless the song is just being moved.
fn known<T>(read: io::Result<Option<T>>) -> io::Result<Option<T>> {
    match read {
        Err(e) if is_being_moved(&e) => Err(e),
        read => Ok(read.ok().flatten()),
    }
}

impl Version {
    /// `about`: what its own file says, if that can be read. `bytes`: how long its song's file is, if there's one.
    pub(super) fn looked_at(
        number: u64,
        about: Option<&[u8]>,
        bytes: impl FnOnce() -> Option<u64>,
    ) -> Version {
        let (about, cant) = match about.map(About::read) {
            Some(Ok(about)) => {
                let is_there = bytes() == Some(about.bytes);
                (Some(about), (!is_there).then_some(CantUse::Damaged))
            }
            Some(Err(NotRead::Newer(_))) => (None, Some(CantUse::Newer)),
            Some(Err(NotRead::Damaged(_))) | None => (None, Some(CantUse::Damaged)),
        };
        Version {
            number,
            about,
            cant,
        }
    }
}

/// The song in one, if it's just as it was written. `like`: a song with the same devices.
fn read_whole(
    disk: &mut impl Disk,
    number: u64,
    about: &About,
    like: &Records,
) -> Result<Records, Unread> {
    let damaged = || Unread::Cant(CantUse::Damaged);
    let all = disk.read(&song_in(number)).map_err(Unread::Disk)?;
    let all = all.ok_or_else(damaged)?;
    if in_letters(Sha256::new_with_prefix(&all)) != about.sum {
        return Err(damaged());
    }
    let nodes = like.nodes().clone();
    match read_song(&Reader::new(&nodes), nodes.clone(), &all) {
        Ok((records, change)) if change == about.change => Ok(records),
        Err(why) if why.because == Because::Newer => Err(Unread::Cant(CantUse::Newer)),
        _ => Err(damaged()),
    }
}

/// Puts a whole one under its number. After an error it isn't there.
fn put(disk: &mut impl Disk, number: u64, song: &[u8], about: &About) -> io::Result<()> {
    disk.make_folder(VERSIONS)?;
    disk.sync_names("")?;
    disk.make_folder(HALF)?;
    for (name, all) in [(SONG, song), (ABOUT, &about.written()[..])] {
        let name = format!("{HALF}/{name}");
        disk.write(&name, all)?;
        disk.sync(&name)?;
    }
    disk.sync_names(HALF)?;
    disk.rename(HALF, &format!("{VERSIONS}/{number}"))
}

/// What a crash or a full disk left of one that was being made. It's no use, and takes room.
pub(super) fn remove_half(disk: &mut impl Disk) {
    for name in [SONG, ABOUT] {
        let _ = disk.remove(&format!("{HALF}/{name}"));
    }
}

/// Copies what's in one into another song, as it is, also if it's damaged or a newer dawai's. Gives its song's file, or nothing if it
/// can't be read. Any error is from writing.
pub(super) fn copy(
    from: &mut impl Disk,
    to: &mut impl Disk,
    number: u64,
) -> io::Result<Option<Vec<u8>>> {
    let folder = format!("{VERSIONS}/{number}");
    let Ok(names) = from.names(&folder) else {
        return Ok(None);
    };
    let mut files = vec![];
    for name in names {
        // What's called that is only half written.
        if name.ends_with(".new") {
            continue;
        }
        match from.read(&format!("{folder}/{name}")) {
            Ok(Some(all)) => files.push((name, all)),
            Ok(None) => {}
            Err(_) if name != SONG && name != ABOUT => {}
            Err(_) => return Ok(None),
        }
    }
    if files.is_empty() {
        return Ok(None);
    }
    to.make_folder(VERSIONS)?;
    to.sync_names("")?;
    to.make_folder(&folder)?;
    for (name, all) in &files {
        let name = format!("{folder}/{name}");
        to.write(&name, all)?;
        to.sync(&name)?;
    }
    to.sync_names(&folder)?;
    to.sync_names(VERSIONS)?;
    let song = files.into_iter().find(|(name, _)| name == SONG);
    Ok(Some(song.map(|(_, all)| all).unwrap_or_default()))
}

/// The numbers of those that this song has.
pub(super) fn all_numbers(disk: &mut impl Disk) -> io::Result<Vec<u64>> {
    Ok(numbers(&disk.names(VERSIONS)?).collect())
}

impl Version {
    /// What a person knows it by.
    pub fn called(&self) -> String {
        let name = self.about.as_ref().and_then(|about| about.name.clone());
        name.unwrap_or_else(|| format!("Version {}", self.number))
    }
}

impl Kept {
    /// Has every version of the song that this one was copied from, also those that were made or renamed since. Gives the names of the
    /// ones that can't be read there.
    pub fn takes_over(
        &mut self,
        disk: &mut impl Disk,
        others: &Kept,
        from: &mut impl Disk,
    ) -> io::Result<Vec<String>> {
        let mut left_out = vec![];
        for (number, version) in &others.all {
            let has = self.all.get(number);
            // Whether it's damaged can have been found out since.
            if has.is_some_and(|has| has.about == version.about) {
                continue;
            }
            match copy(from, disk, *number)? {
                Some(_) => {
                    self.all.insert(*number, look_at(disk, *number)?);
                }
                None if has.is_none() => left_out.push(version.called()),
                // It's there by the name it had.
                None => {}
            }
        }
        Ok(left_out)
    }

    /// Looks for them, if that hasn't been done. `records` is the song with every change up to `last`.
    pub fn find(&mut self, disk: &mut impl Disk, records: &Records, last: u64) -> io::Result<()> {
        if self.found {
            return Ok(());
        }
        let names = disk.names(VERSIONS)?;
        let all = numbers(&names).map(|n| look_at(disk, n).map(|one| (n, one)));
        self.all = all.collect::<io::Result<_>>()?;
        self.found = true;
        self.follow(disk, records, last);
        Ok(())
    }

    /// These are all the lines beside the history.
    pub fn knows_opened(&mut self, beside: &Beside) {
        for (change, version) in beside.opened_versions() {
            self.opened.insert(change, version);
            self.undone.entry(change).or_default();
        }
    }

    /// The song has this change, which comes after all that this was told of before.
    pub fn saw(&mut self, change: &Change) {
        for undone in &change.undoes {
            if let Some(by) = self.undone.get_mut(undone) {
                *by = Some(change.number);
                self.undone.insert(change.number, None);
            }
        }
    }

    /// Whether this change isn't undone: nothing has undone it, or that was undone itself.
    fn stands(&self, mut change: u64) -> bool {
        let mut stands = true;
        while let Some(Some(by)) = self.undone.get(&change) {
            (change, stands) = (*by, !stands);
        }
        stands
    }

    /// Goes over to the version that the song is on now, if that's another one. `records` is the song up to `last`.
    pub fn follow(&mut self, disk: &mut impl Disk, records: &Records, last: u64) {
        if !self.found {
            return;
        }
        let made = self.all.values().filter_map(|version| {
            let about = version.about.as_ref()?;
            Some((about.change, true, version.number))
        });
        let opened = self
            .opened
            .iter()
            .filter(|(change, version)| self.all.contains_key(*version) && self.stands(**change));
        let opened = opened.map(|(change, version)| (*change, false, *version));
        let newest = made.chain(opened).filter(|one| one.0 <= last).max();
        let Some((change, is_made, number)) = newest else {
            self.on = None;
            return;
        };
        if self.on.as_ref().is_some_and(|on| on.number == number) {
            return; // what's different from it has been kept up
        }
        // One that was just made is the song as it is. What was opened can have been changed in the same moment.
        let base = match is_made && change == last {
            true => Some(records.clone()),
            false => self.read(disk, number, records).ok(),
        };
        let differs = base.as_ref().map(|base| differing(base, records));
        self.on = Some(On {
            number,
            base,
            differs: differs.unwrap_or_default(),
        });
    }

    /// The song in one of them, to be opened. `like` is the song as it is.
    pub fn give(
        &mut self,
        disk: &mut impl Disk,
        number: u64,
        like: &Records,
    ) -> Result<ReadVersion, CantVersion> {
        let version = self.all.get(&number).ok_or(CantVersion::NotThere)?;
        if version.cant == Some(CantUse::Newer) {
            return Err(CantVersion::Cant(CantUse::Newer));
        }
        let name = version.about.as_ref().and_then(|about| about.name.clone());
        match self.read(disk, number, like) {
            Ok(song) => Ok(ReadVersion { number, name, song }),
            Err(Unread::Cant(why)) => Err(CantVersion::Cant(why)),
            Err(Unread::Disk(e)) => Err(e.into()),
        }
    }

    /// The song in one of them. If it can't be used after all, the list says so from here on.
    fn read(
        &mut self,
        disk: &mut impl Disk,
        number: u64,
        like: &Records,
    ) -> Result<Records, Unread> {
        let about = self.all.get(&number).and_then(|one| one.about.as_ref());
        let read = match about {
            Some(about) => read_whole(disk, number, about, like),
            None => Err(Unread::Cant(CantUse::Damaged)),
        };
        if let (Err(Unread::Cant(why)), Some(version)) = (&read, self.all.get_mut(&number)) {
            version.cant = Some(*why);
        }
        read
    }

    /// These facts were done to the song, and now it's this.
    pub fn changed(&mut self, records: &Records, facts: &[Fact]) {
        let Some(On {
            base: Some(base),
            differs,
            ..
        }) = &mut self.on
        else {
            return;
        };
        for id in facts.iter().map(Fact::id) {
            match is_alike(id, base.get(id), records.get(id)) {
                true => differs.remove(&id),
                false => differs.insert(id),
            };
        }
    }

    /// Makes one of the song, which has every change up to `last`, unless the one it's on is the same. `written` is its file.
    pub fn make(
        &mut self,
        disk: &mut impl Disk,
        (records, last): (&Records, u64),
        written: impl FnOnce() -> Vec<u8>,
        new: &NewVersion,
    ) -> Result<MadeVersion, CantVersion> {
        self.find(disk, records, last)?;
        let on = self.on.as_ref().map(|on| (on.number, on.has_changed()));
        if let Some((version, false)) = on {
            // Nobody is told that one has it before it's certain that it does.
            match self.read(disk, version, records) {
                Ok(base) if differing(&base, records).is_empty() => {
                    disk.sync_names(VERSIONS)?;
                    return Ok(MadeVersion {
                        version,
                        same: true,
                    });
                }
                Ok(_) | Err(Unread::Cant(_)) => {}
                Err(Unread::Disk(e)) => return Err(e.into()),
            }
        }
        // Also one that somebody has put there since.
        let there = disk.names(VERSIONS)?;
        let highest = numbers(&there).chain(self.all.keys().copied()).max();
        let number = highest.unwrap_or(0) + 1;
        if number > HIGHEST {
            let why = "the numbers for versions have run out";
            return Err(CantVersion::Couldnt(why.into()));
        }
        let song = written();
        let about = About {
            name: new.name.clone(),
            date: new.date,
            who: new.who.clone(),
            called: new.called.clone().filter(|_| new.who.is_agent()),
            change: last,
            from: on.map(|(number, _)| number),
            bytes: song.len() as u64,
            sum: in_letters(Sha256::new_with_prefix(&song)),
        };
        if let Err(e) = put(disk, number, &song, &about) {
            remove_half(disk);
            return Err(e.into());
        }
        // It's there, also if the next step fails: then nobody is told that it's safe, and asking again makes sure.
        let version = Version {
            number,
            about: Some(about),
            cant: None,
        };
        self.all.insert(number, version);
        self.on = Some(On {
            number,
            base: Some(records.clone()),
            differs: BTreeSet::new(),
        });
        disk.sync_names(VERSIONS)?;
        Ok(MadeVersion {
            version: number,
            same: false,
        })
    }

    /// Gives one another name, or none.
    pub fn name(
        &mut self,
        disk: &mut impl Disk,
        number: u64,
        name: Option<String>,
    ) -> Result<(), CantVersion> {
        let version = self.all.get_mut(&number).ok_or(CantVersion::NotThere)?;
        if let Some(cant) = version.cant {
            return Err(CantVersion::Cant(cant));
        }
        let about = version.about.as_ref().ok_or(CantVersion::NotThere)?;
        let about = About {
            name,
            ..about.clone()
        };
        let named = swap_in(disk, &about_in(number), &about.written());
        // If it failed at the very end, it has the new one all the same.
        if let Ok(now) = look_at(disk, number)
            && now.about.is_some()
        {
            *version = now;
        }
        Ok(named?)
    }

    /// As they are now, with no edition yet. Nothing until they have been found.
    pub fn now(&self) -> Option<Versions> {
        self.found.then(|| Versions {
            all: self.all.values().rev().cloned().collect(),
            on: self.on.as_ref().map(|on| OnVersion {
                version: on.number,
                changed: on.has_changed(),
            }),
            edition: 0,
        })
    }
}

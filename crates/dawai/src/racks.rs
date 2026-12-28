//! The racks that are kept for every song, in dawai's own folder: `racks/<number>/rack.jsonl`, with the recordings beside it in
//! `samples/`. "A saved rack" in plan/song-format.md has the file, and plan/core.md what a crash or a full disk can leave.
//!
//! **The song's thread only makes a [`RackToSave`],** and it may ask for the [`list`](Racks::list). All the rest waits for the
//! disk, so it's for other threads.
//!
//! Nothing here writes over a rack. A new one is made whole in `racks/.new` and then gets its number in one go. One that's
//! removed moves to `racks/removed`, which is emptied when dawai next starts. No link is followed on the way to what's written
//! or deleted, and every name there is one of ours: a word from here, a number, or a fingerprint.
use crate::bring_in::{fills_the_disk, reason};
use crate::folder::Folder;
use crate::kept::Kept;
use serde_json::Value;
use song::saving::text::NotRead;
use song::saving::{Found, Samples, SavedRack, is_a_recording};
use song::{Id, Kind, Nodes, Records, Refusal, StayedBehind, numbered, plain_name};
use std::collections::BTreeMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

mod for_agents;
mod for_windows;

const RACKS: &str = "racks";
/// In each rack's own folder.
const RACK: &str = "rack.jsonl";
const SAMPLES: &str = "samples";
/// One that's being saved. What's in it after a crash is only half of one.
const NEW: &str = ".new";
const REMOVED: &str = "removed";
/// The highest number there has been, once the rack that had it is gone for good.
const LAST: &str = "last-number";

const GONE: &str = "this rack isn't there any more";
const NOT_BACK: &str = "this rack can't be brought back any more";

/// The most recordings one rack takes along.
const MOST: usize = 64;
/// A window counts exactly up to here. A folder with a higher number isn't ours.
const HIGHEST: u64 = 1 << 53;

pub(crate) use for_agents::says;
pub(crate) use for_windows::Comes;

/// All of them. A clone is the same ones. Only for as long as dawai has its folder.
#[derive(Clone)]
pub struct Racks(Arc<All>);

struct All {
    at: PathBuf,
    nodes: Arc<Nodes>,
    /// How many bytes a disk can still take, if that can be found out.
    free: fn(&Path) -> Option<u64>,
    /// Whoever reads or writes there has this until it's done. Never the song's thread.
    disk: Mutex<Disk>,
    /// Only for a moment, and never while waiting for the disk.
    list: Mutex<List>,
}

#[derive(Default)]
struct Disk {
    /// What's there has been read.
    is_read: bool,
    /// The highest number that was ever given.
    last: u64,
}

#[derive(Default)]
struct List {
    /// Nothing until it's been read, and then whether it could be.
    went: Option<Result<(), String>>,
    here: BTreeMap<u64, Saved>,
    /// Those that can be brought back.
    removed: BTreeMap<u64, Saved>,
    /// Goes up with every change to the two above.
    changes: u64,
}

/// One that's in the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    /// Its own for good.
    pub number: u64,
    /// Empty if it's damaged so that nobody can tell.
    pub name: String,
    /// What the agent was called that saved it, if it's one.
    pub by: Option<String>,
    pub rack: Result<Arc<SavedRack>, Wrong>,
    /// What windows are told of it.
    row: Arc<link::SavedRow>,
}

/// Why one can't be used. Its files stay as they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// From a newer dawai.
    Newer(String),
    Damaged(String),
}

/// A rack as it was when someone asked to save it.
pub struct RackToSave {
    rack: SavedRack,
    without: Vec<StayedBehind>,
    /// The recordings of its song. Nothing, if that's kept nowhere.
    samples: Option<Samples>,
}

impl RackToSave {
    /// Quick, so also for the song's thread: it looks at what's in this rack, and at no file.
    pub(crate) fn new(
        records: &Records,
        samples: Option<Samples>,
        rack: Id,
        by: Option<&str>,
    ) -> Result<RackToSave, Refusal> {
        let (rack, without) = SavedRack::of(records, rack, by)?;
        Ok(RackToSave {
            rack,
            without,
            samples,
        })
    }
}

/// What came of saving one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IsSaved {
    pub number: u64,
    /// The name it got.
    pub name: String,
    /// The one that has the name it would have had.
    pub beside: Option<u64>,
    /// What it was connected to in its song, and is saved without.
    pub without: Vec<StayedBehind>,
}

/// Why one isn't saved. Nothing is left of it then.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotSaved {
    /// A recording that isn't in its song's folder, by the name of its sample.
    Missing(String),
    /// The same for one that isn't what it was.
    Changed(String),
    /// So many recordings are too many.
    TooMany(usize),
    /// With its recordings the disk would be almost full.
    NoRoom,
    /// Anything else, mostly in the Mac's own words, and never with a path in them.
    Couldnt(String),
}

impl fmt::Display for NotSaved {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NotSaved::Missing(name) => write!(f, "its sample {name} is missing"),
            NotSaved::Changed(name) => {
                write!(f, "the file of its sample {name} is damaged or another one")
            }
            NotSaved::TooMany(many) => {
                write!(f, "it has {many} samples, and {MOST} is the most")
            }
            NotSaved::NoRoom => write!(f, "the disk would be almost full"),
            NotSaved::Couldnt(why) => write!(f, "{why}"),
        }
    }
}

impl Racks {
    /// Reads what's there, on a thread of its own, and empties the folder of removed ones. `is_read` is called there once the list
    /// is there, or why it isn't.
    pub fn start(
        folder: &Folder,
        is_read: impl FnOnce() + Send + 'static,
    ) -> Result<Racks, String> {
        let racks = Racks::new(folder, mac::free_on_disk);
        let reads = racks.clone();
        let thread = thread::Builder::new().name("racks".into());
        // If it can't, the list says so, and whoever saves one tries again.
        let thread = thread.spawn(move || {
            drop(reads.0.disk());
            is_read();
        });
        thread.map_err(|e| format!("it couldn't start the thread for saved racks: {e}"))?;
        Ok(racks)
    }

    fn new(folder: &Folder, free: fn(&Path) -> Option<u64>) -> Racks {
        Racks(Arc::new(All {
            at: folder.at(RACKS),
            nodes: translator::nodes(),
            free,
            disk: Mutex::default(),
            list: Mutex::default(),
        }))
    }

    /// Those there are, in the order they were saved, or why nobody can tell. Nothing until that's been read. It never waits
    /// for the disk.
    pub fn list(&self) -> Option<Result<Vec<Saved>, String>> {
        let list = self.0.list();
        let went = list.went.clone()?;
        Some(went.map(|()| list.here.values().cloned().collect()))
    }

    /// Saves one beside the others. It's on disk when this returns, whole and with its recordings, or nothing of it is.
    pub fn save(&self, asked: RackToSave) -> Result<IsSaved, NotSaved> {
        let RackToSave {
            mut rack,
            without,
            samples,
        } = asked;
        let couldnt = |e| NotSaved::Couldnt(told(e));
        let recordings = recordings(&rack, samples.as_ref())?;
        let mut disk = self.0.disk().map_err(NotSaved::Couldnt)?;
        if !recordings.is_empty() {
            let size = |path: &PathBuf| fs::metadata(path).map(|file| file.len());
            let bytes: io::Result<u64> = recordings.iter().map(size).sum();
            let above = self.0.at.parent().unwrap_or(&self.0.at);
            if fills_the_disk(bytes.map_err(couldnt)?, (self.0.free)(above)) {
                return Err(NotSaved::NoRoom);
            }
        }
        let (name, beside) = self.0.list().free_name(&rack.name);
        rack.name = name;
        let text = rack.written();
        let mut number = disk.last + 1;
        while fs::symlink_metadata(self.0.folder(number)).is_ok() {
            number += 1;
        }
        // As it will be read when dawai next starts.
        let saved = self.0.read(number, Ok(text.clone()));
        if let Err(Wrong::Newer(why) | Wrong::Damaged(why)) = saved.rack {
            return Err(NotSaved::Couldnt(why));
        }
        self.0.make(number, &text, &recordings).map_err(couldnt)?;
        disk.last = number;
        let name = saved.name.clone();
        let mut list = self.0.list();
        list.here.insert(number, saved);
        list.changes += 1;
        Ok(IsSaved {
            number,
            name,
            beside,
            without,
        })
    }

    /// Takes one out of the list, whatever is wrong with it. It can be [brought back](Self::bring_back) until dawai stops.
    pub fn remove(&self, number: u64) -> Result<(), String> {
        let _disk = self.0.disk()?;
        if !self.0.list().here.contains_key(&number) {
            return Err(GONE.into());
        }
        let removed = self.0.at.join(REMOVED);
        make_folder(&removed).map_err(told)?;
        moves(&self.0.folder(number), &removed.join(number.to_string())).map_err(told)?;
        let mut list = self.0.list();
        let saved = list.here.remove(&number);
        list.removed.extend(saved.map(|saved| (number, saved)));
        list.changes += 1;
        Ok(())
    }

    /// Puts one back that was removed since dawai started, just as it was. Another one can have its name by now.
    pub fn bring_back(&self, number: u64) -> Result<(), String> {
        let _disk = self.0.disk()?;
        if !self.0.list().removed.contains_key(&number) {
            return Err(NOT_BACK.into());
        }
        let from = self.0.at.join(REMOVED).join(number.to_string());
        moves(&from, &self.0.folder(number)).map_err(told)?;
        let mut list = self.0.list();
        let saved = list.removed.remove(&number);
        list.here.extend(saved.map(|saved| (number, saved)));
        list.changes += 1;
        Ok(())
    }
}

impl List {
    /// The name that a new one gets, and the first that has the one it asked for. Any name that's shown counts.
    fn free_name(&self, asked: &str) -> (String, Option<u64>) {
        let has = |name: &str| {
            let name = plain_name(name);
            let mut here = self.here.values();
            let has = here.find(|saved| plain_name(&saved.name) == name);
            has.map(|saved| saved.number)
        };
        let free = numbered(asked).find(|name| has(name).is_none());
        (free.expect("the numbers never run out"), has(asked))
    }
}

impl All {
    fn list(&self) -> MutexGuard<'_, List> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn folder(&self, number: u64) -> PathBuf {
        self.at.join(number.to_string())
    }

    /// Waits until nobody else is at the disk. Whoever is first reads what's there.
    fn disk(&self) -> Result<MutexGuard<'_, Disk>, String> {
        let mut disk = self.disk.lock().unwrap_or_else(PoisonError::into_inner);
        if !disk.is_read {
            let went = self.read_all(&mut disk).map_err(told);
            disk.is_read = went.is_ok();
            let mut list = self.list();
            list.went = Some(went.clone());
            list.changes += 1;
            drop(list);
            went?;
            // Not before this, so that nobody waits for it to see the list.
            self.empty(disk.last);
        }
        Ok(disk)
    }

    fn read_all(&self, disk: &mut Disk) -> io::Result<()> {
        if !is_folder(&self.at)? {
            return Ok(());
        }
        let here = numbers_in(&self.at)?;
        let rows = here.iter().map(|number| {
            let text = read_text(&self.folder(*number)).map_err(told);
            (*number, self.read(*number, text))
        });
        let rows = rows.collect();
        self.list().here = rows;
        let highest = here.into_iter().max().unwrap_or(0);
        disk.last = highest.max(self.noted()).max(self.highest_removed());
        Ok(())
    }

    /// The highest that was noted down. If that can't be read, those that are there say enough.
    fn noted(&self) -> u64 {
        let noted = Kept::new(self.at.clone(), LAST).read().ok().flatten();
        let noted = noted.and_then(|text| String::from_utf8(text).ok()?.trim().parse().ok());
        noted.filter(|last| *last <= HIGHEST).unwrap_or(0)
    }

    fn highest_removed(&self) -> u64 {
        let removed = self.at.join(REMOVED);
        // Not through a link.
        let is_ours = is_folder(&removed).unwrap_or(false);
        let numbers = is_ours.then(|| numbers_in(&removed).ok()).flatten();
        numbers.into_iter().flatten().max().unwrap_or(0)
    }

    /// Deletes what was removed before, and half a rack that a crash left. What can't be deleted now goes the next time.
    fn empty(&self, last: u64) {
        // It's only here once `racks` was read, and that's never a link.
        let _ = delete(&self.at.join(NEW));
        // Once it's gone nothing else says that its number was used.
        let is_noted = self.highest_removed() <= self.noted()
            || Kept::new(self.at.clone(), LAST)
                .write(&format!("{last}\n"))
                .is_ok();
        if is_noted {
            let _ = delete(&self.at.join(REMOVED));
        }
    }

    /// `text`: what its file says, or why that can't be read.
    fn read(&self, number: u64, text: Result<String, String>) -> Saved {
        let rack = match &text {
            Ok(text) => self.read_rack(text),
            Err(why) => Err(Wrong::Damaged(why.clone())),
        };
        let (name, by) = match &rack {
            Ok(rack) => (rack.name.clone(), rack.by.clone()),
            // Its first line may still say.
            Err(_) => {
                let first = text.as_ref().ok().and_then(|text| text.lines().next());
                let first = first.and_then(|line| serde_json::from_str::<Value>(line).ok());
                let says = |what| Some(first.as_ref()?[what].as_str()?.to_string());
                (says("name").unwrap_or_default(), says("by"))
            }
        };
        let row = for_windows::row(number, &name, by.as_deref(), &rack, &self.nodes);
        Saved {
            number,
            name,
            by,
            rack,
            row,
        }
    }

    fn read_rack(&self, text: &str) -> Result<Arc<SavedRack>, Wrong> {
        let rack = SavedRack::read(text, &self.nodes).map_err(|not| match not {
            NotRead::Newer(why) => Wrong::Newer(why),
            NotRead::Damaged(why) => Wrong::Damaged(why),
        })?;
        let wrong = files(&rack).find(|(file, _)| !is_a_recording(file));
        if let Some((_, name)) = wrong {
            let why = format!("the file of its sample {name} isn't called by a fingerprint");
            return Err(Wrong::Damaged(why));
        }
        Ok(Arc::new(rack))
    }

    /// Puts all of it in a folder beside the others, on disk, and only then gives that its number.
    fn make(&self, number: u64, text: &str, recordings: &[PathBuf]) -> io::Result<()> {
        make_folder(&self.at)?;
        let new = self.at.join(NEW);
        delete(&new)?;
        let made = fill(&new, text, recordings);
        let made = made.and_then(|()| moves(&new, &self.folder(number)));
        if made.is_err() {
            // It takes room, and the song may need that.
            let _ = delete(&new);
        }
        made
    }
}

fn fill(new: &Path, text: &str, recordings: &[PathBuf]) -> io::Result<()> {
    fs::create_dir(new)?;
    if !recordings.is_empty() {
        let samples = new.join(SAMPLES);
        fs::create_dir(&samples)?;
        for from in recordings {
            let to = samples.join(from.file_name().unwrap_or_default());
            // On a Mac's own disk it takes no room, however long it is.
            fs::copy(from, &to)?;
            // Only for reading: one that nobody may write in is copied like that.
            File::open(&to)?.sync_all()?;
        }
        sync_names(&samples)?;
    }
    let mut file = File::create_new(new.join(RACK))?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    sync_names(new)
}

/// What each of its samples has in `file`, and what it's called.
fn files(rack: &SavedRack) -> impl Iterator<Item = (&str, &str)> {
    let samples = rack.records().iter();
    let samples = samples.filter(|(id, _)| id.kind() == Kind::Sample);
    samples.filter_map(|(_, sample)| {
        let name = sample.get("name").and_then(|name| name.text());
        Some((sample.get("file")?.text()?, name.unwrap_or("Untitled")))
    })
}

/// Where the recordings of this rack are in its song, each once. Every one is read through, to see that it's what it was.
fn recordings(rack: &SavedRack, samples: Option<&Samples>) -> Result<Vec<PathBuf>, NotSaved> {
    let files: BTreeMap<&str, &str> = files(rack).collect();
    if files.len() > MOST {
        return Err(NotSaved::TooMany(files.len()));
    }
    // All of them, before anything is read.
    if let Some((_, name)) = files.iter().find(|(file, _)| !is_a_recording(file)) {
        return Err(NotSaved::Missing(name.to_string()));
    }
    let find = |(file, name): (&str, &str)| {
        let found = samples.map_or(Ok(Found::Missing), |samples| samples.find(file));
        match found.map_err(|e| NotSaved::Couldnt(told(e)))? {
            Found::At(path) => Ok(path),
            Found::Missing => Err(NotSaved::Missing(name.into())),
            Found::Changed => Err(NotSaved::Changed(name.into())),
        }
    };
    files.into_iter().map(find).collect()
}

fn read_text(folder: &Path) -> io::Result<String> {
    let file = folder.join(RACK);
    // A pipe would never answer, and a link leads somewhere else.
    if !is_folder(folder)? || !fs::symlink_metadata(&file)?.is_file() {
        return Err(ErrorKind::InvalidData.into());
    }
    fs::read_to_string(file)
}

/// The folders, and whatever else is called by a number of ours.
fn numbers_in(folder: &Path) -> io::Result<Vec<u64>> {
    let mut all = vec![];
    for one in fs::read_dir(folder)? {
        let name = one?.file_name();
        let number = name.to_str().and_then(|name| name.parse::<u64>().ok());
        let number = number.filter(|number| (1..=HIGHEST).contains(number));
        all.extend(number.filter(|number| *name == *number.to_string()));
    }
    Ok(all)
}

/// Whether it's there. Anything but a folder is refused, also a link to one.
fn is_folder(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(there) if there.is_dir() => Ok(true),
        Ok(_) => Err(ErrorKind::NotADirectory.into()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// The folder it's in is there.
fn make_folder(path: &Path) -> io::Result<()> {
    if is_folder(path)? {
        return Ok(());
    }
    fs::create_dir(path)?;
    path.parent().map_or(Ok(()), sync_names)
}

/// All that's in it goes, and of a link only the link itself.
fn delete(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// In one go. Never over something that's there.
fn moves(from: &Path, to: &Path) -> io::Result<()> {
    if fs::symlink_metadata(to).is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)?;
    // It has moved, so if only this fails it isn't said to have failed.
    for folder in [to.parent(), from.parent()].into_iter().flatten() {
        let _ = sync_names(folder);
    }
    Ok(())
}

/// When this returns, what's in the folder is still called that after a crash.
fn sync_names(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

fn told(e: io::Error) -> String {
    reason(&e)
}

#[cfg(test)]
mod tests;

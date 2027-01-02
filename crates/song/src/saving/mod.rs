//! Keeping a song in a folder, and opening it again exactly as it was, with everything that can be undone. "Saving" in
//! plan/song-format.md has the decisions.
//!
//! - [`make`] and [`make_from`] start a song in a new folder, and [`open`] opens one. Each gives the [`Song`] and its [`Saver`].
//!   [`copy`] makes one of a song that's open, with its recordings.
//! - [`Saver::save`] hands over what's new. It never waits: a thread of its own does the writing, with a copy of the
//!   song of its own.
//! - `write` is the order things are written in, and `read` makes a song of what a crash can leave.
//! - [`Samples`] has its recordings, which come in and are looked up on other threads than the song's.
//! - [`Sound`] is one that comes with dawai, in a file of its own.
//! - [`Agreed`] is what its folder was called when that was the song's own name, and [`move_folder`] renames a folder.
//! - [`Half`] is a new song that the open one goes on in, by [`Saver::goes_on_in`]: "Save as".
//! - [`Place`] is where an open song's folder is, and [`KeepsUp`] hears when somebody moves that.
//! - [`Versions`] are the whole song as it was at some moments. [`Saver::make_version`] makes one.
//! - `text` is what one line looks like, and `disk` is the few things asked of a disk.
//!
//! ```no_run
//! # use song::{*, saving::*};
//! # use std::{path::Path, sync::Arc};
//! # fn example(folder: &Path, nodes: Arc<Nodes>, by: By) -> Result<(), Box<dyn std::error::Error>> {
//! let Opened { mut song, mut people, samples, mut saver, notes, .. } = open(folder, nodes)?;
//! people.person(&by.who, "Anna")?;
//! saver.save_people(&people); // before the changes they make
//! song.edit(vec![Step::set(Id::SONG, "name", "Morning")], by)?;
//! saver.save(&song); // after anything that may have changed it
//! if let Some(trouble) = saver.state().trouble {
//!     // The person is told, for as long as it lasts.
//! }
//! saver.close(&song)?;
//! # Ok(())
//! # }
//! ```
use crate::aside::{Aside, Counts, LOT, Numbers};
use crate::folders::{self, NotTaken};
use crate::sentence::capital;
use crate::{Change, Nodes, People, Song};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

mod agreed;
mod away;
mod beside;
mod disk;
pub mod inside;
mod rack;
mod read;
mod samples;
mod save_as;
mod sound;
pub mod text;
mod versions;
mod write;

#[doc(hidden)]
pub mod testing;

pub use agreed::{Agreed, agreed_name, move_folder, rename_folder};
pub use away::take_away;
pub use beside::{Beside, BesideLine, Did};
pub use disk::{Disk, KeepsUp, Place, is_being_moved, is_in_a_bin};
pub use rack::SavedRack;
pub use samples::{Ending, Found, Glance, Samples, is_a_recording};
pub use save_as::{CantSaveAs, Closes, Half, Helps, Holds, NotGone, WentOn};
pub use sound::{Sound, SoundSort};
pub use versions::{
    About, CantUse, CantVersion, MadeVersion, NewVersion, OnVersion, ReadVersion, Version,
    Versions, version_name,
};
pub use write::Whole;
use write::Writer;

const SONG: &str = "song.jsonl";
const HISTORY: &str = "history.jsonl";
const NUMBERS: &str = "numbers.json";
const PEOPLE: &str = "people.json";
const BESIDE: &str = "beside.jsonl";
const SAMPLES: &str = "samples";
/// Whoever holds the system's lock on this is using the song. It stays behind, and there's nothing in it.
const IN_USE: &str = "in-use";

/// Of the files. A file with a higher one is from a newer dawai, and isn't opened.
const VERSION: u64 = 1;

/// The history has everything that's done at once. The song's own file only makes opening it quick, so it's written this
/// often at most, and when it's closed.
const SONG_EVERY: Duration = Duration::from_secs(60);

const FAULT: &str = "Saving has stopped, because of a fault in dawai.";

/// How long until something that failed is tried again.
const AGAIN: Duration = Duration::from_secs(1);

/// A song that's open.
#[derive(Debug)]
pub struct Opened {
    pub song: Song,
    pub people: People,
    /// The lines for History that are no change to the song.
    pub beside: Beside,
    pub saver: Saver,
    pub samples: Samples,
    /// What its folder was called when that was its own name too.
    pub agreed: Agreed,
    /// Where its folder is.
    pub place: Place,
    /// What was wrong with it, for the person who opened it. Mostly there's nothing.
    pub notes: Vec<Note>,
}

/// One thing that was wrong with a song when it was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub trouble: Trouble,
    /// In a sentence, with what whoever has to repair it needs. The window has words of its own for most.
    pub says: String,
}

impl Note {
    pub fn new(trouble: Trouble, says: String) -> Note {
        Note { trouble, says }
    }
}

/// What can be wrong with a song that's open all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The last changes are missing. `after`: when the last one that's there was made, in milliseconds since the start of 1970,
    /// if that's known.
    EndLost { after: Option<i64> },
    /// None of the history can be read, so the song is as it was last written whole.
    HistoryLost,
    /// The song is whole, and its oldest changes can't be undone.
    OldestLost,
    /// The disk can't say who has the song open.
    CantTellWhoHasIt,
    /// Everything that was done is saved, and something else can't be written.
    NearlyFull,
    /// dawai couldn't write down that this song was open last.
    NotRemembered,
    /// It's over in a moment, and nobody can do anything about it.
    Passing,
    /// Anything else. Only the sentence says what.
    Other,
}

/// Why a song can't be opened. What a person reads goes by the first, and the second is for whoever has to repair it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CantOpen {
    pub because: Because,
    /// Exactly what's wrong, and with [`open`] also where the song is.
    pub details: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Because {
    /// There's nothing where it should be.
    NoFolder,
    /// There's no song in the folder.
    NoSong,
    /// It's open already, here or in another dawai.
    InUse,
    /// It's from a newer dawai.
    Newer,
    /// What it says can't be a song.
    Damaged,
    /// The system doesn't let dawai read it.
    NotAllowed,
    /// Anything else that's wrong with the folder or its disk.
    Unreadable,
    /// It can be read, but the system has no room for what saves it. Only then something in its folder can have been put right.
    CantSave,
}

impl CantOpen {
    fn new(because: Because, details: impl Into<String>) -> CantOpen {
        let details = details.into();
        CantOpen { because, details }
    }

    /// The disk said this about the file.
    fn read(name: &str, e: &io::Error) -> CantOpen {
        let because = match e.kind() {
            ErrorKind::PermissionDenied => Because::NotAllowed,
            _ => Because::Unreadable,
        };
        CantOpen::new(because, format!("{name} couldn't be read: {e}"))
    }

    fn damaged(details: String) -> CantOpen {
        CantOpen::new(Because::Damaged, details)
    }

    /// The same, with something put around the details.
    fn told(self, how: impl FnOnce(&str) -> String) -> CantOpen {
        CantOpen::new(self.because, how(&self.details))
    }
}

impl std::fmt::Display for CantOpen {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.details)
    }
}

impl std::error::Error for CantOpen {}

impl From<CantOpen> for String {
    fn from(cant: CantOpen) -> String {
        cant.details
    }
}

/// What becomes of the folder that a new song is to go in, if it isn't there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Above {
    /// It's made, and those above it.
    IsMade,
    /// The song isn't made, and nothing is. Where a disk was that's gone, such a folder would be on the Mac's own.
    HasToBeThere,
}

/// Starts a new song in a folder that isn't there yet.
pub fn make(folder: &Path, nodes: Arc<Nodes>) -> Result<Opened, String> {
    make_from(folder, Song::new(nodes))
}

/// The same with a song that's already made, such as one to start from. How it was made isn't kept: its history is empty,
/// so nobody can undo a part of it.
pub fn make_from(folder: &Path, song: Song) -> Result<Opened, String> {
    make_in(folder, song, Above::IsMade)
}

/// The same, where the folder that it goes in may have to be there.
pub fn make_in(folder: &Path, song: Song, above: Above) -> Result<Opened, String> {
    make_with(folder, song, above, |_, _| Ok(vec![]))
}

/// The same with a song that's open, as it is now, and its recordings. `samples` is what that one was opened with. Those that
/// are missing there, or aren't what they were, are missing in the copy too. It's called off with an error once `goes_on` says
/// no, which is asked before each recording. Not on the thread that has the song: recordings can be long.
pub fn copy(
    folder: &Path,
    song: Song,
    samples: &Samples,
    above: Above,
    goes_on: impl Fn() -> bool,
) -> Result<Opened, String> {
    make_with(folder, song, above, |disk, song| {
        let missing = samples.copy_to(disk, song.records(), goes_on)?;
        let missing = missing.iter().map(|name| {
            let says = format!(
                "The sample {name} isn't in the song it was copied from, so it isn't here."
            );
            Note::new(Trouble::Other, says)
        });
        Ok(missing.collect())
    })
}

/// `bring` puts more in its folder, before that gets its name, and gives what's worth telling a person.
fn make_with(
    folder: &Path,
    song: Song,
    above: Above,
    bring: impl FnOnce(&mut disk::Folder, &Song) -> io::Result<Vec<Note>>,
) -> Result<Opened, String> {
    let couldnt = |e: io::Error| {
        let why = match e.kind() {
            // It has no folder of its own yet.
            ErrorKind::PermissionDenied => "dawai isn't allowed to write there".into(),
            _ => in_words(&e).0,
        };
        format!("the song {} couldn't be made: {why}", folder.display())
    };
    let real = folders::ours(folder)?;
    let there = || format!("there's already something at {}", folder.display());
    if real.symlink_metadata().is_ok() {
        return Err(there());
    }
    let (Some(parent), Some(name)) = (real.parent(), real.file_name()) else {
        return Err(there());
    };
    // The names of folders that are new too have to be on disk.
    let mut new_in = vec![];
    if above == Above::IsMade {
        let new = parent.ancestors().take_while(|folder| !folder.exists());
        new_in.extend(new.filter_map(Path::parent));
        fs::create_dir_all(parent).map_err(couldnt)?;
    }
    // It gets its name once everything is in it, so there's never half a song.
    let half = parent.join(format!(
        ".{}.{}.new",
        name.to_string_lossy(),
        std::process::id()
    ));
    fs::create_dir(&half).map_err(couldnt)?;
    let mut song = song.without_history();
    let made = fill(&half, &real, &song, bring);
    let (writer, on_disk, mut notes) = made.map_err(|e| {
        // Only what was just made here.
        let _ = fs::remove_dir_all(&half);
        match e.kind() {
            ErrorKind::DirectoryNotEmpty | ErrorKind::AlreadyExists => there(),
            _ => couldnt(e),
        }
    })?;
    let (people, beside) = (writer.people().clone(), writer.beside().clone());
    let place = writer.disk.place().clone();
    let samples = Samples::new(writer.disk.another());
    let agreed = Agreed::read(writer.disk.another());
    let its = Some(place.clone());
    let saver = Saver::start(writer, its, Ok(on_disk), &mut song).map_err(couldnt)?;
    // It's there now, so this is no reason to say that it isn't.
    let synced = new_in.into_iter().chain([parent]).try_for_each(sync_names);
    notes.extend(synced.err().map(|e| {
        let says = format!(
            "The song is made, but its folder could still be lost if the Mac loses power now ({e})."
        );
        Note::new(Trouble::Passing, says)
    }));
    Ok(Opened {
        song,
        people,
        beside,
        saver,
        samples,
        agreed,
        place,
        notes,
    })
}

fn fill(
    half: &Path,
    real: &Path,
    song: &Song,
    bring: impl FnOnce(&mut disk::Folder, &Song) -> io::Result<Vec<Note>>,
) -> io::Result<(Writer<disk::Folder>, Numbers, Vec<Note>)> {
    let in_use = match folders::take(&half.join(IN_USE)) {
        Ok(file) | Err(NotTaken::CantLock(file, _)) => file,
        Err(NotTaken::Failed(e)) => return Err(e),
        Err(NotTaken::InUse | NotTaken::IsALink) => return Err(ErrorKind::AlreadyExists.into()),
    };
    let disk = disk::Folder::new(half.into(), Some(in_use));
    let given = song.given();
    let aside = given.plus(LOT);
    let mut writer = Writer::make(disk, song.records().clone(), given.changes, aside)?;
    let notes = bring(&mut writer.disk, song)?;
    // Only then is a later rename in Finder told from one in dawai.
    if let Some(name) = real.file_stem().and_then(|name| name.to_str()) {
        agreed::write(&mut writer.disk, name)?;
    }
    // On some disks an empty folder with this name would be replaced, and one that came meanwhile isn't ours.
    if real.symlink_metadata().is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    fs::rename(half, real)?;
    writer.disk.is_now(real.into());
    Ok((writer, aside, notes))
}

/// When this returns, what's in the folder is still called that after a crash.
fn sync_names(folder: &Path) -> io::Result<()> {
    fs::File::open(folder)?.sync_all()
}

/// Opens the song in this folder. Refused, with the reason, if there's none, if it's open already, if it's from a newer
/// dawai, or if the song itself can't be read. Then nothing in the folder has changed.
pub fn open(folder: &Path, nodes: Arc<Nodes>) -> Result<Opened, CantOpen> {
    open_on(folder, nodes, false, |disk| disk)
}

/// The same for a person who has changed their name, and may not want the old one passed on. A list of the people that can't be
/// read is thrown away, and so are those that were kept beside it before.
pub fn open_renamed(folder: &Path, nodes: Arc<Nodes>) -> Result<Opened, CantOpen> {
    open_on(folder, nodes, true, |disk| disk)
}

/// `disk`: what's put between the song and its folder, for tests.
fn open_on<D: Disk + 'static>(
    folder: &Path,
    nodes: Arc<Nodes>,
    renamed: bool,
    disk: impl FnOnce(disk::Folder) -> D,
) -> Result<Opened, CantOpen> {
    let whole = |why: &str| format!("the song {} can't be opened: {why}", folder.display());
    let couldnt = |because, why: &str| CantOpen::new(because, whole(why));
    let real = folders::ours(folder);
    let real: PathBuf = real.map_err(|why| match fs::metadata(folder) {
        Err(e) if e.kind() == ErrorKind::PermissionDenied => {
            CantOpen::new(Because::NotAllowed, why)
        }
        _ => CantOpen::new(Because::Unreadable, why),
    })?;
    match fs::metadata(real.join(SONG)) {
        Ok(there) if there.is_file() => {}
        Err(e) if !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Err(CantOpen::read(SONG, &e).told(whole));
        }
        _ if real.symlink_metadata().is_err() => {
            return Err(couldnt(Because::NoFolder, "there's nothing there"));
        }
        _ => {
            let why = format!("there's no {SONG} in it");
            return Err(couldnt(Because::NoSong, &why));
        }
    }
    let mut note = None;
    // Before anything is read, so nobody is writing it.
    let in_use = match folders::take(&real.join(IN_USE)) {
        Ok(file) => Some(file),
        Err(NotTaken::InUse) => {
            let why = "it's already open, maybe in another dawai";
            return Err(couldnt(Because::InUse, why));
        }
        Err(NotTaken::IsALink) => {
            let why = format!("{IN_USE} is a link, and should be a file. Remove it");
            return Err(couldnt(Because::Unreadable, &why));
        }
        Err(NotTaken::CantLock(file, e)) => {
            let says = format!(
                "This disk can't say who has a song open ({e}). Don't open it in two dawais at once: one would lose changes."
            );
            note = Some(Note::new(Trouble::CantTellWhoHasIt, says));
            Some(file)
        }
        Err(NotTaken::Failed(e)) => match e.kind() {
            // It's told below, as what stops it from being saved.
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => None,
            _ => return Err(couldnt(Because::Unreadable, &e.to_string())),
        },
    };
    let there = disk::Folder::new(real, in_use);
    let place = there.place().clone();
    let samples = Samples::new(there.another());
    let agreed = Agreed::read(there.another());
    let mut begun = begin(disk(there), nodes, renamed).map_err(|why| why.told(whole))?;
    let people = begun.writer.people().clone();
    let beside = begun.writer.beside().clone();
    let its = Some(place.clone());
    let saver = Saver::start(begun.writer, its, begun.on_disk, &mut begun.song);
    let saver = saver.map_err(|e| couldnt(Because::CantSave, &e.to_string()))?;
    begun.notes.extend(note);
    Ok(Opened {
        song: begun.song,
        people,
        beside,
        saver,
        samples,
        agreed,
        place,
        notes: begun.notes,
    })
}

/// Whether there's a song in this folder. It may still not open.
pub fn is_song(folder: &Path) -> bool {
    folder.join(SONG).is_file()
}

/// Whether the song in this folder is open now, here or in another dawai.
pub fn is_in_use(folder: &Path) -> bool {
    let file = folder.join(IN_USE);
    // It's made if it isn't there, and nobody asked for that.
    file.is_file() && matches!(folders::take(&file), Err(NotTaken::InUse))
}

/// A song that has been read, and its files put right.
struct Begun<D> {
    song: Song,
    writer: Writer<D>,
    notes: Vec<Note>,
    /// How far the counts are taken, or why they couldn't be. The song opens all the same, and it's tried again.
    on_disk: io::Result<Numbers>,
}

fn begin<D: Disk>(mut disk: D, nodes: Arc<Nodes>, renamed: bool) -> Result<Begun<D>, CantOpen> {
    let mut read = read::read(&mut disk, nodes, renamed)?;
    let mut writer = Writer::new(disk, read.start);
    writer.saw(read.song.since(0));
    let aside = read.song.given().plus(LOT);
    let on_disk = writer.mend().and_then(|()| writer.set_aside(aside));
    if on_disk.is_ok() {
        // If this fails, it's tried again once the song is open.
        let _ = writer.write_people();
        let _ = writer.write_beside();
        // This isn't, before it's opened the next time. The person should know, because they may pass the song on.
        if renamed && let Err(e) = writer.remove_unread_people() {
            let says = format!(
                "A name you had before may still be in the song's folder: a file there whose name starts with people-unread can't be removed ({e})."
            );
            read.notes.push(Note::new(Trouble::Other, says));
        }
    }
    Ok(Begun {
        song: read.song,
        writer,
        notes: read.notes,
        on_disk: on_disk.map(|()| aside),
    })
}

/// How far saving is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The last change that's on disk.
    pub saved: u64,
    /// What stops the rest from being saved and what to do about it, for a person, for as long as something does. It's
    /// tried again every second, and nothing is lost while the song stays open.
    pub trouble: Option<String>,
    /// Something else that can't be written, although everything that was done is saved. Mostly the disk is nearly full.
    pub warning: Option<String>,
}

/// Saves one song, on a thread of its own. When this goes, what it was given is saved first.
#[derive(Debug)]
pub struct Saver {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    /// The last change that was handed over.
    handed: u64,
    /// The last change there was when it was opened.
    opened: u64,
    /// The edition of the people that was handed over, and the last one of theirs that can't wait.
    people: u64,
    urgent: u64,
    /// The edition of the lines beside the history that was handed over.
    beside: u64,
}

#[derive(Debug, Default)]
struct Shared {
    counts: Arc<Counts>,
    work: Mutex<Work>,
    /// There's something to do.
    asked: Condvar,
    /// Something was done, or couldn't be.
    done: Condvar,
}

#[derive(Debug, Default)]
struct Work {
    /// Handed over, and not yet taken.
    changes: Vec<Arc<Change>>,
    people: Option<People>,
    /// The edition of the people that's on disk.
    people_saved: u64,
    /// The people couldn't be written the last time, though the changes may have been.
    people_failed: bool,
    /// The same three for the lines beside the history.
    beside: Option<Beside>,
    beside_saved: u64,
    beside_failed: bool,
    /// Numbers have to be set aside.
    numbers: bool,
    closing: Option<Closing>,
    state: State,
    /// What was handed over can't be put on disk for now.
    stuck: bool,
    /// Why, without what to do about it: there's nothing to be done once the song is closed.
    why: Option<String>,
    /// What's wanted of the versions, and whether the thread is busy with one of those.
    asked: VecDeque<Asked>,
    is_at_one: bool,
    /// The versions as they were when `saved` was. Nothing until they've been looked for.
    versions: Option<Arc<Versions>>,
    looked: bool,
}

/// Something that's wanted of the versions, and who waits to hear how it went.
#[derive(Debug)]
struct Asked {
    /// The song's newest change when it was asked.
    after: u64,
    wants: Wants,
}

#[derive(Debug)]
enum Wants {
    Make(NewVersion, Sender<Result<MadeVersion, CantVersion>>),
    Name(u64, Option<String>, Sender<Result<(), CantVersion>>),
    /// It's nothing of the versions, but it has to come after the same changes, and nobody waits for it.
    Agree(String),
    Read(u64, Sender<Result<ReadVersion, CantVersion>>),
    GoOn(Box<GoOn>, Sender<Result<WentOn, NotGone>>),
}

/// The song is to go on in this folder.
struct GoOn {
    half: Half,
    /// The changes that it hasn't got.
    more: Vec<Arc<Change>>,
    given: Numbers,
}

impl std::fmt::Debug for GoOn {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "GoOn({} more)", self.more.len())
    }
}

#[derive(Clone, Copy, Debug)]
struct Closing {
    /// The last numbers given out, if there won't be any more. The next time it's opened, they go on from there.
    given: Option<Numbers>,
}

impl Saver {
    fn start(
        writer: Writer<impl Disk + 'static>,
        place: Option<Place>,
        on_disk: io::Result<Numbers>,
        song: &mut Song,
    ) -> io::Result<Saver> {
        let there = on_disk.as_ref().copied().unwrap_or_default();
        let wanted = on_disk.as_ref().map_or(song.given().plus(LOT), |all| *all);
        let counts = Arc::new(Counts::new(there, wanted));
        let shared = Arc::new(Shared {
            counts: counts.clone(),
            ..Shared::default()
        });
        let handed = writer.last();
        let (people, urgent) = (writer.people().edition(), writer.people().urgent());
        let beside = writer.beside().edition();
        {
            let mut work = shared.work();
            (work.state.saved, work.people_saved) = (writer.saved(), writer.people_saved());
            // They couldn't be written while it was opened, so that's tried again first.
            work.people = writer.people_cant_wait().then(|| writer.people().clone());
            work.beside_saved = writer.beside_saved();
            work.beside = writer.beside_is_behind().then(|| writer.beside().clone());
        }
        if let Err(e) = &on_disk {
            shared.failed(e);
        }
        let its = shared.clone();
        // It can go on in another folder.
        let writer = writer.on(|disk| Box::new(disk) as Box<dyn Disk>);
        let thread = thread::Builder::new().name("saving".into());
        let thread = thread.spawn(move || keep_saving(writer, place, &its))?;
        let asks = shared.clone();
        let ask = move || {
            asks.work().numbers = true;
            asks.asked.notify_one();
        };
        song.set_aside(Aside::new(counts, Arc::new(ask)));
        Ok(Saver {
            shared,
            thread: Some(thread),
            handed,
            opened: handed,
            people,
            urgent,
            beside,
        })
    }

    /// Hands over the people, if anything about them is new. Like [`Saver::save`] it never waits. Do it before the changes
    /// that someone new makes, so their name is on disk first.
    ///
    /// Someone new and a new name are written at once. How far an agent has seen is only written once a minute and when the
    /// song is closed, so after a crash it may be told something twice.
    pub fn save_people(&mut self, people: &People) {
        if people.edition() == self.people {
            return;
        }
        (self.people, self.urgent) = (people.edition(), people.urgent());
        self.shared.work().people = Some(people.clone());
        self.shared.asked.notify_one();
    }

    /// Hands over the lines beside the history, if there's a new one. It never waits either. They're written at once, after the
    /// changes that were handed over before. If that fails, no change waits for it, and it's tried again every second.
    pub fn save_beside(&mut self, beside: &Beside) {
        if beside.edition() == self.beside {
            return;
        }
        self.beside = beside.edition();
        self.shared.work().beside = Some(beside.clone());
        self.shared.asked.notify_one();
    }

    /// Hands over every change since the last time. It costs next to nothing, also when there's none, and never waits
    /// for the disk. Call it with the song that this came with.
    pub fn save(&mut self, song: &Song) {
        let mut new = song.shared_since(self.handed).cloned().peekable();
        if new.peek().is_none() {
            return;
        }
        let mut work = self.shared.work();
        work.changes.extend(new);
        self.handed = work.changes.last().map_or(self.handed, |c| c.number);
        self.shared.asked.notify_one();
    }

    /// Makes a version of the song as it is now, if anything has changed since the one it's on. It never waits: the thread that
    /// saves does it, and says here how it went once it's on disk. If that thread is gone, this hears that nothing comes.
    ///
    /// Edits that come after this aren't in it. Nor is what's only played.
    pub fn make_version(
        &mut self,
        song: &Song,
        new: NewVersion,
    ) -> Receiver<Result<MadeVersion, CantVersion>> {
        self.save(song);
        let (tell, told) = channel();
        self.wants(Wants::Make(new, tell));
        told
    }

    /// Gives a version another name, from [`version_name`], in the same way.
    pub fn name_version(
        &mut self,
        number: u64,
        name: Option<String>,
    ) -> Receiver<Result<(), CantVersion>> {
        let (tell, told) = channel();
        self.wants(Wants::Name(number, name, tell));
        told
    }

    /// Reads the song in a version, to open it, in the same way. One that's damaged says so in the list too by then.
    pub fn read_version(&mut self, number: u64) -> Receiver<Result<ReadVersion, CantVersion>> {
        let (tell, told) = channel();
        self.wants(Wants::Read(number, tell));
        told
    }

    /// The song got the name that its folder has now. [`Agreed`] says so too, once everything that was done before this is saved. If that
    /// can't be written, the next opening does it.
    pub fn agrees(&mut self, name: &str) {
        self.wants(Wants::Agree(name.into()));
    }

    /// From the song as it is now on, it's saved in this new folder, and everybody who has its [`Place`] finds it there. The old one stays
    /// as it is now. Hand over the people and the lines beside the history first. It never waits: the thread that saves does it, and says
    /// here how it went. If that thread is gone, this hears that nothing comes.
    ///
    /// Keep what [`Half::holds`] gives until then. `half` has to be of this song.
    pub fn goes_on_in(&mut self, song: &Song, half: Half) -> Receiver<Result<WentOn, NotGone>> {
        self.save(song);
        let (tell, told) = channel();
        let given = song.given();
        // While it's done nobody can set more aside, and they'd be waited for.
        self.shared.counts.wants(given.plus(LOT));
        let more = song.shared_since(half.last()).cloned().collect();
        let goes = Box::new(GoOn { half, more, given });
        self.wants(Wants::GoOn(goes, tell));
        told
    }

    fn wants(&mut self, wants: Wants) {
        let after = self.handed;
        self.shared.work().asked.push_back(Asked { after, wants });
        self.shared.asked.notify_one();
    }

    /// The song's versions. Nothing until they've been looked for, soon after it's opened. Whether it has changed since the
    /// one it's on is as of the last change that's saved.
    pub fn versions(&self) -> Option<Arc<Versions>> {
        self.shared.work().versions.clone()
    }

    /// Whether [`versions`](Self::versions) will soon be different, as far as it's known.
    pub fn versions_are_behind(&self) -> bool {
        let work = self.shared.work();
        let is_on_one = work.versions.as_ref().is_some_and(|all| all.on.is_some());
        let compares = is_on_one && !work.stuck && work.state.saved < self.handed;
        // A line beside the history says that one was opened.
        let lines = work.beside_saved < self.beside && !work.beside_failed;
        let behind = work.is_at_one || !work.asked.is_empty() || !work.looked || compares || lines;
        behind && !self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Whether somebody still waits for a version, or for its name.
    pub fn is_at_a_version(&self) -> bool {
        let work = self.shared.work();
        work.is_at_one || !work.asked.is_empty()
    }

    pub fn state(&self) -> State {
        let mut state = self.shared.work().state.clone();
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            state.trouble = Some(format!(
                "{FAULT} Nothing more is saved until you quit dawai and open it again."
            ));
        }
        state
    }

    /// Waits until everything handed over is on disk, or something stops that. How far agents have seen isn't waited for.
    pub fn wait(&self) -> State {
        let mut work = self.shared.work();
        let people_wait = |work: &Work| work.people_saved < self.urgent && !work.people_failed;
        let beside_waits = |work: &Work| work.beside_saved < self.beside && !work.beside_failed;
        let waits =
            |work: &Work| work.state.saved < self.handed || people_wait(work) || beside_waits(work);
        while waits(&work) && !work.stuck {
            // It looks up now and then, in case the thread has gone.
            let waited = self.shared.done.wait_timeout(work, AGAIN);
            drop(waited.unwrap_or_else(PoisonError::into_inner));
            if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
                return self.state();
            }
            work = self.shared.work();
        }
        work.state.clone()
    }

    /// Saves everything, and lets go of the folder. If that fails the reason says so, but the song can't be saved any more
    /// after this. To let someone make room first, look at what [`Saver::wait`] says before.
    pub fn close(mut self, song: &Song) -> Result<(), String> {
        self.save(song);
        let state = self.finish(Some(song.given()));
        // If only something else couldn't be written, nothing is lost. Nor if nobody did anything.
        if state.saved >= self.handed || self.handed == self.opened {
            return Ok(());
        }
        let why = self.shared.work().why.take();
        Err(why.unwrap_or_else(|| FAULT.into()))
    }

    fn finish(&mut self, given: Option<Numbers>) -> State {
        self.shared.work().closing = Some(Closing { given });
        self.shared.asked.notify_one();
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            self.shared.work().why = Some(FAULT.into());
        }
        self.shared.counts.go_without();
        self.shared.work().state.clone()
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.finish(None);
        }
    }
}

impl Work {
    /// The versions as they are now, if they're known.
    fn has_versions(&mut self, now: Option<Versions>) {
        self.looked = true;
        let Some(now) = now else { return };
        let before = self.versions.as_deref();
        let edition = before.map_or(0, |before| before.edition);
        let is_same = before.is_some_and(|all| (&all.all, all.on) == (&now.all, now.on));
        if !is_same {
            let edition = edition + 1;
            self.versions = Some(Arc::new(Versions { edition, ..now }));
        }
    }
}

impl Shared {
    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn failed(&self, why: &io::Error) {
        let (what, to_do) = in_words(why);
        // dawai is always written small.
        let what = match what.starts_with("dawai") {
            true => format!("{what}."),
            false => format!("{}.", capital(&what)),
        };
        let mut work = self.work();
        work.state.trouble = Some(format!("{what} {to_do}"));
        (work.why, work.stuck) = (Some(what), true);
        drop(work);
        self.done.notify_all();
    }
}

fn is_full(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded)
}

/// What's wrong with the disk, for a person, and what they can do about it.
fn in_words(e: &io::Error) -> (String, &'static str) {
    // The words are our own if the system gave no number.
    let is_ours = e.raw_os_error().is_none();
    match e.kind() {
        _ if is_full(e) => (
            "the disk is full".into(),
            "Make room, and dawai saves again by itself.",
        ),
        ErrorKind::PermissionDenied if is_ours => (
            e.to_string(),
            "Nothing you change is saved until you allow it, quit dawai and open it again.",
        ),
        ErrorKind::PermissionDenied => (
            "dawai isn't allowed to write in the song's folder".into(),
            "Allow it, and dawai saves again by itself.",
        ),
        ErrorKind::ReadOnlyFilesystem => (
            "nothing can be written on the disk the song is on".into(),
            "Once that's possible, dawai saves again by itself.",
        ),
        ErrorKind::NotFound if is_ours => (
            e.to_string(),
            "Put it back there, and dawai saves again by itself.",
        ),
        _ if is_being_moved(e) => (e.to_string(), "dawai keeps trying."),
        _ if is_ours => (e.to_string(), "dawai goes on trying by itself."),
        _ => {
            // The system's words end with its number, which tells a person nothing.
            let said = e.to_string();
            let said = said.split(" (os error").next().unwrap_or_default();
            (
                format!("something is wrong with the disk: {said}"),
                "dawai goes on trying by itself.",
            )
        }
    }
}

/// What the thread does until the song is closed.
fn keep_saving(mut writer: Writer<Box<dyn Disk>>, place: Option<Place>, shared: &Shared) {
    let mut changes: Vec<Arc<Change>> = vec![];
    // When the oldest change that isn't in the song's own file was done.
    let mut behind = writer.song_is_behind().then(Instant::now);
    let mut song: io::Result<()> = Ok(());
    // What was done last can't be written. If it's only something else that can't, new changes don't wait for that.
    let mut stuck = shared.work().stuck;
    // The lines beside the history couldn't be written, and are tried again then. Nothing else is held up by that.
    let mut beside_again: Option<Instant> = None;
    let mut again: Option<Instant> = shared.work().state.trouble.is_some().then(Instant::now);
    // If that fails, it's tried again when one is made.
    let _ = writer.find_versions();
    shared.work().has_versions(writer.versions());
    loop {
        let (closing, asked) = {
            let mut work = shared.work();
            loop {
                let now = Instant::now();
                let other = work.numbers || work.people.is_some() || work.beside.is_some();
                let changed = !(changes.is_empty() && work.changes.is_empty());
                let new = (again.is_none() && other) || (!stuck && changed);
                let new = new || !work.asked.is_empty();
                let next = again
                    .or(beside_again)
                    .or(behind.map(|since| since + SONG_EVERY));
                if work.closing.is_some() || new || next.is_some_and(|next| next <= now) {
                    break;
                }
                let long = Duration::from_secs(3600);
                let wait = next.map_or(long, |next| next - now);
                let waited = shared.asked.wait_timeout(work, wait);
                work = waited.unwrap_or_else(PoisonError::into_inner).0;
            }
            changes.append(&mut work.changes);
            work.numbers = false;
            if let Some(people) = work.people.take() {
                writer.set_people(people);
            }
            if let Some(beside) = work.beside.take() {
                writer.set_beside(beside);
            }
            let asked = work.asked.pop_front();
            work.is_at_one = asked.is_some();
            (work.closing, asked)
        };
        // What came after a version was asked for isn't in it, and is saved right after.
        let mut later = match &asked {
            Some(asked) => {
                let upto = changes.partition_point(|change| change.number <= asked.after);
                changes.split_off(upto)
            }
            None => vec![],
        };
        let mut numbers = match shared.counts.to_set_aside() {
            Some(numbers) => {
                let done = writer.set_aside(numbers);
                done.map(|()| shared.counts.are_on_disk(numbers))
            }
            None => Ok(()),
        };
        let mut people = match writer.people_cant_wait() || closing.is_some() {
            true => writer.write_people(),
            false => Ok(()),
        };
        // Changes are tried even if one of these failed: they matter more.
        let mut added = writer.add(&changes).map(|()| changes.clear());
        writer.follow_versions();
        // What couldn't be saved of what came before.
        let unsaved = changes.len();
        changes.append(&mut later);
        stuck = added.is_err();
        let mut beside = match stuck {
            true => Ok(()),
            false => writer.write_beside(),
        };
        let told = match asked.map(|asked| asked.wants) {
            Some(Wants::GoOn(goes, tell)) => {
                let set_aside = shared.counts.furthest();
                let went = goes_on(*goes, &mut writer, &place, &changes[..unsaved], set_aside);
                if went.is_ok() {
                    // It's all in the new folder, whatever was wrong with the old one.
                    shared.counts.are_on_disk(set_aside);
                    (numbers, people, added) = (Ok(()), Ok(()), Ok(()));
                    (beside, song) = (Ok(()), Ok(()));
                    (stuck, behind) = (false, None);
                    // Before whoever waits for it is told, or they'd take the old trouble for the new folder's.
                    let mut work = shared.work();
                    (work.stuck, work.why, work.state.trouble) = (false, None, None);
                }
                Some(Box::new(move || drop(tell.send(went))) as Box<dyn FnOnce()>)
            }
            Some(wants) => Some(does(wants, &mut writer, added.as_ref().err())),
            None => None,
        };
        beside_again = beside.is_err().then(|| Instant::now() + AGAIN);
        if writer.song_is_behind() || writer.people_are_behind() {
            let since = *behind.get_or_insert_with(Instant::now);
            if added.is_ok() && (closing.is_some() || since.elapsed() >= SONG_EVERY) {
                song = match writer.song_is_behind() {
                    true => writer.write_song(),
                    false => Ok(()),
                };
                people = people.and_then(|()| writer.write_people());
                // If it failed, it isn't tried before another minute: it's large, and what's been done is safe.
                behind = song.is_err().then(Instant::now);
            }
        }
        let numbers = numbers.and_then(|()| match closing.and_then(|closing| closing.given) {
            Some(given) if added.is_ok() => writer.set_aside(given),
            _ => Ok(()),
        });
        {
            let mut work = shared.work();
            (work.state.saved, work.people_saved) = (writer.saved(), writer.people_saved());
            work.people_failed = people.is_err();
            work.beside_saved = writer.beside_saved();
            work.beside_failed = beside.is_err();
            work.has_versions(writer.versions());
            work.is_at_one = false;
        }
        // Whoever hears of a version finds it in the list.
        if let Some(tell) = told {
            tell();
        }
        let numbers = numbers.map_err(|e| (NUMBERS, e));
        let other = numbers.and(people.map_err(|e| (PEOPLE, e)));
        // On a full disk there can still be room for a change. Anything else that stops this stops the next change too.
        let (added, other) = match (added, other) {
            (Ok(()), Err((_, e))) if !is_full(&e) => (Err(e), Ok(())),
            both => both,
        };
        again = (added.is_err() || other.is_err()).then(|| Instant::now() + AGAIN);
        // First, so nobody who hears of trouble waits for this disk any more.
        match again {
            None => shared.counts.works_again(),
            Some(_) => shared.counts.go_without(),
        }
        match added {
            Err(e) => shared.failed(&e),
            Ok(()) => {
                let other = other.as_ref().err().map(|(name, e)| (*name, e));
                let other = other.or(beside.as_ref().err().map(|e| (BESIDE, e)));
                let other = song.as_ref().err().map(|e| (SONG, e)).or(other);
                let mut work = shared.work();
                (work.stuck, work.why, work.state.trouble) = (false, None, None);
                work.state.warning = other.map(|(name, e)| {
                    format!("The disk may be nearly full: {name} can't be written ({e}). Everything that was done is still saved.")
                });
            }
        }
        shared.done.notify_all();
        let more = !(stuck || changes.is_empty()) || !shared.work().asked.is_empty();
        if closing.is_some() && !more {
            return;
        }
    }
}

/// The song goes on in another folder, and `writer` is that one's from then on. If that fails it's the same as before. `unsaved`: what
/// couldn't be saved in the old one. `numbers`: how far they may be given out.
fn goes_on(
    goes: GoOn,
    writer: &mut Writer<Box<dyn Disk>>,
    place: &Option<Place>,
    unsaved: &[Arc<Change>],
    numbers: Numbers,
) -> Result<WentOn, NotGone> {
    let GoOn {
        mut half,
        more,
        given,
    } = goes;
    let went = match place {
        Some(place) => half.goes(writer, place, (&more, unsaved), (given, numbers)),
        None => Err(CantSaveAs::Couldnt("the song has no folder".into())),
    };
    went.map_err(|why| half.stays(why))
}

/// Does what's wanted of the versions. `stuck`: why the song's changes can't be saved, if they can't. What it gives tells whoever
/// waits.
fn does(
    wants: Wants,
    writer: &mut Writer<impl Disk>,
    stuck: Option<&io::Error>,
) -> Box<dyn FnOnce()> {
    // If nobody waits any more, it's done all the same.
    match wants {
        Wants::Make(new, tell) => {
            let went = match stuck {
                Some(e) => Err(e.into()),
                None => writer.make_version(&new),
            };
            Box::new(move || drop(tell.send(went)))
        }
        Wants::Name(number, name, tell) => {
            let went = writer.name_version(number, name);
            Box::new(move || drop(tell.send(went)))
        }
        Wants::Agree(name) => {
            if stuck.is_none() {
                let _ = agreed::write(&mut writer.disk, &name);
            }
            Box::new(|| ())
        }
        Wants::Read(number, tell) => {
            let went = writer.read_version(number);
            Box::new(move || drop(tell.send(went)))
        }
        // Whoever calls this does that one.
        Wants::GoOn(..) => Box::new(|| ()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{By, Id, Step, Who};
    use std::sync::atomic::{AtomicBool, Ordering};

    /// It keeps nothing, and fails for as long as it's told to.
    struct Fails(Arc<AtomicBool>);

    impl Fails {
        fn step(&self) -> io::Result<()> {
            match self.0.load(Ordering::SeqCst) {
                true => Err(io::Error::other("the disk said no")),
                false => Ok(()),
            }
        }
    }

    /// It has room for what's added to the history, and for no whole file.
    struct NearlyFull(Arc<AtomicBool>);

    impl Disk for NearlyFull {
        fn read(&mut self, _: &str) -> io::Result<Option<Vec<u8>>> {
            Ok(None)
        }
        fn write(&mut self, _: &str, _: &[u8]) -> io::Result<()> {
            match self.0.load(Ordering::SeqCst) {
                true => Err(ErrorKind::StorageFull.into()),
                false => Ok(()),
            }
        }
        fn add(&mut self, _: &str, _: u64, _: &[u8]) -> io::Result<()> {
            Ok(())
        }
        fn sync(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn rename(&mut self, _: &str, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn remove(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn sync_names(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn make_folder(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn names(&mut self, _: &str) -> io::Result<Vec<String>> {
            Ok(vec![])
        }
    }

    /// A new song on this disk, which works for as long as that takes.
    fn on(disk: impl Disk + 'static) -> (Song, Saver) {
        let mut song = Song::new(Arc::new(Nodes::new(vec![])));
        let numbers = song.given().plus(LOT);
        let writer = Writer::make(disk, song.records().clone(), 0, numbers).unwrap();
        let saver = Saver::start(writer, None, Ok(numbers), &mut song).unwrap();
        (song, saver)
    }

    fn rename(song: &mut Song, name: &str) -> u64 {
        let by = By::new(&Who::new("p1"), 0, 1);
        let step = Step::set(Id::SONG, "name", name);
        song.edit(vec![step], by).unwrap().unwrap()
    }

    /// Everything that was done is in the history, so nothing is lost, and nobody is told that it is.
    #[test]
    fn what_only_fits_in_the_history_is_saved() {
        let full = Arc::new(AtomicBool::new(false));
        let (mut song, mut saver) = on(NearlyFull(full.clone()));
        full.store(true, Ordering::SeqCst);
        // So many ids that more have to be set aside, which there's no room for.
        while saver.state().warning.is_none() {
            assert_eq!(saver.state().trouble, None);
            song.new_id(crate::Kind::Note);
        }
        for name in ["One", "Two"] {
            let last = rename(&mut song, name);
            saver.save(&song);
            let state = saver.wait();
            assert_eq!((state.saved, state.trouble), (last, None));
            assert!(state.warning.unwrap().contains(NUMBERS));
        }
        // Closing it writes the song's own file, and there's no room for that either.
        rename(&mut song, "Three");
        assert_eq!(saver.close(&song), Ok(()));
    }

    /// A song with one change, opened on a disk that says no.
    fn opened_on(disk: Fails) -> (Song, Saver) {
        let mut song = Song::new(Arc::new(Nodes::new(vec![])));
        let last = rename(&mut song, "Before");
        let start = write::Start {
            records: song.records().clone(),
            last,
            in_song: last,
            history: 0,
            mend: None,
            people: People::default(),
            people_unread: None,
            beside: Beside::default(),
            beside_unread: None,
        };
        let on_disk = Err(io::Error::other("the disk said no"));
        let writer = Writer::new(disk, start);
        let saver = Saver::start(writer, None, on_disk, &mut song).unwrap();
        (song, saver)
    }

    /// Then dawai doesn't have to be started again.
    #[test]
    fn a_song_that_couldnt_be_written_when_it_was_opened_is_saved_once_it_can_be() {
        let fails = Arc::new(AtomicBool::new(true));
        let (mut song, mut saver) = opened_on(Fails(fails.clone()));
        let last = rename(&mut song, "Since");
        saver.save(&song);
        let state = saver.wait();
        assert!(state.trouble.is_some() && state.saved < last);
        fails.store(false, Ordering::SeqCst);
        while saver.state().trouble.is_some() {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(saver.wait().saved, last);
        assert_eq!(saver.close(&song), Ok(()));
    }

    /// A song with changes, where dawai can't write. That's told when it's opened. If nobody did anything, nothing is lost.
    #[test]
    fn only_what_was_done_since_it_was_opened_can_be_lost() {
        for does in [false, true] {
            let (mut song, mut saver) = opened_on(Fails(Arc::new(AtomicBool::new(true))));
            assert!(saver.state().trouble.is_some());
            if does {
                rename(&mut song, "Since");
            }
            saver.save(&song);
            assert_eq!(saver.close(&song).is_err(), does);
        }
    }

    #[test]
    fn a_person_hears_what_to_do_about_it() {
        let full = "The disk is full. Make room, and dawai saves again by itself.";
        for (number, said) in [
            (28, full),
            (
                5,
                "Something is wrong with the disk: Input/output error. dawai goes on trying by itself.",
            ),
            (
                13,
                "dawai isn't allowed to write in the song's folder. Allow it, and dawai saves again by itself.",
            ),
            (
                30,
                "Nothing can be written on the disk the song is on. Once that's possible, dawai saves again by itself.",
            ),
        ] {
            let shared = Shared::default();
            shared.failed(&io::Error::from_raw_os_error(number));
            let work = shared.work();
            assert_eq!(work.state.trouble.as_deref(), Some(said));
            // Once the song is closed there's nothing left to do about it.
            let why = work.why.as_deref().unwrap();
            assert!(said.starts_with(why) && !why.contains("again"), "{why}");
        }
    }

    impl Disk for Fails {
        fn read(&mut self, _: &str) -> io::Result<Option<Vec<u8>>> {
            Ok(None)
        }
        fn write(&mut self, _: &str, _: &[u8]) -> io::Result<()> {
            self.step()
        }
        fn add(&mut self, _: &str, _: u64, _: &[u8]) -> io::Result<()> {
            self.step()
        }
        fn sync(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn rename(&mut self, _: &str, _: &str) -> io::Result<()> {
            self.step()
        }
        fn remove(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn sync_names(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn make_folder(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn names(&mut self, _: &str) -> io::Result<Vec<String>> {
            Ok(vec![])
        }
    }

    /// While the disk fails nothing waits for it. Once it works, numbers that aren't set aside are waited for again.
    #[test]
    fn numbers_are_waited_for_again_after_trouble() {
        let fails = Arc::new(AtomicBool::new(false));
        let (mut song, mut saver) = on(Fails(fails.clone()));
        fails.store(true, Ordering::SeqCst);
        rename(&mut song, "One");
        saver.save(&song);
        assert!(saver.wait().trouble.is_some());
        assert!(!saver.shared.counts.waits());
        fails.store(false, Ordering::SeqCst);
        while saver.state().trouble.is_some() {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(saver.shared.counts.waits());
    }

    /// Someone new and a new name are written at once, and what an agent has seen can wait.
    #[test]
    fn a_new_name_cant_wait() {
        let fails = Arc::new(AtomicBool::new(false));
        let (_song, mut saver) = on(Fails(fails.clone()));
        let mut people = People::default();
        let one = Who::new("a1");
        people.agent(&one, "Juniper").unwrap();
        saver.save_people(&people);
        assert_eq!(saver.wait().trouble, None);
        assert_eq!(saver.shared.work().people_saved, people.edition());
        fails.store(true, Ordering::SeqCst);
        people.has_seen(&one, 5, 0);
        saver.save_people(&people);
        assert_eq!(saver.wait().trouble, None);
        people.rename_agent(&one, "Moss").unwrap();
        saver.save_people(&people);
        while saver.state().trouble.is_none() {
            thread::sleep(Duration::from_millis(5));
        }
        fails.store(false, Ordering::SeqCst);
        while saver.shared.work().people_saved < people.edition() {
            thread::sleep(Duration::from_millis(5));
        }
        while saver.state().trouble.is_some() {
            thread::sleep(Duration::from_millis(5));
        }
    }
}

//! The songs there are, for opening another one while dawai runs.
//!
//! The song's thread has a [`Shelf`]. What touches the disk goes through [`There`], on the thread of whoever asked: it lists,
//! opens, makes and copies. A song that's ready comes back to the song's thread in one step: see [`OpenSong::opens`].
//!
//! Nothing here writes over anything: a song is only made where nothing is.
//!
//! A song is called what its folder is called. Only the open one can have another name for a while: its folder gets that once it's
//! closed. See `follows.rs`.
//!
//! Somebody can also move the open song's folder in Finder, or rename it. See `shelf/in_finder.rs`.
//!
//! [`OpenSong::opens`]: crate::OpenSong::opens
use crate::bring_in::reason;
use crate::browser::Browser;
use crate::folder::Folder;
use crate::follows::Follows;
use crate::known::{At, KeepsIn, Known};
use crate::memory::Memory;
use crate::open_song::{ToVersion, gets_ready};
use crate::recordings::{Reader, find_in};
use crate::songs::{
    ENDS, LAST, Then, folder_name, is_last, is_partly_online, only_online, remember, why,
};
use crate::you::You;
use crate::{Kept, PERSON, picked, you};
use link::{CantPick, InFolder, RecentSong};
use song::saving::{self, Above, Note, Opened, Place, Samples, Trouble};
use song::{By, Id, Song, Step, Who, folders};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};
use tools::{Because, Cant, Listed, No, Other, Songs, check_name, check_new_name};

mod bins;
mod for_agents;
mod in_finder;
mod renames;
mod save_as;

pub(crate) use for_agents::ForAgents;
pub(crate) use in_finder::InFinder;
pub(crate) use save_as::SavingAs;

/// What a new song is called until the person says.
const NEW: &str = "New song";

const NO_FOLDER: &str = "dawai was started with one song and no folder for others";

/// How many songs of one name can wait for a folder of that name. It's only ever one or two.
const MOST_WAITING: usize = 20;

/// What every song needs that's opened here.
pub struct Shelf {
    /// Where new ones are made, and what's listed. None if dawai was given only one song, and no folder of songs.
    songs: Option<PathBuf>,
    /// None if dawai was given only one song.
    follows: Option<Follows>,
    known: Arc<Known>,
    /// Which of those is open, by its place there. The thread that saves it changes that in a "Save as".
    open: Arc<AtomicUsize>,
    taken: Arc<Mutex<Taken>>,
    /// How many bytes the recordings of one song may take.
    memory: u64,
    /// Says whether the person has changed their name.
    person: Kept,
    places: Arc<Mutex<Places>>,
    /// What somebody did with the open song's folder in Finder, until the song's thread takes it.
    in_finder: Arc<Mutex<InFinder>>,
}

/// The names that the song that's open can't have, because something beside its folder has them. So the song's thread can tell
/// without the disk. It's as the disk was when it was last looked at, and a folder never follows onto anything all the same.
struct Taken {
    /// The place of the song they're about.
    by: usize,
    names: Vec<String>,
}

/// Says in dawai's own folder which song was open last. Whoever has this can rename a song's folder, so it's also taken to look
/// which there are. Never on the song's thread, except to quit.
struct Places {
    kept: Kept,
    /// Which of the songs since dawai started that was.
    newest: u64,
}

/// What came of closing the song before, each with what went wrong in a sentence.
pub(crate) struct Closed {
    pub remembered: Result<(), String>,
    /// Whether its folder has its name now.
    pub followed: Result<(), String>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    /// `songs`: the person's folder of songs, if dawai was given one. `open`: where the song is that's open. `own`: dawai's own folder.
    /// It looks what's beside that song, so not on the song's thread.
    pub fn new(songs: Option<PathBuf>, open: Place, own: &Folder, memory: u64) -> Shelf {
        let follows = songs.clone();
        let follows = follows.map(|songs| Follows::new(songs, own.keeps(LAST)));
        let names = match follows {
            Some(_) => names_beside(&open.at()).unwrap_or_default(),
            None => vec![],
        };
        let known = Arc::new(Known::kept(songs.clone(), own));
        let open = known.opens(At::Open(open), None);
        known.save();
        Shelf {
            songs,
            follows,
            known,
            open: Arc::new(AtomicUsize::new(open)),
            taken: Arc::new(Mutex::new(Taken { by: open, names })),
            memory,
            person: own.keeps(PERSON),
            places: Arc::new(Mutex::new(Places {
                kept: own.keeps(LAST),
                newest: 0,
            })),
            in_finder: Arc::default(),
        }
    }

    /// The person's folder of songs, if dawai was given one.
    pub fn songs_folder(&self) -> Option<&Path> {
        self.songs.as_deref()
    }

    /// The songs and folders by number, for what the Mac app brings.
    pub fn known(&self) -> Arc<Known> {
        self.known.clone()
    }

    /// The place of the open song. It's the same one whenever that's open, until dawai stops.
    pub(crate) fn open(&self) -> usize {
        self.open.load(Ordering::SeqCst)
    }

    /// What the open song's own folder is called.
    pub(crate) fn folder_name(&self) -> String {
        folder_name(&self.known.at(self.open()))
    }

    /// What the folder is called that the open song is in.
    pub(crate) fn lies_in(&self) -> String {
        self.known.lies_in(self.open())
    }

    /// What the song in this place is called in the list. `name`: what the open one calls itself now.
    pub(crate) fn called(&self, place: usize, name: &str) -> String {
        self.known.called(place, self.open(), name)
    }

    /// The names the open song can't have.
    pub(crate) fn taken(&self) -> Vec<String> {
        lock(&self.taken).names.clone()
    }

    /// `name`: what the open song calls itself now. `copies`: that song, what it was opened with, and its newest change, if it's
    /// to be copied.
    pub fn there(&self, name: &str, copies: Option<(Song, Samples, u64)>) -> There {
        There {
            songs: self.songs.clone(),
            follows: self.follows.clone(),
            known: self.known.clone(),
            open: self.open(),
            name: name.into(),
            taken: self.taken.clone(),
            memory: self.memory,
            person: self.person.clone(),
            places: self.places.clone(),
            copies,
        }
    }

    /// This one is open from now on. `instead`: as in [`Ready`]. `name`: what the one before calls itself.
    ///
    /// Gives what's left to do once that one is closed: remembering this one, and then giving the folder of the one before its
    /// name. It's told whether the one before was closed well: if not, its folder stays as it is. It waits for the disk, so not on
    /// the song's thread.
    pub(crate) fn opens(
        &mut self,
        open: Place,
        instead: Option<usize>,
        name: &str,
        run: u64,
    ) -> impl FnOnce(bool) -> Closed + Send + use<> {
        let before = self.open();
        self.known.closes(before, name);
        let was = self.known.place(before);
        let (was_at, at) = (self.known.at(before), open.at());
        let number = self.known.opens(At::Open(open.clone()), instead);
        // Whoever still hears of the song before keeps the one it had.
        self.open = Arc::new(AtomicUsize::new(number));
        {
            // Until the disk has been looked at, which is right after the one before is closed.
            let mut taken = lock(&self.taken);
            taken.by = number;
            match self.follows.is_some() && was_at.parent() == at.parent() {
                true => taken.names.extend([name.into(), folder_name(&was_at)]),
                false => taken.names.clear(),
            }
            let own = folder_name(&at);
            taken.names.retain(|name| *name != own);
        }
        let (known, taken) = (self.known.clone(), self.taken.clone());
        let (follows, places) = (self.follows.clone(), self.places.clone());
        let name = name.to_string();
        move |is_closed| {
            let mut places = lock(&places);
            // Where it is by now.
            let at = open.at();
            // Yet another can have been opened since.
            let remembered = match places.newest < run {
                true => remember(&places.kept, &at).map_err(|why| {
                    format!("dawai can't remember which song was open last: {why}.")
                }),
                false => Ok(()),
            };
            if remembered.is_ok() {
                places.newest = places.newest.max(run);
            }
            // Somebody can have given it another name by its number, between its closing and this. Then it keeps that.
            let now_at = known.at(before);
            let went = match (&follows, &was) {
                (Some(follows), Some(was)) if is_closed && now_at == was.at() => {
                    follows.closed(was, &name)
                }
                _ => Ok(now_at),
            };
            known.closed(before, went.as_deref().ok());
            known.save();
            if follows.is_some() {
                looks_beside(&taken, number, &at);
            }
            Closed {
                remembered,
                followed: went.map(drop),
            }
        }
    }

    /// dawai is quitting, and the song is closed well: its folder gets its name. If something has hung since long before, such as a
    /// disk that's gone, it's left at that after this moment, and the folder follows when the song is next opened.
    pub(crate) fn quits(&self, name: &str, until: Instant) {
        let Some(places) = lock_by(&self.places, until) else {
            return;
        };
        let Some(place) = self.known.place(self.open()) else {
            return;
        };
        let at = place.at();
        // Somebody moved it, and that couldn't be written down yet.
        if place.is_here() && !is_last(&places.kept, &at).unwrap_or(true) {
            let _ = remember(&places.kept, &at);
        }
        let Some(follows) = &self.follows else {
            return;
        };
        // Nobody is left to tell why it couldn't. The next opening does.
        if let Ok(now) = follows.closed(&place, name) {
            self.known.closed(self.open(), Some(&now));
            self.known.save();
        }
    }
}

/// Nothing if somebody else still has it then.
fn lock_by<T>(what: &Mutex<T>, until: Instant) -> Option<MutexGuard<'_, T>> {
    loop {
        match what.try_lock() {
            Ok(locked) => return Some(locked),
            Err(TryLockError::Poisoned(locked)) => return Some(locked.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() >= until => return None,
            Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(2)),
        }
    }
}

/// One that's ready. It's saved where it is as soon as it's open.
pub struct Ready {
    pub opened: Opened,
    pub reader: Reader,
    /// Its notes say already that the folder of the song before won't get its name.
    pub is_told: bool,
    /// The place of the one that it takes the place of among the newest songs: the same song, which somebody had moved.
    pub instead: Option<usize>,
    /// The version of it that it's to be opened at.
    pub(crate) at_version: Option<ToVersion>,
}

/// The songs as they were when it was asked for, on any thread but the song's.
pub struct There {
    songs: Option<PathBuf>,
    follows: Option<Follows>,
    known: Arc<Known>,
    /// The place of the open one, and what it calls itself.
    open: usize,
    name: String,
    taken: Arc<Mutex<Taken>>,
    memory: u64,
    person: Kept,
    places: Arc<Mutex<Places>>,
    copies: Option<(Song, Samples, u64)>,
}

/// The names that are taken beside this song's folder: of songs, and of whatever else ends like one.
fn names_beside(at: &Path) -> io::Result<Vec<String>> {
    match at.parent() {
        Some(folder) => names_but(folder, Some(at)),
        None => Ok(vec![]),
    }
}

/// Those in this folder, but for this one's.
fn names_but(folder: &Path, this: Option<&Path>) -> io::Result<Vec<String>> {
    let this = this.and_then(Path::file_name);
    let mut names = vec![];
    for file in fs::read_dir(folder)? {
        let path = file?.path();
        let is_this = this.is_some() && path.file_name() == this;
        if !is_this && path.extension().is_some_and(|ends| ends == ENDS) {
            names.push(folder_name(&path));
        }
    }
    Ok(names)
}

/// What an ordinary folder is called, with whatever comes after a dot.
fn last_part(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or_default();
    name.to_string_lossy().into()
}

/// What goes to a window, an agent or the log has no path in it. Neither one of something else in the same folder: a song's own
/// folder can just have got another name.
fn without_path(text: &str, at: &Path) -> String {
    let name = format!("“{}”", folder_name(at));
    let text = text.replace(&*at.to_string_lossy(), &name);
    match at.parent().filter(|folder| folder.parent().is_some()) {
        Some(folder) => text.replace(&format!("{}/", folder.to_string_lossy()), ""),
        None => text,
    }
}

/// The system says that there's nothing. After any other error there may be something.
fn is_nowhere(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn is_not_there(no: &picked::Cant) -> bool {
    match no {
        picked::Cant::May(why) => *why == CantPick::NotThere,
        picked::Cant::Disk(e) => is_nowhere(e),
    }
}

fn because(because: saving::Because) -> Because {
    use saving::Because as Of;
    match because {
        Of::NoFolder => Because::NotThere,
        Of::InUse => Because::InUse,
        Of::Newer => Because::Newer,
        Of::NoSong | Of::Damaged => Because::Damaged,
        Of::NotAllowed => Because::NotAllowed,
        Of::Unreadable | Of::CantSave => Because::Failed,
    }
}

/// Neither the song's folder nor one that it's in has gone or become a link since. That would lead to what nobody picked.
fn is_no_link(at: &Path) -> Result<(), Cant> {
    for folder in at.ancestors() {
        match fs::symlink_metadata(folder) {
            Ok(there) if !there.is_symlink() => {}
            // What comes next says what's wrong.
            Err(e) if !is_nowhere(&e) => break,
            _ => return Err(not_there(&folder_name(at))),
        }
    }
    Ok(())
}

/// The same words for a song and for a folder.
fn not_there(name: &str) -> Cant {
    let said = format!(
        "“{name}” can't be found. It may have been moved or renamed, or its disk isn't connected."
    );
    Cant::because(Because::NotThere, &said)
}

/// What `saving` says then, at the end.
const MAY_NOT_WRITE: &str = "dawai isn't allowed to write there";

fn may_not_write(folder: &str, why: String) -> Cant {
    let said = format!(
        "The Mac doesn't let dawai keep a song in “{folder}”. Look in System Settings under Privacy & Security, and at who may change that folder. Or choose another one."
    );
    Cant {
        why,
        said: Some(said),
        because: Some(Because::NotAllowed),
    }
}

/// Why no song can go in this folder.
fn cant_keep_in(folder: &str, no: picked::Cant) -> Cant {
    match no {
        no if is_not_there(&no) => not_there(folder),
        picked::Cant::May(why) => {
            let (wrong, fix) = why.says();
            Cant::because(Because::NotAllowed, &format!("{wrong}. {fix}"))
        }
        picked::Cant::Disk(e) if e.kind() == ErrorKind::PermissionDenied => {
            may_not_write(folder, MAY_NOT_WRITE.into())
        }
        picked::Cant::Disk(e) => {
            let why = reason(&e);
            Cant::because(Because::Failed, &format!("“{folder}” can't be read: {why}"))
        }
    }
}

/// `of`: what the song is called that there's to be another one of. If that ends with a number, the next ones follow on it.
fn free_name(of: Option<&str>, taken: &[String]) -> String {
    let is_free = |name: &str| check_new_name(name, taken.iter().map(String::as_str)).is_ok();
    // A long name makes room for the number.
    let numbered = |base: &str, n: usize| {
        let mut base = base.to_string();
        loop {
            let name = format!("{base} {n}");
            if check_name(&name).is_ok() {
                return Some(name);
            }
            base.pop()?;
            base.truncate(base.trim_end().len());
        }
    };
    // Each name that's taken can have one of the numbers.
    let next = |base: &str, from: usize| {
        let mut all = (from..=from + taken.len()).filter_map(|n| numbered(base, n));
        all.find(|name| is_free(name))
    };
    let after = |of: &str| {
        let (base, n) = counted(of).unwrap_or((of, 1));
        next(base, n + 1)
    };
    let of = of.filter(|of| check_name(of).is_ok());
    if let Some(name) = of.and_then(after) {
        return name;
    }
    match is_free(NEW) {
        true => NEW.into(),
        false => next(NEW, 2).unwrap_or_default(),
    }
}

/// `Rain` and 2 for `Rain 2`. Nothing if it doesn't end with a count, such as `Area 051`.
fn counted(name: &str) -> Option<(&str, usize)> {
    let (base, n) = name.rsplit_once(' ')?;
    let is_count = n.len() < 6 && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit());
    let n = n.parse().ok().filter(|_| is_count)?;
    Some((base.trim_end(), n))
}

/// If the folder can't be read, what was known stays. Nor does it change once yet another song is open.
fn looks_beside(taken: &Mutex<Taken>, number: usize, at: &Path) {
    let Ok(names) = names_beside(at) else {
        return;
    };
    let mut taken = lock(taken);
    if taken.by == number {
        taken.names = names;
    }
}

impl There {
    fn open_at(&self) -> PathBuf {
        self.known.at(self.open)
    }

    fn songs(&self) -> Result<&Path, String> {
        let songs = self.songs.as_deref();
        songs.ok_or_else(|| NO_FOLDER.into())
    }

    /// What the open song calls itself.
    pub(crate) fn open_name(&self) -> &str {
        &self.name
    }

    /// The newest songs, and the folder used last with its number. No disk is touched.
    pub(crate) fn recent(&self) -> (Vec<RecentSong>, Option<(u64, String)>) {
        self.known.recent(self.open, &self.name)
    }

    /// Where the song with this number is, if it's one to open. No disk is touched.
    pub(crate) fn numbered(&self, number: u64) -> Result<PathBuf, No> {
        let (place, one) = self.known.song(number).ok_or_else(|| {
            let wrong = "That song isn't in the list any more. Look again in its folder";
            No::Cant(Cant::because(Because::NotThere, wrong))
        })?;
        if place == self.open {
            return Err(No::IsOpen(self.name.clone()));
        }
        // Another song is there, and that isn't the one that was meant.
        match one.is_gone {
            true => Err(No::Cant(not_there(&folder_name(&one.at())))),
            false => Ok(one.at()),
        }
    }

    /// Opens the song with this number. `instead`: the number of one, see [`Ready`]. `version`: the one that it's to be opened at, and
    /// who wants that. If that one can't be, the song is opened all the same.
    pub(crate) fn opens_number(
        &self,
        number: u64,
        instead: Option<u64>,
        version: Option<(u64, &You)>,
    ) -> Result<Other, No> {
        let at = self.numbered(number)?;
        is_no_link(&at).map_err(No::Cant)?;
        let instead = instead.and_then(|number| self.known.song(number));
        let instead = instead.map(|(place, _)| place);
        self.opens_at(&at, instead, version).map_err(No::Cant)
    }

    fn opens_at(
        &self,
        asked: &Path,
        instead: Option<usize>,
        version: Option<(u64, &You)>,
    ) -> Result<Other, Cant> {
        let was_at = folders::ours(asked).map_err(|why| without_path(&why, asked))?;
        // Before anything is locked, so a disk that hangs here holds up nobody else.
        if is_partly_online(&was_at, folders::is_only_online) {
            let said = only_online(&was_at, Then::Open);
            return Err(Cant::because(Because::OnlyOnline, &said));
        }
        let opened = match &self.follows {
            Some(follows) => {
                let _places = lock(&self.places);
                follows.opens(was_at.clone(), &self.person)
            }
            None => you::open_song(&was_at, &self.person).map(|opened| (opened, was_at.clone())),
        };
        let (mut opened, at) = opened.map_err(|cant| Cant {
            why: without_path(&cant.details, &was_at),
            because: Some(because(cant.because)),
            said: Some(without_path(&why(&was_at, cant, Then::Open).said, &was_at)),
        })?;
        // It's the same song, also if its folder has just got its name.
        self.known.moved(&was_at, &at);
        let at_version = version.map(|(number, you)| gets_ready(&mut opened, number, you));
        Ok(self.ready(opened, None, instead, at_version)?)
    }

    /// The folder that a new song is to go in, and where that really is. Nothing is made. `at`: None for the one used last, or for
    /// the songs folder if that isn't there.
    fn folder(
        &self,
        at: Option<InFolder>,
        browser: Option<&Browser>,
    ) -> Result<(KeepsIn, PathBuf), Cant> {
        let unknown = || {
            let wrong = "dawai doesn't know that folder any more. Choose it again";
            Cant::because(Because::NotThere, wrong)
        };
        let folder = match at {
            None => self.known.last_folder(),
            Some(InFolder::SaveIn(number)) => Some(self.known.folder(number).ok_or_else(unknown)?),
            Some(InFolder::InFiles { folder, inner }) => {
                let folder = browser.and_then(|browser| browser.for_songs(folder, inner));
                let folder = folder.ok_or_else(unknown)?;
                Some(match &self.songs {
                    Some(songs) if songs == folder.path() => KeepsIn::Songs(songs.clone()),
                    _ => KeepsIn::Chosen(Arc::new(folder)),
                })
            }
        };
        let folder = folder.ok_or_else(|| NO_FOLDER.to_string())?;
        let chosen = match &folder {
            KeepsIn::Songs(songs) => {
                let songs = songs.clone();
                return Ok((folder, songs));
            }
            KeepsIn::Chosen(chosen) => chosen,
        };
        match (chosen.may_be_written(), at, &self.songs) {
            (Ok(real), ..) if self.known.is_dawais_own(&real) => {
                let own = picked::Cant::May(CantPick::DawaisOwn);
                Err(cant_keep_in(chosen.name(), own))
            }
            (Ok(real), ..) => Ok((folder, real)),
            // Its disk is gone, or it has another name.
            (Err(no), None, Some(songs)) if is_not_there(&no) => {
                Ok((KeepsIn::Songs(songs.clone()), songs.clone()))
            }
            (Err(no), ..) => Err(cant_keep_in(chosen.name(), no)),
        }
    }

    /// The names that no new song can have in this folder. The open one keeps its own there, and not the one its folder still has.
    fn names_in(&self, folder: &Path) -> Result<Vec<String>, Cant> {
        let open = self.open_at();
        let is_beside = self.follows.is_some() && open.parent() == Some(folder);
        let mut names = match names_but(folder, is_beside.then_some(&*open)) {
            Ok(names) => names,
            // The songs folder, before there's a song in it. One that was chosen has just been looked at.
            Err(e) if is_nowhere(&e) => vec![],
            Err(e) => return Err(cant_keep_in(&folder_name(folder), e.into())),
        };
        if is_beside {
            names.push(self.name.clone());
        }
        Ok(names)
    }

    /// Whether a new song can have this name in this folder, as far as the disk says now.
    pub(crate) fn may_make(
        &self,
        name: &str,
        at: Option<InFolder>,
        browser: Option<&Browser>,
    ) -> Result<(), No> {
        let (_, real) = self.folder(at, browser).map_err(No::Cant)?;
        let names = self.names_in(&real).map_err(No::Cant)?;
        check_new_name(name, names.iter().map(String::as_str))
    }

    /// An empty song in this folder, which is the one used last from then on.
    pub(crate) fn makes_in(
        &self,
        name: &str,
        at: Option<InFolder>,
        browser: Option<&Browser>,
    ) -> Result<Other, No> {
        self.may_make(name, at, browser)?;
        let makes = || -> Result<Other, Cant> {
            // Once more, right before it's made.
            let (folder, real) = self.folder(at, browser)?;
            let made = self.made(self.place(&real, name)?, name)?;
            self.known.keeps_in(&folder);
            Ok(made)
        };
        makes().map_err(No::Cant)
    }

    /// Only the songs folder is ever made. One that a person chose can be on a disk that's gone.
    fn above(&self, at: &Path) -> Above {
        match self.songs.as_deref() == at.parent() {
            true => Above::IsMade,
            false => Above::HasToBeThere,
        }
    }

    fn made(&self, at: PathBuf, name: &str) -> Result<Other, Cant> {
        let song = named(Song::new(translator::nodes()), name)?;
        let opened = saving::make_in(&at, song, self.above(&at)).map_err(|why| {
            let why = without_path(&why, &at);
            match at.parent() {
                // Its disk went right before.
                Some(folder) if !folder.exists() => not_there(&last_part(folder)),
                Some(folder) if why.ends_with(MAY_NOT_WRITE) => {
                    may_not_write(&last_part(folder), why)
                }
                _ => why.into(),
            }
        })?;
        self.known.made(&at);
        Ok(self.ready(opened, None, None, None)?)
    }

    /// A copy of the open song, in this folder.
    fn copies_to(
        &self,
        folder: &Path,
        name: &str,
        goes_on: &dyn Fn() -> bool,
    ) -> Result<Other, String> {
        let (song, samples, newest) = self.copies.as_ref().ok_or("there's no song to copy")?;
        let at = self.place(folder, name)?;
        let song = named(song.clone(), name)?;
        let opened = saving::copy(&at, song, samples, self.above(&at), goes_on);
        let opened = opened.map_err(|why| without_path(&why, &at))?;
        self.known.made(&at);
        self.ready(opened, Some(*newest), None, None)
    }

    /// A name that's free in this folder, and what the folder is called. `save_as`: for another one of the open song.
    pub(crate) fn free_name(
        &self,
        save_as: bool,
        at: Option<InFolder>,
        browser: Option<&Browser>,
    ) -> Result<(String, String), No> {
        let (_, real) = self.folder(at, browser).map_err(No::Cant)?;
        let mut names = self.names_in(&real).map_err(No::Cant)?;
        if save_as {
            // Also in another folder, so that no two are called the same by accident.
            names.push(self.name.clone());
        }
        let of = save_as.then_some(&*self.name);
        Ok((free_name(of, &names), last_part(&real)))
    }

    /// A folder in this one that isn't there yet, for a song with a name that no other has there. If the open song was called that
    /// until now, its folder still is. Then this one's gets a number, and its name once both are closed.
    fn place(&self, songs: &Path, name: &str) -> Result<PathBuf, String> {
        let folder = |name: &str| songs.join(format!("{name}.{ENDS}"));
        let ours = |at: &Path| folders::ours(at).map_err(|why| without_path(&why, at));
        // Also a link that leads to where nothing is yet, or the song would be made there.
        let there = |at: &Path| match fs::symlink_metadata(at) {
            Ok(there) => Ok(Some((there.dev(), there.ino()))),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("“{}” can't be looked at: {e}", folder_name(at))),
        };
        let at = folder(name);
        let Some(its) = there(&at)? else {
            return ours(&at);
        };
        if self.follows.is_some() && there(&self.open_at())? == Some(its) {
            for n in 2..=MOST_WAITING {
                let at = folder(&format!("{name} {n}"));
                if there(&at)?.is_none() {
                    return ours(&at);
                }
            }
        }
        Err(format!(
            "there's already something called “{name}” in that folder"
        ))
    }

    fn ready(
        &self,
        mut opened: Opened,
        made_after: Option<u64>,
        instead: Option<usize>,
        at_version: Option<ToVersion>,
    ) -> Result<Other, String> {
        let wont = self.follows.as_ref();
        let wont = wont.and_then(|follows| follows.wont(&self.open_at(), &self.name));
        let is_told = wont.is_some();
        let wont = wont.map(|says| Note::new(Trouble::Other, says));
        opened.notes.extend(wont);
        let reader = Reader::start(Memory::new(self.memory), find_in(opened.samples.clone()))?;
        let notes = opened.notes.iter().map(|note| note.says.clone()).collect();
        Ok(Other {
            notes,
            made_after,
            song: Box::new(Ready {
                opened,
                reader,
                is_told,
                instead,
                at_version,
            }),
        })
    }
}

impl Songs for There {
    fn all(&self) -> Result<Vec<Listed>, String> {
        // So that no folder gets another name meanwhile.
        let _places = lock(&self.places);
        let songs = self.songs.as_deref();
        let in_folder = songs.map_or(Ok(vec![]), songs_in)?;
        let been = self.known.were_open();
        if self.follows.is_some() {
            looks_beside(&self.taken, self.open, &self.open_at());
        }
        // From outside.
        let others = in_folder.into_iter();
        let others = others.filter(|at| been.iter().all(|(_, one)| one.at() != *at));
        let others = others.map(|at| Listed {
            name: folder_name(&at),
            at,
            is_open: false,
            known_as: None,
        });
        let mut all: Vec<Listed> = others.collect();
        for (place, one) in been {
            let at = one.at();
            // One that somebody has renamed in Finder is there by its new name. One from elsewhere stays, and opening it says so.
            let is_ours = songs.is_some() && at.parent() == songs;
            let is_open = place == self.open;
            if is_ours && !is_open && is_gone(&at) {
                continue;
            }
            all.push(Listed {
                name: self.known.called(place, self.open, &self.name),
                at,
                is_open,
                known_as: None,
            });
        }
        all.sort_by_cached_key(|one| (one.name.to_lowercase(), one.name.clone()));
        Ok(all)
    }

    fn opens(&self, at: &Path) -> Result<Other, No> {
        self.opens_at(at, None, None).map_err(No::Cant)
    }

    fn makes(&self, name: &str) -> Result<Other, No> {
        let make = || self.made(self.place(self.songs()?, name)?, name);
        make().map_err(No::Cant)
    }

    fn copies(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Other, No> {
        let songs = self.songs().map_err(|why| No::Cant(why.into()))?;
        let copied = self.copies_to(songs, name, goes_on);
        copied.map_err(|why| No::Cant(why.into()))
    }
}

fn is_gone(at: &Path) -> bool {
    fs::symlink_metadata(at).is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

/// Every song in the folder, by where it really is. One that's a link to elsewhere is there too.
fn songs_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let couldnt = |e: io::Error| format!("the songs folder can't be read: {e}");
    let files = match fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
        files => files.map_err(couldnt)?,
    };
    let mut all = vec![];
    for file in files {
        let at = file.map_err(couldnt)?.path();
        // A name that isn't text couldn't be passed back.
        let name = at.file_name().and_then(|name| name.to_str());
        let is_named = name.is_some_and(|name| !name.starts_with('.'));
        if !is_named || at.extension().is_none_or(|ends| ends != ENDS) || !saving::is_song(&at) {
            continue;
        }
        // Not if it leads into another app's folder.
        if let Ok(at) = folders::ours(&at)
            && !all.contains(&at)
        {
            all.push(at);
        }
    }
    Ok(all)
}

/// How it got its name isn't in its history, because that begins once it's in its folder.
fn named(mut song: Song, name: &str) -> Result<Song, String> {
    let steps = vec![Step::set(Id::SONG, "name", name.to_string())];
    let done = song.edit(steps, By::new(&Who::new("dawai"), 0, 1));
    done.map_err(|why| format!("a song can't have this name: {why:?}"))?;
    Ok(song)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_name_is_one_that_nobody_has() {
        let of = |of, taken: &[&str]| {
            let taken: Vec<String> = taken.iter().map(|name| name.to_string()).collect();
            free_name(of, &taken)
        };
        assert_eq!(of(None, &[]), "New song");
        assert_eq!(of(None, &["new SONG", "New song 2", "Rain"]), "New song 3");
        assert_eq!(of(Some("Rain"), &["Rain"]), "Rain 2");
        assert_eq!(of(Some("Rain 2"), &["Rain 2", "Rain 3"]), "Rain 4");
        assert_eq!(of(Some("Area 051"), &["Area 051"]), "Area 051 2");
        assert_eq!(of(Some("808"), &["808"]), "808 2");
        // What can't be a name isn't one to go on from.
        assert_eq!(of(Some("a/b"), &[]), "New song");
        assert_eq!(of(Some(" "), &["New song"]), "New song 2");
        let long = "é".repeat(80);
        let next = of(Some(&long), &[long.as_str()]);
        assert_eq!(next, format!("{} 2", "é".repeat(78)));
    }

    #[test]
    fn no_error_has_a_path_in_it() {
        let at = Path::new("/home/Album/Rain.dawai");
        let without = |text| without_path(text, at);
        assert_eq!(without("no /home/Album/Rain.dawai"), "no “Rain”");
        assert_eq!(without("no /home/Album/Snow.dawai"), "no Snow.dawai");
    }
}

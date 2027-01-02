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
//! [`OpenSong::opens`]: crate::OpenSong::opens
use crate::folder::Folder;
use crate::follows::Follows;
use crate::memory::Memory;
use crate::recordings::{Reader, find_in};
use crate::songs::{ENDS, LAST, Then, folder_name, remember, why};
use crate::{Kept, PERSON, you};
use song::saving::{self, Note, Opened, Samples, Trouble};
use song::{By, Id, Song, Step, Who, folders};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread;
use std::time::{Duration, Instant};
use tools::{Cant, Listed, Other, Songs};

/// How many songs of one name can wait for a folder of that name. It's only ever one or two.
const MOST_WAITING: usize = 20;

/// What every song needs that's opened here.
pub struct Shelf {
    /// Where new ones are made, and what's listed. None if dawai was given only one song, and no folder of songs.
    songs: Option<PathBuf>,
    /// None if dawai was given only one song.
    follows: Option<Follows>,
    been: Been,
    /// Which of those is open.
    open: usize,
    taken: Arc<Mutex<Taken>>,
    /// How many bytes the recordings of one song may take.
    memory: u64,
    /// Says whether the person has changed their name.
    person: Kept,
    places: Arc<Mutex<Places>>,
}

/// Every song that has been open since dawai started, each once, wherever it is. Its number here stays the same when its folder
/// gets another name. It's only locked for a moment, never while the disk is asked: the song's thread needs it too.
type Been = Arc<Mutex<Vec<One>>>;

#[derive(Clone)]
struct One {
    at: PathBuf,
    /// What it calls itself, while it's being closed. Its folder may not have that name yet.
    closing_as: Option<String>,
}

/// The names that the song that's open can't have, because something beside its folder has them. So the song's thread can tell
/// without the disk. It's as the disk was when it was last looked at, and a folder never follows onto anything all the same.
struct Taken {
    /// The number of the song they're about.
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
    /// `songs`: the person's folder of songs, if dawai was given one. `open`: the song that's open. `own`: dawai's own folder.
    /// It looks what's beside that song, so not on the song's thread.
    pub fn new(songs: Option<PathBuf>, open: PathBuf, own: &Folder, memory: u64) -> Shelf {
        let follows = songs.clone();
        let follows = follows.map(|songs| Follows::new(songs, own.keeps(LAST)));
        let names = match follows {
            Some(_) => names_beside(&open).unwrap_or_default(),
            None => vec![],
        };
        let one = One {
            at: open,
            closing_as: None,
        };
        Shelf {
            songs,
            follows,
            been: Arc::new(Mutex::new(vec![one])),
            open: 0,
            taken: Arc::new(Mutex::new(Taken { by: 0, names })),
            memory,
            person: own.keeps(PERSON),
            places: Arc::new(Mutex::new(Places {
                kept: own.keeps(LAST),
                newest: 0,
            })),
        }
    }

    /// The person's folder of songs, if dawai was given one.
    pub fn songs_folder(&self) -> Option<&Path> {
        self.songs.as_deref()
    }

    /// The number of the open song. It's the same one whenever that's open, until dawai stops.
    pub(crate) fn open(&self) -> usize {
        self.open
    }

    fn at(&self) -> PathBuf {
        lock(&self.been)[self.open].at.clone()
    }

    /// What the song with this number is called in the list. `name`: what the open one calls itself now.
    pub(crate) fn called(&self, number: usize, name: &str) -> String {
        let one = lock(&self.been)[number].clone();
        let name = (number == self.open).then(|| name.to_string());
        called(&one, name, self.songs.as_deref())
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
            been: self.been.clone(),
            open: self.open,
            name: name.into(),
            taken: self.taken.clone(),
            memory: self.memory,
            person: self.person.clone(),
            places: self.places.clone(),
            copies,
        }
    }

    /// This one is open from now on. `name`: what the one before calls itself.
    ///
    /// Gives what's left to do once that one is closed: remembering this one, and then giving the folder of the one before its
    /// name. It's told whether the one before was closed well: if not, its folder stays as it is. It waits for the disk, so not on
    /// the song's thread.
    pub(crate) fn opens(
        &mut self,
        at: PathBuf,
        name: &str,
        run: u64,
    ) -> impl FnOnce(bool) -> Closed + Send + use<> {
        let before = self.open;
        let (was_at, number) = {
            let mut been = lock(&self.been);
            been[before].closing_as = Some(name.into());
            let number = been.iter().position(|one| one.at == at);
            if number.is_none() {
                been.push(One {
                    at: at.clone(),
                    closing_as: None,
                });
            }
            (
                been[before].at.clone(),
                number.unwrap_or_else(|| been.len() - 1),
            )
        };
        self.open = number;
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
        let (been, taken) = (self.been.clone(), self.taken.clone());
        let (follows, places) = (self.follows.clone(), self.places.clone());
        let name = name.to_string();
        move |is_closed| {
            let mut places = lock(&places);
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
            let went = match &follows {
                Some(follows) if is_closed => follows.closed(&was_at, &name),
                _ => Ok(was_at),
            };
            {
                let mut been = lock(&been);
                been[before].closing_as = None;
                if let Ok(now) = &went {
                    been[before].at.clone_from(now);
                }
            }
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
        let Some(follows) = &self.follows else {
            return;
        };
        let _places = loop {
            match self.places.try_lock() {
                Ok(places) => break places,
                Err(TryLockError::Poisoned(places)) => break places.into_inner(),
                Err(TryLockError::WouldBlock) if Instant::now() >= until => return,
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(2)),
            }
        };
        // Nobody is left to tell why it couldn't. The next opening does.
        let _ = follows.closed(&self.at(), name);
    }
}

/// One that's ready. It's saved where it is as soon as it's open.
pub struct Ready {
    pub opened: Opened,
    pub reader: Reader,
    pub at: PathBuf,
    /// Its notes say already that the folder of the song before won't get its name.
    pub is_told: bool,
}

/// The songs as they were when it was asked for, on any thread but the song's.
pub struct There {
    songs: Option<PathBuf>,
    follows: Option<Follows>,
    been: Been,
    /// The number of the open one, and what it calls itself.
    open: usize,
    name: String,
    taken: Arc<Mutex<Taken>>,
    memory: u64,
    person: Kept,
    places: Arc<Mutex<Places>>,
    copies: Option<(Song, Samples, u64)>,
}

/// `Rain` for `Rain.dawai`. For one that isn't in the songs folder, also where it is. `name`: what it calls itself, if it's open.
fn called(one: &One, name: Option<String>, songs: Option<&Path>) -> String {
    let name = name.or_else(|| one.closing_as.clone());
    let name = name.filter(|name| !name.trim().is_empty());
    let name = name.unwrap_or_else(|| folder_name(&one.at));
    match one.at.parent() {
        Some(folder) if Some(folder) != songs => format!("{name} (in {})", folder.display()),
        _ => name,
    }
}

/// The names that are taken beside this song's folder: of songs, and of whatever else ends like one.
fn names_beside(at: &Path) -> io::Result<Vec<String>> {
    let Some(folder) = at.parent() else {
        return Ok(vec![]);
    };
    let mut names = vec![];
    for file in fs::read_dir(folder)? {
        let path = file?.path();
        if path.file_name() != at.file_name() && path.extension().is_some_and(|ends| ends == ENDS) {
            names.push(folder_name(&path));
        }
    }
    Ok(names)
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
        lock(&self.been)[self.open].at.clone()
    }

    /// A folder that isn't there yet, for a song with a name that no other has. If the open song was called that until now, its
    /// folder still is. Then this one's gets a number, and its name once both are closed.
    fn place(&self, name: &str) -> Result<PathBuf, String> {
        let songs = self.songs.as_ref();
        let songs = songs.ok_or("dawai was started with one song and no folder for others")?;
        let folder = |name: &str| songs.join(format!("{name}.{ENDS}"));
        // Also a link that leads to where nothing is yet, or the song would be made there.
        let there = |at: &Path| match fs::symlink_metadata(at) {
            Ok(there) => Ok(Some((there.dev(), there.ino()))),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{} can't be looked at: {e}", at.display())),
        };
        let at = folder(name);
        let Some(its) = there(&at)? else {
            return folders::ours(&at);
        };
        if self.follows.is_some() && there(&self.open_at())? == Some(its) {
            for n in 2..=MOST_WAITING {
                let at = folder(&format!("{name} {n}"));
                if there(&at)?.is_none() {
                    return folders::ours(&at);
                }
            }
        }
        Err(format!("there's already something at {}", at.display()))
    }

    fn ready(
        &self,
        mut opened: Opened,
        at: PathBuf,
        made_after: Option<u64>,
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
                at,
                is_told,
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
        let been = lock(&self.been).clone();
        let open = &been[self.open].at;
        if self.follows.is_some() {
            looks_beside(&self.taken, self.open, open);
        }
        // From outside.
        let others = in_folder.into_iter();
        let others = others.filter(|at| been.iter().all(|one| one.at != *at));
        let others = others.map(|at| One {
            at,
            closing_as: None,
        });
        let mut all: Vec<Listed> = vec![];
        for one in been.iter().cloned().chain(others) {
            // One that somebody has renamed in Finder is there by its new name. One from elsewhere stays, and opening it says so.
            let is_ours = songs.is_some() && one.at.parent() == songs;
            if is_ours && one.at != *open && is_gone(&one.at) {
                continue;
            }
            // One that's gone, and another that got its place.
            if all.iter().any(|there| there.at == one.at) {
                continue;
            }
            let is_open = one.at == *open;
            let name = is_open.then(|| self.name.clone());
            all.push(Listed {
                name: called(&one, name, songs),
                is_open,
                at: one.at,
            });
        }
        all.sort_by_cached_key(|one| (one.name.to_lowercase(), one.name.clone()));
        Ok(all)
    }

    fn opens(&self, at: &Path) -> Result<Other, Cant> {
        let was_at = folders::ours(at)?;
        let opened = match &self.follows {
            Some(follows) => {
                let _places = lock(&self.places);
                follows.opens(was_at.clone(), &self.person)
            }
            None => you::open_song(&was_at, &self.person).map(|opened| (opened, was_at.clone())),
        };
        let (opened, at) = opened.map_err(|cant| {
            let exactly = cant.details.clone();
            Cant {
                why: exactly,
                said: Some(why(&was_at, cant, Then::Open).said),
            }
        })?;
        // It's the same song, also if its folder has just got its name.
        for one in lock(&self.been).iter_mut() {
            if one.at == was_at {
                one.at.clone_from(&at);
            }
        }
        Ok(self.ready(opened, at, None)?)
    }

    fn makes(&self, name: &str) -> Result<Other, String> {
        let at = self.place(name)?;
        let song = named(Song::new(translator::nodes()), name)?;
        self.ready(saving::make_from(&at, song)?, at, None)
    }

    fn copies(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Other, String> {
        let (song, samples, newest) = self.copies.as_ref().ok_or("there's no song to copy")?;
        let at = self.place(name)?;
        let song = named(song.clone(), name)?;
        let opened = saving::copy(&at, song, samples, goes_on)?;
        self.ready(opened, at, Some(*newest))
    }
}

fn is_gone(at: &Path) -> bool {
    fs::symlink_metadata(at).is_err_and(|e| e.kind() == ErrorKind::NotFound)
}

/// Every song in the folder, by where it really is. One that's a link to elsewhere is there too.
fn songs_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let couldnt =
        |e: io::Error| format!("the songs folder {} can't be read: {e}", folder.display());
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

//! The songs there are, for opening another one while dawai runs.
//!
//! The song's thread has a [`Shelf`]. What touches the disk goes through [`There`], on the thread of whoever asked: it lists,
//! opens, makes and copies. A song that's ready comes back to the song's thread in one step: see [`OpenSong::opens`].
//!
//! Nothing here writes over anything: a song is only made where nothing is.
//!
//! A song is called what it calls itself, also after it's renamed. Its folder keeps the name it was made with, and only counts
//! where two songs have one name, or where a song can't say its own.
//!
//! [`OpenSong::opens`]: crate::OpenSong::opens
use crate::folder::Folder;
use crate::memory::Memory;
use crate::recordings::{Reader, find_in};
use crate::songs::{ENDS, LAST, Then, folder_name, remember, why};
use crate::{Kept, PERSON, you};
use song::saving::{self, Opened, Samples};
use song::{By, Id, Song, Step, Who, folders};
use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use tools::{Cant, Listed, Other, Songs};

/// How long dawai waits at its start to hear what the other songs are called. Only a disk that hangs takes this long.
const FIRST_LOOK: Duration = Duration::from_secs(2);

/// The most folders of one name, each with a number.
const MOST_FOLDERS: usize = 1_000;

/// Where each song is, and what it calls itself.
type Names = Vec<(PathBuf, String)>;

/// What every song needs that's opened here.
pub struct Shelf {
    /// Where new ones are made, and what's listed. None if dawai was given only one song, and no folder of songs.
    songs: Option<PathBuf>,
    /// Every song that has been open since dawai started, each once, wherever it is. The last one is open now.
    open: Vec<PathBuf>,
    /// The songs as they were last looked at, so the song's thread can tell whether a name is taken without the disk. What it
    /// says of the open one may be old.
    names: Arc<Mutex<Names>>,
    /// How many bytes the recordings of one song may take.
    memory: u64,
    /// Says whether the person has changed their name.
    person: Kept,
    remembers: Arc<Mutex<Remembers>>,
}

/// Says in dawai's own folder which song was open last.
struct Remembers {
    kept: Kept,
    /// Which of the songs since dawai started that was.
    newest: u64,
}

impl Shelf {
    /// `songs`: the person's folder of songs, if dawai was given one. `open`: the song that's open. `own`: dawai's own folder.
    /// It looks what the songs are called, so not on the song's thread.
    pub fn new(songs: Option<PathBuf>, open: PathBuf, own: &Folder, memory: u64) -> Shelf {
        let open = vec![open];
        let names = Arc::default();
        let (tell, told) = channel();
        let look = looks(songs.clone(), open.clone(), &names);
        // Without a thread, or with a disk that hangs, dawai starts all the same.
        let _ = thread::Builder::new().name("songs".into()).spawn(move || {
            look();
            let _ = tell.send(());
        });
        let _ = told.recv_timeout(FIRST_LOOK);
        Shelf {
            songs,
            open,
            names,
            memory,
            person: own.keeps(PERSON),
            remembers: Arc::new(Mutex::new(Remembers {
                kept: own.keeps(LAST),
                newest: 0,
            })),
        }
    }

    /// The person's folder of songs, if dawai was given one.
    pub fn songs_folder(&self) -> Option<&Path> {
        self.songs.as_deref()
    }

    /// Where the open song is.
    pub fn at(&self) -> &Path {
        self.open.last().expect("one is always open")
    }

    /// The list as it was last looked at. `name`: what the open song calls itself now.
    fn listed(&self, name: &str) -> Vec<Listed> {
        let names = lock(&self.names).clone();
        let names = with_open(names, self.at(), name);
        listed(names, self.songs.as_deref(), self.at())
    }

    /// Every song but the one that's open. `name`: what that one calls itself now.
    pub fn others(&self, name: &str) -> Vec<Listed> {
        let mut all = self.listed(name);
        all.retain(|one| !one.is_open);
        all
    }

    /// What the song that's here is called in the list. `name`: what the open one calls itself now.
    pub fn called(&self, at: &Path, name: &str) -> String {
        let one = self.listed(name).into_iter().find(|one| one.at == at);
        one.map_or_else(|| folder_name(at), |one| one.name)
    }

    /// `name`: what the open song calls itself now. `copies`: that song, what it was opened with, and its newest change, if it's
    /// to be copied.
    pub fn there(&self, name: &str, copies: Option<(Song, Samples, u64)>) -> There {
        There {
            songs: self.songs.clone(),
            open: self.open.clone(),
            name: name.into(),
            names: self.names.clone(),
            memory: self.memory,
            person: self.person.clone(),
            copies,
        }
    }

    /// This one is open from now on. Gives what remembers that, and looks again what the songs are called, for once the one before
    /// is closed. It waits for the disk, so not on the song's thread. `names`: what the one before calls itself, and this one.
    pub fn opens(
        &mut self,
        at: PathBuf,
        names: [&str; 2],
        run: u64,
    ) -> impl FnOnce() -> Result<(), String> + Send + use<> {
        {
            // They're right until that look, too.
            let mut all = lock(&self.names);
            for (at, name) in [self.at(), at.as_path()].into_iter().zip(names) {
                *all = with_open(std::mem::take(&mut *all), at, name);
            }
        }
        self.open.retain(|one| *one != at);
        self.open.push(at.clone());
        let look = looks(self.songs.clone(), self.open.clone(), &self.names);
        let remembers = self.remembers.clone();
        move || {
            look();
            let mut last = lock(&remembers);
            // Yet another can have been opened since.
            if last.newest < run {
                remember(&last.kept, &at).map_err(|why| {
                    format!("dawai can't remember which song was open last: {why}.")
                })?;
                last.newest = run;
            }
            Ok(())
        }
    }
}

/// One that's ready. It's saved where it is as soon as it's open.
pub struct Ready {
    pub opened: Opened,
    pub reader: Reader,
    pub at: PathBuf,
}

/// The songs as they were when it was asked for, on any thread but the song's.
pub struct There {
    songs: Option<PathBuf>,
    open: Vec<PathBuf>,
    /// What the open one calls itself.
    name: String,
    names: Arc<Mutex<Names>>,
    memory: u64,
    person: Kept,
    copies: Option<(Song, Samples, u64)>,
}

/// What the songs are called is only ever locked to copy it, never while the disk is asked: the song's thread needs it too.
fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the song there calls itself, or its folder's name if it can't say.
fn own_name(at: &Path) -> String {
    let name = saving::name_in(at).filter(|name| !name.trim().is_empty());
    name.unwrap_or_else(|| folder_name(at))
}

/// Every song in the folder and every one that has been open, by the disk. `open` can be outside that folder, or be gone since.
/// Then opening it says so.
fn look(songs: Option<&Path>, open: &[PathBuf]) -> Result<Names, String> {
    let mut all = songs.map_or(Ok(vec![]), songs_in)?;
    for at in open {
        if !all.contains(at) {
            all.push(at.clone());
        }
    }
    let named = all.into_iter().map(|at| {
        let name = own_name(&at);
        (at, name)
    });
    Ok(named.collect())
}

/// Looks, and keeps what it saw. If the folder can't be read, what was known stays.
fn looks(
    songs: Option<PathBuf>,
    open: Vec<PathBuf>,
    names: &Arc<Mutex<Names>>,
) -> impl FnOnce() + Send + use<> {
    let names = names.clone();
    move || {
        if let Ok(all) = look(songs.as_deref(), &open) {
            *lock(&names) = all;
        }
    }
}

/// These, with what the song that's open calls itself now: its file can be a minute behind.
fn with_open(mut names: Names, open: &Path, name: &str) -> Names {
    names.retain(|(at, _)| at != open);
    let name = match name.trim().is_empty() {
        true => folder_name(open),
        false => name.into(),
    };
    names.push((open.into(), name));
    names
}

/// The list. Each is called what it calls itself, and one that isn't in the songs folder also says where it is. If two are then
/// called the same, capitals aside, each whose folder is called something else says that too: `Rain (in Rain copy)`.
fn listed(names: Names, songs: Option<&Path>, open: &Path) -> Vec<Listed> {
    let elsewhere = |at: &Path| {
        let folder = at.parent().filter(|folder| Some(*folder) != songs);
        folder.map(Path::to_path_buf)
    };
    let shown = |at: &Path, own: &str| match elsewhere(at) {
        Some(folder) => format!("{own} (in {})", folder.display()),
        None => own.into(),
    };
    let mut so_many: HashMap<String, usize> = HashMap::new();
    for (at, own) in &names {
        *so_many.entry(shown(at, own).to_lowercase()).or_default() += 1;
    }
    let all = names.into_iter().map(|(at, own)| {
        let mut name = shown(&at, &own);
        let folder = folder_name(&at);
        if so_many[&name.to_lowercase()] > 1 && folder != own {
            let its = elsewhere(&at).unwrap_or_default().join(&folder);
            name = format!("{own} (in {})", its.display());
        }
        Listed {
            is_open: at == open,
            name,
            own,
            at,
        }
    });
    let mut all: Vec<Listed> = all.collect();
    all.sort_by_cached_key(|one| (one.name.to_lowercase(), one.name.clone()));
    all
}

impl There {
    /// A folder that isn't there yet, for a song with a name that no other has. The song in the folder of that name can be called
    /// something else since. Then this one's gets a number.
    fn place(&self, name: &str) -> Result<PathBuf, String> {
        let songs = self.songs.as_ref();
        let songs = songs.ok_or("dawai was started with one song and no folder for others")?;
        let folder = |name: &str| songs.join(format!("{name}.{ENDS}"));
        // Also a link that leads to where nothing is yet, or the song would be made there.
        let is_there = |at: &Path| match fs::symlink_metadata(at) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("{} can't be looked at: {e}", at.display())),
        };
        let at = folder(name);
        if !is_there(&at)? {
            return folders::ours(&at);
        }
        if saving::is_song(&at) {
            for n in 2..=MOST_FOLDERS {
                let at = folder(&format!("{name} {n}"));
                if !is_there(&at)? {
                    return folders::ours(&at);
                }
            }
        }
        Err(format!("there's already something at {}", at.display()))
    }

    fn ready(&self, opened: Opened, at: PathBuf, made_after: Option<u64>) -> Result<Other, String> {
        let reader = Reader::start(Memory::new(self.memory), find_in(opened.samples.clone()))?;
        let notes = opened.notes.iter().map(|note| note.says.clone()).collect();
        Ok(Other {
            notes,
            made_after,
            song: Box::new(Ready { opened, reader, at }),
        })
    }
}

impl Songs for There {
    fn all(&self) -> Result<Vec<Listed>, String> {
        let songs = self.songs.as_deref();
        let open = self.open.last().expect("one is always open");
        let all = with_open(look(songs, &self.open)?, open, &self.name);
        lock(&self.names).clone_from(&all);
        Ok(listed(all, songs, open))
    }

    fn opens(&self, at: &Path) -> Result<Other, Cant> {
        let at = folders::ours(at)?;
        let opened = you::open_song(&at, &self.person).map_err(|cant| {
            let exactly = cant.details.clone();
            Cant {
                why: exactly,
                said: Some(why(&at, &own_name(&at), cant, Then::Open).said),
            }
        })?;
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

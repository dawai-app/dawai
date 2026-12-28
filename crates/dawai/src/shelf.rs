//! The songs there are, for opening another one while dawai runs.
//!
//! The song's thread has a [`Shelf`]. What touches the disk goes through [`There`], on the thread of whoever asked: it lists,
//! opens, makes and copies. A song that's ready comes back to the song's thread in one step: see [`OpenSong::opens`].
//!
//! Nothing here writes over anything: a song is only made where nothing is.
//!
//! [`OpenSong::opens`]: crate::OpenSong::opens
use crate::folder::Folder;
use crate::memory::Memory;
use crate::recordings::{Reader, find_in};
use crate::songs::{ENDS, LAST, Then, remember, why};
use crate::{Kept, PERSON, you};
use song::saving::{self, Opened, Samples};
use song::{By, Id, Song, Step, Who, folders};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use tools::{Cant, Listed, Other, Songs};

/// What every song needs that's opened here.
pub struct Shelf {
    /// Where new ones are made, and what's listed. None if dawai was given only one song, and no folder of songs.
    songs: Option<PathBuf>,
    /// Every song that has been open since dawai started, each once, wherever it is. The last one is open now.
    open: Vec<PathBuf>,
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
    pub fn new(songs: Option<PathBuf>, open: PathBuf, own: &Folder, memory: u64) -> Shelf {
        Shelf {
            songs,
            open: vec![open],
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

    /// What the open song is called in the list.
    pub fn name(&self) -> String {
        let open = self.open.last();
        open.map_or(String::new(), |at| called(at, self.songs.as_deref()))
    }

    /// `copies`: the song that's open, what it was opened with, and its newest change, if it's to be copied.
    pub fn there(&self, copies: Option<(Song, Samples, u64)>) -> There {
        There {
            songs: self.songs.clone(),
            open: self.open.clone(),
            memory: self.memory,
            person: self.person.clone(),
            copies,
        }
    }

    /// This one is open from now on. Gives what remembers that. It writes, so not on the song's thread.
    pub fn opens(
        &mut self,
        at: PathBuf,
        run: u64,
    ) -> impl FnOnce() -> Result<(), String> + Send + use<> {
        self.open.retain(|one| *one != at);
        self.open.push(at.clone());
        let remembers = self.remembers.clone();
        move || {
            let mut last = remembers.lock().unwrap_or_else(PoisonError::into_inner);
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
    memory: u64,
    person: Kept,
    copies: Option<(Song, Samples, u64)>,
}

/// `Rain` for `Rain.dawai`. For one that isn't in the songs folder, also where it is.
fn called(at: &Path, songs: Option<&Path>) -> String {
    let name = at.file_stem().unwrap_or(at.as_os_str()).to_string_lossy();
    match at.parent() {
        Some(folder) if Some(folder) != songs => format!("{name} (in {})", folder.display()),
        _ => name.into(),
    }
}

impl There {
    fn place(&self, name: &str) -> Result<PathBuf, String> {
        let songs = self.songs.as_ref();
        let songs = songs.ok_or("dawai was started with one song and no folder for others")?;
        let at = songs.join(format!("{name}.{ENDS}"));
        // Also a link that leads to where nothing is yet, or the song would be made there.
        match fs::symlink_metadata(&at) {
            Ok(_) => Err(format!("there's already something at {}", at.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => folders::ours(&at),
            Err(e) => Err(format!("{} can't be looked at: {e}", at.display())),
        }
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
        let mut all = songs.map_or(Ok(vec![]), songs_in)?;
        // From outside, or taken away since. Then opening it says so.
        for at in &self.open {
            if !all.contains(at) {
                all.push(at.clone());
            }
        }
        let is_open = |at: &PathBuf| self.open.last() == Some(at);
        let mut all: Vec<Listed> = all
            .into_iter()
            .map(|at| Listed {
                name: called(&at, songs),
                is_open: is_open(&at),
                at,
            })
            .collect();
        all.sort_by_cached_key(|one| (one.name.to_lowercase(), one.name.clone()));
        Ok(all)
    }

    fn opens(&self, at: &Path) -> Result<Other, Cant> {
        let at = folders::ours(at)?;
        let opened = you::open_song(&at, &self.person).map_err(|cant| {
            let exactly = cant.details.clone();
            Cant {
                why: exactly,
                said: Some(why(&at, cant, Then::Open).said),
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

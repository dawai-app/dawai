//! "Save as", as far as it's about where songs are: the folder that the new one gets, and what becomes of the one before. The song goes
//! over on the thread that saves it: see `song::saving::Half`. What's done on the song's own thread is in `open_song/save_as.rs`.
use super::{
    Shelf, There, cant_keep_in, lock, looks_beside, may_not_write, not_there, without_path,
};
use crate::browser::Browser;
use crate::known::KeepsIn;
use crate::songs::folder_name;
use link::InFolder;
use song::Who;
use song::saving::{CantSaveAs, Closes, Helps, Place};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tools::{Because, Cant, No};

/// One "Save as", from when it's asked until it's done or nothing is left of it. Only one goes on at a time.
pub(crate) struct SavingAs {
    /// What the song is to be called.
    pub name: String,
    /// Who wants it.
    pub by: Who,
    /// What it was called when it went over.
    pub was: OnceLock<String>,
    is_stopped: AtomicBool,
    /// The thread that saves does the step. What somebody did with the folder in Finder is the song before's, until that's known.
    is_going: AtomicBool,
    /// Hears how far the recordings are copied, from 0 to 1.
    tells: Box<dyn Fn(f64) + Send + Sync>,
    /// How many hundredths it has told.
    told: AtomicU32,
}

impl SavingAs {
    pub fn new(name: &str, by: &Who, tells: impl Fn(f64) + Send + Sync + 'static) -> SavingAs {
        SavingAs {
            name: name.into(),
            by: by.clone(),
            was: OnceLock::new(),
            is_stopped: AtomicBool::new(false),
            is_going: AtomicBool::new(false),
            tells: Box::new(tells),
            told: AtomicU32::new(u32::MAX),
        }
    }

    /// The song stays where it is, and nothing is left of the new one. If it has gone over already, that's nothing any more.
    pub fn stops(&self) {
        self.is_stopped.store(true, Ordering::SeqCst);
    }

    pub fn is_going(&self) -> bool {
        self.is_going.load(Ordering::SeqCst)
    }

    pub fn goes(&self, is_going: bool) {
        self.is_going.store(is_going, Ordering::SeqCst);
    }
}

impl Helps for SavingAs {
    fn goes_on(&self) -> bool {
        !self.is_stopped.load(Ordering::SeqCst)
    }

    fn is_at(&self, done: f64) {
        // It's called for each piece of a file.
        let hundredths = (done * 100.0) as u32;
        if self.told.swap(hundredths, Ordering::Relaxed) != hundredths {
            (self.tells)(f64::from(hundredths) / 100.0);
        }
    }

    fn free(&self, at: &Path) -> Option<u64> {
        system::free_on_disk(at)
    }

    fn clones(&self, from: &Path, to: &Path) -> io::Result<bool> {
        system::clones(from, to)
    }

    fn gives_name(&self, from: &Path, to: &Path) -> io::Result<()> {
        gives_name(from, to, system::rename_onto_nothing)
    }
}

/// On a disk that can't look and rename in one step it's looked first, as for any new song.
fn gives_name(
    from: &Path,
    to: &Path,
    at_once: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    match at_once(from, to) {
        Err(e) if matches!(e.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput) => {
            match fs::symlink_metadata(to) {
                Ok(_) => Err(ErrorKind::AlreadyExists.into()),
                Err(e) if e.kind() == ErrorKind::NotFound => fs::rename(from, to),
                Err(e) => Err(e),
            }
        }
        went => went,
    }
}

impl There {
    /// Where a "Save as" under this name goes, and the folder that it goes in. The song isn't there before it's whole.
    pub(crate) fn saves_as_in(
        &self,
        name: &str,
        at: Option<InFolder>,
        browser: Option<&Browser>,
    ) -> Result<(Option<KeepsIn>, PathBuf), No> {
        self.may_make(name, at, browser)?;
        let place = || -> Result<_, Cant> {
            let (folder, real) = self.folder(at, browser)?;
            if let KeepsIn::Songs(songs) = &folder {
                // One that was chosen is never made.
                let made = fs::create_dir_all(songs);
                made.map_err(|e| cant_keep_in(&folder_name(songs), e.into()))?;
            }
            let at = self.place(&real, name)?;
            Ok((Some(folder), at))
        };
        place().map_err(No::Cant)
    }

    /// Why it didn't come about. `at`: where the song was to be.
    pub(crate) fn cant_save_as(&self, name: &str, at: &Path, why: CantSaveAs) -> No {
        let folder = at.parent().map(super::last_part).unwrap_or_default();
        let failed = |why: &str| No::Cant(Cant::because(Because::Failed, why));
        match why {
            CantSaveAs::Taken => No::Taken(name.into()),
            CantSaveAs::Stopped => failed("It was stopped, so nothing has changed"),
            CantSaveAs::DiskFull => failed(&format!(
                "There isn't enough room in “{folder}” for “{name}”. Make room, or choose another folder"
            )),
            CantSaveAs::NoFolder => No::Cant(not_there(&folder)),
            CantSaveAs::NotAllowed => No::Cant(may_not_write(&folder, super::MAY_NOT_WRITE.into())),
            CantSaveAs::Couldnt(why) => {
                let why = without_path(&why, at);
                failed(&format!("“{name}” couldn't be saved: {why}"))
            }
        }
    }

    /// The song has gone over to this place. `folder`: the one used last from now on, if that's another.
    pub(crate) fn has_saved_as(&self, folder: Option<&KeepsIn>, at: &Path) {
        if let Some(folder) = folder {
            self.known.keeps_in(folder);
        }
        self.known.made(at);
    }

    /// Closes the song that it came from, and gives its folder its name. Says what went wrong, in sentences. It waits for the disk, for as
    /// long as that takes.
    pub(crate) fn closes_the_one_before(
        &self,
        before: &Place,
        was: &str,
        closes: Closes,
    ) -> Vec<String> {
        let closed = closes.close().map_err(|why| {
            format!("All of “{was}” is in the song that it was saved as, but it couldn't be closed well: {why}.")
        });
        // As when another song is opened.
        let places = lock(&self.places);
        let now_at = self.known.at(self.open);
        let went = match &self.follows {
            Some(follows) if closed.is_ok() && now_at == before.at() => follows.closed(before, was),
            _ => Ok(now_at),
        };
        self.known.closed(self.open, went.as_deref().ok());
        drop(places);
        self.known.save();
        if self.follows.is_some() {
            let open = lock(&self.taken).by;
            looks_beside(&self.taken, open, &self.known.at(open));
        }
        let all = [closed, went.map(drop)];
        all.into_iter().filter_map(Result::err).collect()
    }
}

impl Shelf {
    /// The open song has gone over to another folder, and the one before was this, and called itself `was`. From here on the song can have
    /// `name`, whatever the folder before is still called.
    pub(crate) fn has_gone_over(&self, before: usize, was: &str, name: &str) {
        self.known.closes(before, was);
        lock(&self.taken).names.retain(|one| one != name);
    }

    /// It has, and the song's thread hasn't taken that yet.
    pub(crate) fn is_going_over(&self) -> bool {
        lock(&self.in_finder).gone_over.is_some()
    }
}

#[cfg(test)]
mod tests;

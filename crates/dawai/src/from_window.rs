//! A sound file that a window brings, piece by piece, over a connection of its own. Its bytes are all that dawai gets, and the
//! name it had: never where it is.
//!
//! The pieces wait in a file in the system's folder for temporary ones, which is taken out of there as soon as it's open. So
//! whatever happens, nothing of it stays. Never in the song's folder: that can be in iCloud, and what a crash left there would
//! look like part of the song. From there it comes in as an agent's file does, with [`bring_in`].
use crate::bring_in::{bring_in, fills_the_disk, no_memory, reason};
use crate::fresh::Fresh;
use crate::render::Renders;
use link::{BroughtRack, Cant, NotTaken, TakesFile};
use song::Who;
use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, Hasher};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};
use tools::{Imported, NotImported, Tries, not_imported};

/// How long closing a song waits for these at most. A disk that hangs mustn't keep the last changes from being saved.
const GOES: Duration = Duration::from_secs(2);

/// What the song's thread knows of one: what came in, once it has.
#[derive(Default)]
pub(crate) struct Came {
    pub one: OnceLock<CameIn>,
    /// The song is being closed.
    pub is_over: AtomicBool,
}

/// What's held here goes from the song's folder again with it, unless an edit used it.
pub(crate) enum CameIn {
    File(Imported),
    /// A saved rack, and its recordings.
    Rack(BroughtRack, Vec<Imported>),
}

/// Where the pieces of a file wait until all of it is here.
pub(crate) struct Passing {
    fresh: Fresh,
    folder: PathBuf,
    pieces: Option<File>,
}

impl Passing {
    pub fn new(fresh: Fresh) -> Passing {
        Passing {
            fresh,
            folder: std::env::temp_dir(),
            pieces: None,
        }
    }

    /// Looks whether there's room for so many bytes.
    pub fn begins(&mut self, bytes: u64) -> Result<(), NotImported> {
        // For this one and the copy in the song. Both folders are asked for room for both, because on a Mac two volumes can
        // share one disk.
        let both = bytes.saturating_mul(2);
        let free = [mac::free_on_disk(&self.folder), self.fresh.free_on_disk()];
        if free.into_iter().any(|free| fills_the_disk(both, free)) {
            let why = "the disk would be almost full";
            return Err(NotImported::NotCopied(why.into()));
        }
        self.pieces = Some(passing(&self.folder).map_err(not_written)?);
        Ok(())
    }

    pub fn piece(&mut self, piece: &[u8]) -> Result<(), NotImported> {
        let went = match &mut self.pieces {
            Some(pieces) => pieces.write_all(piece),
            None => Err(ErrorKind::NotFound.into()),
        };
        went.map_err(not_written)
    }

    /// All of it is here, so it comes in. `source` is the name it had, without a folder.
    pub fn read(
        &mut self,
        source: &str,
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<Imported, NotImported> {
        let gone = || not_written(ErrorKind::NotFound.into());
        let pieces = self.pieces.take().ok_or_else(gone)?;
        bring_in(pieces, source, &self.fresh, is_wanted)
    }
}

fn not_written(e: io::Error) -> NotImported {
    NotImported::NotCopied(reason(&e))
}

pub(crate) struct FromWindow {
    /// The name it had, without a folder.
    source: String,
    passing: Passing,
    came: Arc<Came>,
}

impl FromWindow {
    pub fn new(name: &str, fresh: Fresh, came: Arc<Came>) -> FromWindow {
        FromWindow {
            // As with an agent's path. What's left of it is cleaned where it's used.
            source: name.rsplit('/').next().unwrap_or_default().into(),
            passing: Passing::new(fresh),
            came,
        }
    }

    fn no(&self, why: NotImported) -> NotTaken {
        refused(&self.source, why)
    }
}

impl TakesFile for FromWindow {
    fn begins(&mut self, bytes: u64) -> Result<(), NotTaken> {
        let went = self.passing.begins(bytes);
        went.map_err(|why| self.no(why))
    }

    fn piece(&mut self, piece: &[u8]) -> Result<(), NotTaken> {
        let went = self.passing.piece(piece);
        went.map_err(|why| self.no(why))
    }

    fn read(&mut self, is_wanted: &dyn Fn() -> bool) -> Result<(), NotTaken> {
        let goes_on = || !self.came.is_over.load(Ordering::Relaxed) && is_wanted();
        let one = self.passing.read(&self.source, &goes_on);
        let one = one.map_err(|why| self.no(why))?;
        // There's only ever one, so nothing is there yet.
        let _ = self.came.one.set(CameIn::File(one));
        Ok(())
    }
}

/// Before a song is closed: nothing of a file that didn't come in stays in its folder, nor of one that only a private try has. That's
/// done on other threads, so this waits, but not for long. The windows' connections are closed too, before this or meanwhile. `works`:
/// where they're let go of.
pub(crate) fn no_more_files(
    came: BTreeMap<u64, Arc<Came>>,
    tried: HashMap<Who, Tries>,
    works: Option<&Renders>,
) {
    let has_tried = tried.values().any(|tries| !tries.holds().is_empty());
    if came.is_empty() && !has_tried {
        return;
    }
    drop(tried);
    let until = Instant::now() + GOES;
    let left: Vec<Weak<Came>> = came.values().map(Arc::downgrade).collect();
    for one in came.values() {
        one.is_over.store(true, Ordering::Relaxed);
    }
    drop(came);
    while left.iter().any(|one| one.strong_count() > 0) && Instant::now() < until {
        thread::sleep(Duration::from_millis(2));
    }
    if let Some(works) = works {
        works.when_free(|| Instant::now() < until);
    }
}

/// A new file that nobody else can find or read, and that's gone once it's closed.
fn passing(folder: &Path) -> io::Result<File> {
    for _ in 0..100 {
        // Another each time, and nothing that anyone could guess.
        let name = format!("dawai-{:016x}", RandomState::new().build_hasher().finish());
        let path = folder.join(name);
        let mut new = OpenOptions::new();
        // Never one that's there, nor through a link.
        let new = new.read(true).write(true).create_new(true).mode(0o600);
        match new.open(&path) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            opened => {
                let file = opened?;
                fs::remove_file(&path)?;
                return Ok(file);
            }
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

/// In the words agents get, but for what they're told to ask the person.
pub(crate) fn refused(source: &str, why: NotImported) -> NotTaken {
    let (is, fix) = match &why {
        NotImported::NotSound => (Cant::NotSound, None),
        NotImported::Unsupported(_) | NotImported::MostlyOther => (Cant::Unsupported, None),
        NotImported::Damaged(_) => (Cant::Damaged, None),
        NotImported::DoesntFit { .. } => (Cant::Memory, None),
        NotImported::Stopped => (Cant::Stopped, None),
        why if *why == no_memory() => (Cant::Memory, Some("Use a shorter file")),
        // It's about dawai's own files here, never the person's: that one is only known by its bytes.
        NotImported::NotCopied(_)
        | NotImported::NoAccess(_)
        | NotImported::NotAllowed
        | NotImported::NotWhole
        | NotImported::NotThere
        | NotImported::NotAFile
        | NotImported::OnlyOnline
        // Whoever reads a sound in a picked folder for a window has said these already.
        | NotImported::NotListed
        | NotImported::Gone
        | NotImported::NotAnswering
        | NotImported::Changed => (
            Cant::Disk,
            Some("Look whether the disk has room, and then try again"),
        ),
    };
    let no = not_imported(source, why);
    NotTaken::new(is, no.wrong, fix.map_or(no.fix, String::from))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Seek};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn what_waits_is_in_no_folder_and_nobody_elses() {
        let name = format!("passing-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder); // from a test that was stopped
        fs::create_dir(&folder).unwrap();
        let mut file = passing(&folder).unwrap();
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        file.write_all(b"a piece").unwrap();
        file.rewind().unwrap();
        let mut said = String::new();
        file.read_to_string(&mut said).unwrap();
        assert_eq!(said, "a piece");
        fs::remove_dir(&folder).unwrap();
    }
}

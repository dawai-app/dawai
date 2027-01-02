//! The folder dawai keeps its own files in. One dawai at a time uses it, and it's never the other app's.

use crate::kept::Kept;
use song::folders::{self, NotTaken};
use std::fs::{self, File, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Whoever holds the system's lock on this file is using the folder. It holds what dawai said when it was ready, so that
/// a window opened later can find it. That's only true while the lock is held: after a crash the old words are still
/// there.
pub const RUNNING: &str = "running.json";

const ONLY_THIS_USER: u32 = 0o600;

/// The folder, for as long as this is kept.
#[derive(Debug)]
pub struct Folder {
    /// The system lets go of it when it's closed, even if dawai crashes.
    running: File,
    path: PathBuf,
}

impl Folder {
    /// One of dawai's own files in it, there or not.
    pub fn keeps(&self, name: &'static str) -> Kept {
        Kept::new(self.path.clone(), name)
    }

    /// Where it really is.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Where something of this name is in it, there or not.
    pub(crate) fn at(&self, name: &'static str) -> PathBuf {
        self.path.join(name)
    }

    /// Puts it in the file, for whoever comes later.
    pub fn says(&self, ready: &str) -> Result<(), String> {
        writeln!(&self.running, "{ready}").map_err(|e| format!("it couldn't write {RUNNING}: {e}"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Nothing depends on it, but there's no need to leave words that aren't true.
        let _ = self.running.set_len(0);
        // Closing it isn't enough: a program that's being started right now has it open for a moment too.
        let _ = self.running.unlock();
    }
}

/// Makes the folder if it isn't there. Nothing is made or written before it's known to be ours.
pub fn open(asked: &Path) -> Result<Folder, String> {
    let couldnt = |what: &str, e: io::Error| format!("{what} the folder {}: {e}", asked.display());

    // From here on only the real place is used, so what was checked is what's opened.
    let real = folders::ours(asked)?;
    fs::create_dir_all(&real).map_err(|e| couldnt("it couldn't make", e))?;
    let file = real.join(RUNNING);
    let running = folders::take(&file).map_err(|not| match not {
        NotTaken::IsALink => format!(
            "{} is a link, and should be a file. Remove it.",
            file.display()
        ),
        NotTaken::InUse => format!(
            "another dawai is already using the folder {}. The ports it answers on are in {}. Use that one, or stop it, or give another folder.",
            asked.display(),
            file.display()
        ),
        NotTaken::CantLock(_, e) => couldnt("it couldn't lock", e),
        NotTaken::Failed(e) => couldnt("it couldn't write in", e),
    })?;
    // What's left from a crash goes, and so does any wider permission.
    running
        .set_len(0)
        .and_then(|()| running.set_permissions(Permissions::from_mode(ONLY_THIS_USER)))
        .map_err(|e| couldnt("it couldn't write in", e))?;
    Ok(Folder {
        running,
        path: real,
    })
}

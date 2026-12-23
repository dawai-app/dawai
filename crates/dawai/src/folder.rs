//! The folder dawai keeps its own files in. One dawai at a time uses it, and it's never the other app's.

use crate::kept::Kept;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File, Permissions, TryLockError};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

/// These belong to another app on the owner's Mac. The first is in the home folder.
const NOT_OURS: [&str; 2] = [".dawai", "dawai-safe-copies"];

/// Whoever holds the system's lock on this file is using the folder. It holds what dawai said when it was ready, so that
/// a window opened later can find it. That's only true while the lock is held: after a crash the old words are still
/// there.
pub const RUNNING: &str = "running.json";

const ONLY_THIS_USER: u32 = 0o600;

/// As many links as a Mac follows in one path.
const MOST_LINKS: usize = 32;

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

    /// Puts it in the file, for whoever comes later.
    pub fn says(&self, ready: &str) -> Result<(), String> {
        writeln!(&self.running, "{ready}").map_err(|e| format!("it couldn't write {RUNNING}: {e}"))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Nothing depends on it, but there's no need to leave words that aren't true.
        let _ = self.running.set_len(0);
    }
}

/// Where a path really leads, if that isn't in one of the other app's folders. From then on only use what this gives, so
/// that what was checked is what's opened. Nothing is made or written.
pub fn ours(asked: &Path) -> Result<PathBuf, String> {
    let home = std::env::home_dir();
    let couldnt = |what: &str, e: io::Error| format!("{what} {}: {e}", asked.display());
    let real = really(asked).map_err(|e| couldnt("it couldn't find", e))?;
    if is_not_ours(&real, home.as_deref()).map_err(|e| couldnt("it couldn't check", e))? {
        return Err(format!(
            "{} belongs to another app on this Mac, which uses {}. Give another place.",
            asked.display(),
            NOT_OURS.join(" and ")
        ));
    }
    Ok(real)
}

/// Makes the folder if it isn't there. Nothing is made or written before it's known to be ours.
pub fn open(asked: &Path) -> Result<Folder, String> {
    let couldnt = |what: &str, e: io::Error| format!("{what} the folder {}: {e}", asked.display());
    let real = ours(asked)?;
    fs::create_dir_all(&real).map_err(|e| couldnt("it couldn't make", e))?;
    let file = real.join(RUNNING);
    // It's written to, so it can't be a link to somewhere else.
    if file.is_symlink() {
        return Err(format!(
            "{} is a link, and should be a file. Remove it.",
            file.display()
        ));
    }
    let running = File::options()
        .create(true)
        .truncate(false) // another dawai may be using it
        .write(true)
        .mode(ONLY_THIS_USER)
        .open(&file)
        .map_err(|e| couldnt("it couldn't write in", e))?;
    match running.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            return Err(format!(
                "another dawai is already using the folder {}. The ports it answers on are in {}. Use that one, or stop it, or give another folder.",
                asked.display(),
                file.display()
            ));
        }
        Err(TryLockError::Error(e)) => return Err(couldnt("it couldn't lock", e)),
    }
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

/// Where a path really leads, with every link and `..` worked out the way the system does. What isn't there yet may be
/// in it, also at the end of a link, which is why this isn't `canonicalize`.
fn really(path: &Path) -> io::Result<PathBuf> {
    let mut to_go: Vec<OsString> = vec![];
    let add = |to_go: &mut Vec<OsString>, path: &Path| {
        to_go.extend(path.components().rev().map(|c| c.as_os_str().to_owned()));
    };
    add(&mut to_go, &std::path::absolute(path)?);
    let mut links = 0;
    let mut real = PathBuf::new();
    while let Some(next) = to_go.pop() {
        match Path::new(&next).components().next() {
            Some(Component::ParentDir) => {
                real.pop();
            }
            Some(Component::Normal(name)) => {
                let here = real.join(name);
                match fs::symlink_metadata(&here) {
                    Ok(found) if found.is_symlink() => {
                        links += 1;
                        if links > MOST_LINKS {
                            return Err(io::Error::other("its links go round in a circle"));
                        }
                        add(&mut to_go, &fs::read_link(&here)?);
                    }
                    Ok(_) => real = here,
                    Err(e) if e.kind() == ErrorKind::NotFound => real = here,
                    Err(e) => return Err(e),
                }
            }
            // The top of the disk, which a link can lead back to.
            Some(Component::RootDir) => real = PathBuf::from("/"),
            Some(Component::CurDir | Component::Prefix(_)) | None => {}
        }
    }
    Ok(real)
}

/// Whether this is one of the other app's folders, or in one. `real` has no links in it.
fn is_not_ours(real: &Path, home: Option<&Path>) -> io::Result<bool> {
    // By name, wherever it is, so that it holds with another home folder too. A Mac takes `.Dawai` for the same folder.
    let theirs = |name: &OsStr| NOT_OURS.iter().any(|not| name.eq_ignore_ascii_case(not));
    if real.components().any(|c| theirs(c.as_os_str())) {
        return Ok(true);
    }
    // And if one of those is itself a link, by where it leads.
    let Some(home) = home else { return Ok(false) };
    for not in NOT_OURS {
        let theirs = really(&home.join(not))?;
        if real.starts_with(&theirs) {
            return Ok(true);
        }
        // The same folder can have two paths, such as in capitals on a Mac.
        let Some(there) = which(&theirs)? else {
            continue;
        };
        for folder in real.ancestors() {
            if which(folder)? == Some(there) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Which folder it is, whatever its path. None if it isn't there.
fn which(path: &Path) -> io::Result<Option<(u64, u64)>> {
    match fs::metadata(path) {
        Ok(found) => Ok(Some((found.dev(), found.ino()))),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(None),
        Err(e) => Err(e),
    }
}

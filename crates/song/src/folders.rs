//! Which folders dawai may use, and one user at a time for each. Everything that opens a folder comes through here
//! first: dawai's own files, and each song.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

/// These belong to another app on the owner's Mac. The first is in the home folder.
const NOT_OURS: [&str; 2] = [".dawai", "dawai-safe-copies"];

/// As many links as a Mac follows in one path.
const MOST_LINKS: usize = 32;

const ONLY_THIS_USER: u32 = 0o600;

/// Where this really is, whether or not it's there yet. Refused, with the reason, if it's the other app's. Use only
/// what this gives from then on, so what was checked is what's opened. Nothing is made or written.
pub fn ours(asked: &Path) -> Result<PathBuf, String> {
    let couldnt = |what: &str, e: io::Error| format!("{what} {}: {e}", asked.display());
    let real = really(asked).map_err(|e| couldnt("it couldn't find", e))?;
    if is_not_ours(&real, std::env::home_dir().as_deref())
        .map_err(|e| couldnt("it couldn't check", e))?
    {
        return Err(format!(
            "{} belongs to another app on this Mac, which uses {}. Give another place.",
            asked.display(),
            NOT_OURS.join(" and ")
        ));
    }
    Ok(real)
}

/// Why a file couldn't be locked.
#[derive(Debug)]
pub enum NotTaken {
    /// Someone else holds it, and still runs.
    InUse,
    /// It's a link, so writing to it would write somewhere else.
    IsALink,
    /// The disk has no locks. This is the file, open but not locked.
    CantLock(File, io::Error),
    Failed(io::Error),
}

/// Holds the system's lock on this file for as long as it's kept open, and makes the file if it isn't there. The
/// system lets go of it however the program ends. Only the lock means anything: the file stays behind. What's in it is
/// left as it is, for whoever holds the lock.
pub fn take(file: &Path) -> Result<File, NotTaken> {
    if file.is_symlink() {
        return Err(NotTaken::IsALink);
    }
    // Opening a pipe would wait for ever.
    if fs::symlink_metadata(file).is_ok_and(|there| !there.is_file()) {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let why = format!("{name} isn't a file");
        return Err(NotTaken::Failed(io::Error::other(why)));
    }
    let open = File::options()
        .create(true)
        .truncate(false) // someone else may be using it
        .write(true)
        .mode(ONLY_THIS_USER)
        .open(file)
        .map_err(NotTaken::Failed)?;
    match open.try_lock() {
        Ok(()) => Ok(open),
        Err(TryLockError::WouldBlock) => Err(NotTaken::InUse),
        Err(TryLockError::Error(e)) => Err(NotTaken::CantLock(open, e)),
    }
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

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
            "{} {}. Give another place.",
            asked.display(),
            belongs_to_another()
        ));
    }
    Ok(real)
}

fn belongs_to_another() -> String {
    format!(
        "belongs to another app on this Mac, which uses {}",
        NOT_OURS.join(" and ")
    )
}

/// Why a file from elsewhere on the Mac isn't opened.
#[derive(Debug)]
pub enum NotOpened {
    /// There's no folder yet that one may come from.
    NoFolders,
    /// It doesn't say where it is: it's neither a whole path nor one from the home folder.
    NotWhole,
    /// It's the other app's. As text, after its name.
    Theirs(String),
    /// It's in none of the folders. That's all that's said, also if nothing is there: otherwise anyone could find out
    /// what's on this Mac.
    Outside,
    NotThere,
    NotAFile,
    Failed(io::Error),
}

/// Opens a file to read from, if it's in one of these folders. This is the only way a file that someone names comes into
/// dawai, and only what this gives is used from then on, never the path again.
///
/// `asked` is a whole path, or one from the home folder with `~/`. Every link in it is followed first, and where that leads
/// has to be in a folder.
pub fn open_in(folders: &[PathBuf], asked: &str, home: Option<&Path>) -> Result<File, NotOpened> {
    if folders.is_empty() {
        return Err(NotOpened::NoFolders);
    }
    let path = match (asked.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(asked),
    };
    if !path.is_absolute() {
        return Err(NotOpened::NotWhole);
    }
    // Whatever goes wrong before it's known to be inside gets the same answer.
    let outside = |_| NotOpened::Outside;
    let real = really(&path).map_err(outside)?;
    if is_not_ours(&real, home).map_err(outside)? {
        return Err(NotOpened::Theirs(belongs_to_another()));
    }
    let mut each = folders.iter();
    if !each.any(|folder| really(folder).is_ok_and(|folder| is_in(&real, &folder))) {
        return Err(NotOpened::Outside);
    }

    let look = |path: &Path| {
        let there = fs::symlink_metadata(path).map_err(|e| match e.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory => NotOpened::NotThere,
            _ => NotOpened::Failed(e),
        })?;
        match there.is_file() {
            true => Ok((there.dev(), there.ino())),
            false => Err(NotOpened::NotAFile),
        }
    };
    // Opening a pipe would wait for ever, so it's looked at first.
    let seen = look(&real)?;
    let file = File::open(&real).map_err(NotOpened::Failed)?;
    let open = file.metadata().map_err(NotOpened::Failed)?;
    // Something else can have been put there in between, also a link in place of a folder.
    let is_the_same = open.is_file()
        && (open.dev(), open.ino()) == seen
        && really(&real).is_ok_and(|now| now == real)
        && look(&real).is_ok_and(|now| now == seen);
    match is_the_same {
        true => Ok(file),
        false => Err(NotOpened::NotThere),
    }
}

/// Whether this is somewhere in that folder. Neither has links in it.
fn is_in(real: &Path, folder: &Path) -> bool {
    if real.starts_with(folder) {
        return true;
    }
    // The same folder can have two paths, such as in capitals on a Mac.
    let Ok(Some(folder)) = which(folder) else {
        return false;
    };
    let mut above = real.ancestors();
    above.any(|above| matches!(which(above), Ok(Some(there)) if there == folder))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A made-up home folder, with `Sounds/kit/kick.wav` in it and `secret.wav` beside that. It's gone again after the test.
    struct Home(PathBuf);

    impl Home {
        fn new() -> Home {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let next = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("song-folders-{}-{next}", std::process::id());
            let home = std::env::temp_dir().join(name);
            fs::create_dir_all(home.join("Sounds/kit")).unwrap();
            fs::write(home.join("Sounds/kit/kick.wav"), "kick").unwrap();
            fs::write(home.join("secret.wav"), "secret").unwrap();
            // The system's own folder for such things can be behind a link.
            Home(fs::canonicalize(home).unwrap())
        }

        fn opens(&self, folder: &str, asked: &str) -> Result<String, NotOpened> {
            let folders = [self.0.join(folder)];
            let file = open_in(&folders, asked, Some(&self.0))?;
            Ok(io::read_to_string(file).unwrap())
        }

        /// The same with what was asked from this folder on.
        fn there(&self, asked: &str) -> Result<String, NotOpened> {
            self.opens("Sounds", self.0.join(asked).to_str().unwrap())
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_in_a_folder_is_opened() {
        let home = Home::new();
        assert_eq!(home.there("Sounds/kit/kick.wav").unwrap(), "kick");
        assert_eq!(
            home.opens("Sounds", "~/Sounds/kit/kick.wav").unwrap(),
            "kick"
        );
        assert_eq!(home.there("Sounds/../Sounds/kit/kick.wav").unwrap(), "kick");
        // The folder can be a link itself, and so can what's in it.
        symlink("Sounds", home.0.join("Mine")).unwrap();
        symlink("kit/kick.wav", home.0.join("Sounds/same.wav")).unwrap();
        assert_eq!(home.opens("Mine", "~/Mine/same.wav").unwrap(), "kick");

        let no = |asked: &str| home.there(asked).unwrap_err();
        assert!(matches!(no("Sounds/snare.wav"), NotOpened::NotThere));
        for folder in ["Sounds", "Sounds/kit"] {
            assert!(matches!(no(folder), NotOpened::NotAFile), "{folder}");
        }
        for part in ["kick.wav", "Sounds/kit/kick.wav", "~", "~anna/kick.wav", ""] {
            let no = home.opens("Sounds", part).unwrap_err();
            assert!(matches!(no, NotOpened::NotWhole), "{part}");
        }
    }

    #[test]
    fn outside_it_says_the_same_whether_or_not_something_is_there() {
        let home = Home::new();
        fs::create_dir(home.0.join("Sounds2")).unwrap();
        fs::write(home.0.join("Sounds2/kick.wav"), "").unwrap();
        // One that only leads to itself.
        symlink("round", home.0.join("round")).unwrap();
        for asked in [
            "secret.wav",
            "nothing.wav",
            "nowhere/a.wav",
            "Sounds2/kick.wav",
            "round",
            "",
        ] {
            let no = home.there(asked).unwrap_err();
            assert!(matches!(no, NotOpened::Outside), "{asked}: {no:?}");
        }
    }

    #[test]
    fn a_link_that_leads_out_is_outside() {
        let home = Home::new();
        let sounds = home.0.join("Sounds");
        symlink(home.0.join("secret.wav"), sounds.join("a.wav")).unwrap();
        symlink("..", sounds.join("up")).unwrap();
        symlink("../nothing.wav", sounds.join("b.wav")).unwrap();
        for asked in ["Sounds/a.wav", "Sounds/up/secret.wav", "Sounds/b.wav"] {
            let no = home.there(asked).unwrap_err();
            assert!(matches!(no, NotOpened::Outside), "{asked}: {no:?}");
        }
    }

    #[test]
    fn dots_that_lead_out_are_outside() {
        let home = Home::new();
        // Behind a link, `..` is where the link leads and up from there.
        symlink("Sounds/kit", home.0.join("kit")).unwrap();
        for asked in [
            "Sounds/../secret.wav",
            "Sounds/kit/../../secret.wav",
            "kit/../../secret.wav",
            "Sounds/../nothing.wav",
        ] {
            let no = home.there(asked).unwrap_err();
            assert!(matches!(no, NotOpened::Outside), "{asked}: {no:?}");
        }
        assert_eq!(home.there("kit/../kit/kick.wav").unwrap(), "kick");
    }

    #[test]
    fn the_other_apps_are_never_opened() {
        let home = Home::new();
        let theirs = home.0.join(".dawai");
        fs::create_dir(&theirs).unwrap();
        fs::write(theirs.join("a.wav"), "theirs").unwrap();
        symlink(theirs.join("a.wav"), home.0.join("Sounds/a.wav")).unwrap();
        // Also with a list that would allow it.
        for folder in [".dawai", "", "Sounds"] {
            for asked in ["~/.dawai/a.wav", "~/.dawai/nothing.wav", "~/Sounds/a.wav"] {
                let no = home.opens(folder, asked).unwrap_err();
                assert!(matches!(no, NotOpened::Theirs(_)), "{asked}: {no:?}");
            }
        }
    }

    #[test]
    fn a_pipe_isnt_waited_for_and_without_folders_nothing_is_opened() {
        let home = Home::new();
        let pipe = home.0.join("Sounds/pipe.wav");
        let made = std::process::Command::new("mkfifo").arg(pipe).status();
        assert!(made.unwrap().success());
        let no = home.there("Sounds/pipe.wav").unwrap_err();
        assert!(matches!(no, NotOpened::NotAFile), "{no:?}");
        for asked in ["~/Sounds/kit/kick.wav", "kick.wav", "~/.dawai/a.wav"] {
            let no = open_in(&[], asked, Some(&home.0)).unwrap_err();
            assert!(matches!(no, NotOpened::NoFolders), "{asked}: {no:?}");
        }
    }
}

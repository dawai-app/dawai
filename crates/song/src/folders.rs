//! Which folders dawai may use, and one user at a time for each. Everything that opens a folder comes through here
//! first: dawai's own files, and each song.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, Metadata, TryLockError};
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
    /// It doesn't say where it is: it's neither a whole path nor one from the home folder.
    NotWhole,
    NotThere,
    NotAFile,
    /// The Mac has only its name, and what's in it is online, as in iCloud. Reading it would fetch it.
    OnlyOnline,
    Failed(io::Error),
}

/// Opens a file that someone names, wherever it is on this Mac, and only to read from it. This is the only way such a file comes
/// into dawai, and only what this gives is used from then on, never the path again.
///
/// `asked` is a whole path, or one from the home folder with `~/`. Links in it are followed. The other app's folders count as
/// any other here: the owner allowed reading a sound file there. What dawai makes or writes still asks [`ours`].
pub fn open_named(asked: &str, home: Option<&Path>) -> Result<File, NotOpened> {
    open_unless(is_only_online, asked, home)
}

/// Opens a file that dawai found itself in a folder the person picked, and only to read from it. `real` is where it really is: if
/// there's a link anywhere in it by now, it's not the one that was found, and it isn't opened.
pub fn open_found(real: &Path) -> Result<File, NotOpened> {
    match really(real).map_err(failed)? == real {
        true => open_real(is_only_online, real),
        false => Err(NotOpened::NotThere),
    }
}

fn failed(e: io::Error) -> NotOpened {
    match e.kind() {
        ErrorKind::NotFound | ErrorKind::NotADirectory => NotOpened::NotThere,
        // What a thread gets that never fetches: see `system::only_reads`.
        ErrorKind::Deadlock => NotOpened::OnlyOnline,
        _ => NotOpened::Failed(e),
    }
}

fn open_unless(
    is_only_online: impl Fn(&Metadata) -> bool,
    asked: &str,
    home: Option<&Path>,
) -> Result<File, NotOpened> {
    let path = match (asked.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(asked),
    };
    if !path.is_absolute() {
        return Err(NotOpened::NotWhole);
    }
    open_real(is_only_online, &really(&path).map_err(failed)?)
}

/// `real` has no links in it.
fn open_real(is_only_online: impl Fn(&Metadata) -> bool, real: &Path) -> Result<File, NotOpened> {
    let look = |path: &Path| {
        let there = fs::symlink_metadata(path).map_err(failed)?;
        if !there.is_file() {
            return Err(NotOpened::NotAFile);
        }
        if is_only_online(&there) {
            return Err(NotOpened::OnlyOnline);
        }
        Ok((there.dev(), there.ino()))
    };
    // Opening a pipe would wait for ever, so it's looked at first.
    let seen = look(real)?;
    let file = File::open(real).map_err(failed)?;
    let open = file.metadata().map_err(failed)?;
    // Something else can have been put there in between, also a link in place of a folder.
    let is_the_same = open.is_file()
        && (open.dev(), open.ino()) == seen
        && really(real).is_ok_and(|now| now == real)
        && look(real).is_ok_and(|now| now == seen);
    match is_the_same {
        true => Ok(file),
        false => Err(NotOpened::NotThere),
    }
}

/// The mark macOS puts on such a file, or folder. Looking for it fetches nothing.
#[cfg(target_os = "macos")]
pub fn is_only_online(file: &Metadata) -> bool {
    const DATALESS: u32 = 0x4000_0000;
    std::os::macos::fs::MetadataExt::st_flags(file) & DATALESS != 0
}

#[cfg(not(target_os = "macos"))]
pub fn is_only_online(_: &Metadata) -> bool {
    false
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
pub fn really(path: &Path) -> io::Result<PathBuf> {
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
                            let why = "its links go round in a circle";
                            return Err(io::Error::new(ErrorKind::TooManyLinks, why));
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

    /// A made-up home folder, with `Sounds/kit/kick.wav` in it. It's gone again after the test.
    struct Home(PathBuf);

    impl Home {
        fn new() -> Home {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let next = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("song-folders-{}-{next}", std::process::id());
            let home = std::env::temp_dir().join(name);
            fs::create_dir_all(home.join("Sounds/kit")).unwrap();
            fs::write(home.join("Sounds/kit/kick.wav"), "kick").unwrap();
            // The system's own folder for such things can be behind a link.
            Home(fs::canonicalize(home).unwrap())
        }

        fn opens(&self, asked: &str) -> Result<String, NotOpened> {
            let file = open_named(asked, Some(&self.0))?;
            Ok(io::read_to_string(file).unwrap())
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_file_is_opened_wherever_its_links_lead() {
        let home = Home::new();
        symlink("kit/kick.wav", home.0.join("Sounds/same.wav")).unwrap();
        symlink("Sounds/kit", home.0.join("kit")).unwrap();
        for asked in [
            "Sounds/kit/kick.wav",
            "Sounds/same.wav",
            "Sounds/../Sounds/kit/kick.wav",
            // Behind a link, `..` is where the link leads and up from there.
            "kit/../kit/kick.wav",
        ] {
            assert_eq!(home.opens(&format!("~/{asked}")).unwrap(), "kick");
            let whole = home.0.join(asked);
            assert_eq!(home.opens(whole.to_str().unwrap()).unwrap(), "kick");
        }
    }

    #[test]
    fn what_isnt_opened_says_why() {
        let home = Home::new();
        let no = |asked: &str| home.opens(asked).unwrap_err();
        symlink("round", home.0.join("round")).unwrap();
        symlink("nowhere.wav", home.0.join("Sounds/lost.wav")).unwrap();
        for asked in [
            "~/Sounds/snare.wav",
            "~/Sounds/lost.wav",
            "~/nowhere/kick.wav",
            "~/Sounds/kit/kick.wav/kick.wav",
        ] {
            assert!(matches!(no(asked), NotOpened::NotThere), "{asked}");
        }
        for asked in ["~/Sounds", "~/Sounds/kit", "~/", "/", "/dev/zero"] {
            assert!(matches!(no(asked), NotOpened::NotAFile), "{asked}");
        }
        for part in ["kick.wav", "Sounds/kit/kick.wav", "~", "~anna/kick.wav", ""] {
            assert!(matches!(no(part), NotOpened::NotWhole), "{part}");
        }
        assert!(matches!(no("~/round/kick.wav"), NotOpened::Failed(_)));
    }

    /// The mark is given by the test: nothing here can make such a file.
    #[test]
    fn one_thats_only_online_isnt_opened() {
        let home = Home::new();
        let open = |asked: &str| open_unless(|_| true, asked, Some(&home.0));
        let no = open("~/Sounds/kit/kick.wav").unwrap_err();
        assert!(matches!(no, NotOpened::OnlyOnline), "{no:?}");
        let no = open("~/Sounds/snare.wav").unwrap_err();
        assert!(matches!(no, NotOpened::NotThere), "{no:?}");
    }

    #[test]
    fn what_was_found_isnt_opened_through_a_link() {
        let home = Home::new();
        let kick = home.0.join("Sounds/kit/kick.wav");
        let file = open_found(&kick).unwrap();
        assert_eq!(io::read_to_string(file).unwrap(), "kick");
        // The same folder, moved away with a link in its place.
        fs::rename(home.0.join("Sounds/kit"), home.0.join("kit")).unwrap();
        symlink("../kit", home.0.join("Sounds/kit")).unwrap();
        assert!(matches!(open_found(&kick), Err(NotOpened::NotThere)));
        symlink("kick.wav", home.0.join("kit/same.wav")).unwrap();
        let same = open_found(&home.0.join("kit/same.wav"));
        assert!(matches!(same, Err(NotOpened::NotThere)));
    }

    #[test]
    fn a_pipe_isnt_waited_for() {
        let home = Home::new();
        let pipe = home.0.join("Sounds/pipe.wav");
        let made = std::process::Command::new("mkfifo").arg(pipe).status();
        assert!(made.unwrap().success());
        let no = home.opens("~/Sounds/pipe.wav").unwrap_err();
        assert!(matches!(no, NotOpened::NotAFile), "{no:?}");
    }
}

//! A folder of files that turns up whole. It's hidden while its files are made, and gets its name in one go.
//!
//! **What was there before, or turns up meanwhile, always stays.** So this only ever removes files that it made, by name,
//! and folders that are empty.
use sound_files::NewWav;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// The hidden folder. If it's dropped before it has its name, it's removed with what was finished in it. A [`NewWav`] in it
/// removes itself, so **those have to be dropped first.**
pub struct PartFolder {
    at: PathBuf,
    /// Those that are finished.
    files: Vec<PathBuf>,
    /// It isn't ours to clear up any more.
    has_name: bool,
}

impl PartFolder {
    /// A new one in this folder, which nobody else has.
    pub fn create(folder: &Path, name: &str) -> io::Result<PartFolder> {
        let mut number = 0;
        loop {
            let at = folder.join(format!(".{name}.{number}.part"));
            match fs::create_dir(&at) {
                // Another one is being made, or was left by a crash.
                Err(e) if e.kind() == ErrorKind::AlreadyExists => number += 1,
                made => {
                    return made.map(|()| PartFolder {
                        at,
                        files: vec![],
                        has_name: false,
                    });
                }
            }
        }
    }

    pub fn at(&self) -> &Path {
        &self.at
    }

    /// Finishes a file that was begun in here, under the first of these names that's free. Gives how many samples were over.
    pub fn finish(&mut self, wav: NewWav, names: impl Iterator<Item = String>) -> io::Result<u64> {
        let (over, file) = wav.finish_as(names.map(|name| self.at.join(name)))?;
        self.files.push(file);
        Ok(over)
    }

    /// All of it is there, so it gets the first of these names that's free, and this says which. They have to be in the
    /// folder it was made in. It looks whether that's still wanted right before, and if not this gives nothing and all of it
    /// goes. `rename` is `fs::rename` and `remove` is `fs::remove_dir`, and something else only in a test.
    pub fn give(
        mut self,
        names: impl IntoIterator<Item = PathBuf>,
        is_wanted: impl Fn() -> bool,
        rename: impl Fn(&Path, &Path) -> io::Result<()>,
        remove: impl Fn(&Path) -> io::Result<()>,
    ) -> io::Result<Option<PathBuf>> {
        sync(&self.at);
        for name in names {
            if !is_wanted() {
                return Ok(None);
            }
            // This takes the name, and fails in one go if anything has it. A rename alone would silently replace an empty
            // folder. It never replaces one with something in it.
            match fs::create_dir(&name) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                made => made?,
            }
            let ours = which(&name);
            if rename(&self.at, &name).is_err() {
                let mut removed = remove(&name);
                // A disk can fail at it once, and then an empty folder would stay. Only if it's still the one made above.
                if removed.as_ref().is_err_and(|e| !is_someones(e))
                    && ours.is_some()
                    && which(&name) == ours
                {
                    removed = remove(&name);
                }
                match removed {
                    // Something turned up in it just now, or in its place. That stays.
                    Err(e) if is_someones(&e) => continue,
                    Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
                // So this disk may not rename onto a folder that's there. Looking first is the best there is.
                match fs::symlink_metadata(&name) {
                    Err(e) if e.kind() == ErrorKind::NotFound => rename(&self.at, &name)?,
                    Err(e) => return Err(e),
                    Ok(_) => continue,
                }
            }
            self.has_name = true;
            // It's there and whole, so if only this fails it isn't said to have failed.
            if let Some(folder) = name.parent() {
                sync(folder);
            }
            return Ok(Some(name));
        }
        Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "there's already something with that name",
        ))
    }
}

impl Drop for PartFolder {
    fn drop(&mut self) {
        if self.has_name {
            return;
        }
        for file in &self.files {
            let _ = fs::remove_file(file);
        }
        // Refused if anything else is in it.
        let _ = fs::remove_dir(&self.at);
    }
}

/// What tells this folder from another one that gets its name later: its disk, and its number there.
fn which(folder: &Path) -> Option<(u64, u64)> {
    let found = fs::symlink_metadata(folder).ok()?;
    Some((found.dev(), found.ino()))
}

/// Whether a folder wasn't removed because something of someone else's is there.
fn is_someones(e: &io::Error) -> bool {
    use ErrorKind::{AlreadyExists, DirectoryNotEmpty, NotADirectory};
    matches!(e.kind(), AlreadyExists | DirectoryNotEmpty | NotADirectory)
}

/// Some disks, such as shared ones, can't do this for a folder.
fn sync(folder: &Path) {
    let _ = File::open(folder).and_then(|folder| folder.sync_all());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A folder for one test, removed afterwards.
    struct Exports(PathBuf);

    impl Exports {
        fn new() -> Exports {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let next = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("dawai-part-folder-{}-{next}", std::process::id());
            let at = std::env::temp_dir().join(name);
            fs::create_dir(&at).unwrap();
            Exports(at)
        }

        /// With one finished file in it.
        fn part(&self) -> PartFolder {
            let mut part = PartFolder::create(&self.0, "Stems").unwrap();
            let wav = NewWav::create(&part.at().join("Bass.wav"), 48_000).unwrap();
            part.finish(wav, ["Bass.wav".into()].into_iter()).unwrap();
            part
        }

        fn names(&self) -> [PathBuf; 3] {
            ["Stems", "Stems 2", "Stems 3"].map(|name| self.0.join(name))
        }

        /// Everything in it, and in the folders in it.
        fn all(&self) -> Vec<String> {
            let mut all = vec![];
            for one in fs::read_dir(&self.0).unwrap() {
                let one = one.unwrap();
                let name = one.file_name().into_string().unwrap();
                for inside in fs::read_dir(one.path()).unwrap() {
                    let inside = inside.unwrap().file_name().into_string().unwrap();
                    all.push(format!("{name}/{inside}"));
                }
                all.push(name);
            }
            all.sort();
            all
        }
    }

    impl Drop for Exports {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn removes(empty: &Path) -> io::Result<()> {
        fs::remove_dir(empty)
    }

    #[test]
    fn what_turns_up_in_the_new_folder_just_before_stays() {
        let exports = Exports::new();
        let part = exports.part();
        let turns_up = |from: &Path, to: &Path| {
            if to.ends_with("Stems") {
                fs::write(to.join("Notes.txt"), "someone's").unwrap();
            }
            fs::rename(from, to)
        };
        let [first, second, _] = exports.names();
        assert_eq!(
            part.give(exports.names(), || true, turns_up, removes)
                .unwrap(),
            Some(second)
        );
        assert_eq!(fs::read(first.join("Notes.txt")).unwrap(), b"someone's");
        assert_eq!(
            exports.all(),
            ["Stems", "Stems 2", "Stems 2/Bass.wav", "Stems/Notes.txt"]
        );
    }

    /// As exFAT may be, or a network disk.
    #[test]
    fn a_disk_that_does_not_rename_onto_a_folder_gets_it_all_the_same() {
        let exports = Exports::new();
        let [first, second, _] = exports.names();
        let refuses = |from: &Path, to: &Path| match fs::symlink_metadata(to) {
            Ok(_) => Err(io::Error::from(ErrorKind::PermissionDenied)),
            Err(_) => fs::rename(from, to),
        };
        assert_eq!(
            exports
                .part()
                .give(exports.names(), || true, refuses, removes)
                .unwrap(),
            Some(first)
        );
        assert_eq!(
            exports
                .part()
                .give(exports.names(), || true, refuses, removes)
                .unwrap(),
            Some(second)
        );
        assert_eq!(
            exports.all(),
            ["Stems", "Stems 2", "Stems 2/Bass.wav", "Stems/Bass.wav"]
        );
    }

    /// A disk that can't rename onto a folder, and fails once at removing it.
    #[test]
    fn an_empty_folder_that_could_not_be_removed_at_first_does_not_stay() {
        // Someone's own empty folder may have come in its place meanwhile. That one stays.
        for is_replaced in [false, true] {
            let exports = Exports::new();
            let refuses = |_: &Path, _: &Path| Err(io::Error::from(ErrorKind::PermissionDenied));
            let tries = Cell::new(0);
            let fails_once = |empty: &Path| {
                tries.set(tries.get() + 1);
                if tries.get() > 1 {
                    return fs::remove_dir(empty);
                }
                if is_replaced {
                    // Made before the other goes, so that it can't get the same number.
                    let theirs = exports.0.join("Theirs");
                    fs::create_dir(&theirs).unwrap();
                    fs::remove_dir(empty).unwrap();
                    fs::rename(theirs, empty).unwrap();
                }
                Err(io::Error::from(ErrorKind::ResourceBusy))
            };
            let given = exports
                .part()
                .give(exports.names(), || true, refuses, fails_once);
            assert!(given.is_err());
            let (tried, left): (_, &[&str]) = match is_replaced {
                false => (2, &[]),
                true => (1, &["Stems"]),
            };
            assert_eq!(tries.get(), tried);
            assert_eq!(exports.all(), left);
        }
    }

    /// Cancelled when every file was finished already.
    #[test]
    fn one_that_nobody_wants_any_more_gets_no_name() {
        let exports = Exports::new();
        let part = exports.part();
        let given = part.give(
            exports.names(),
            || false,
            |from, to| fs::rename(from, to),
            removes,
        );
        assert_eq!(given.unwrap(), None);
        assert_eq!(exports.all(), Vec::<String>::new());
    }

    #[test]
    fn one_that_can_not_get_a_name_leaves_only_what_is_not_its_own() {
        let exports = Exports::new();
        let refuses = |_: &Path, _: &Path| Err(io::Error::from(ErrorKind::PermissionDenied));
        assert!(
            exports
                .part()
                .give(exports.names(), || true, refuses, removes)
                .is_err()
        );
        assert_eq!(exports.all(), Vec::<String>::new());

        let part = exports.part();
        fs::write(part.at().join("Notes.txt"), "someone's").unwrap();
        drop(part);
        assert_eq!(exports.all(), [".Stems.0.part", ".Stems.0.part/Notes.txt"]);
    }
}

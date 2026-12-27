//! The folders that a person picked in the Mac's own dialog. The Mac app brings each, and whoever asked for it only gets a
//! number.
//!
//! What a folder was picked for is its type. So one to look through can't be written to by mistake, nor the other way round,
//! and a number that's good for one is good for nothing at the other.
use link::{CantPick, PickFor};
use song::folders;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// A folder that dawai may read the sounds in, and never write to.
#[derive(PartialEq, Eq)]
pub struct ToBrowse(PathBuf);

/// A folder that exports may go in, and that isn't looked through.
#[derive(PartialEq, Eq)]
pub struct ForExports(PathBuf);

impl ToBrowse {
    /// Only for whoever reads the folder. It never goes to a window, an agent, a song or a log.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl ForExports {
    /// Only for whoever writes the file. It never goes to a window, an agent, a song or a log.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// Those that were picked since dawai started. A number is never given twice, whatever it's for.
pub struct Picked {
    home: Option<PathBuf>,
    all: Mutex<All>,
}

#[derive(Default)]
struct All {
    last: u64,
    browse: BTreeMap<u64, Arc<ToBrowse>>,
    exports: BTreeMap<u64, Arc<ForExports>>,
}

impl Picked {
    /// `home`: the person's home folder. Without it nothing is taken, because nobody could tell what's in it.
    pub fn new(home: Option<PathBuf>) -> Picked {
        let all = Mutex::default();
        Picked { home, all }
    }

    /// Looks at the folder, as long as its disk takes for that, and gives it a number. It opens nothing in it. The same folder
    /// for the same thing keeps its number.
    pub fn takes(&self, what: PickFor, asked: &Path) -> Result<u64, CantPick> {
        let home = self.home.as_deref().ok_or(CantPick::NotThere)?;
        // Before the list is locked, so a disk that hangs holds up no other pick.
        let real = may_be_read(asked, home)?;
        match what {
            PickFor::Browse => Ok(self.with(|all| {
                let folder = ToBrowse(real);
                number(&mut all.last, &mut all.browse, folder)
            })),
            PickFor::Exports => {
                // Reading in the other app's folders is allowed, and writing never is.
                let real = folders::ours(&real).map_err(|_| CantPick::AnotherApp)?;
                Ok(self.with(|all| {
                    let folder = ForExports(real);
                    number(&mut all.last, &mut all.exports, folder)
                }))
            }
        }
    }

    pub fn to_browse(&self, number: u64) -> Option<Arc<ToBrowse>> {
        self.with(|all| all.browse.get(&number).cloned())
    }

    pub fn for_exports(&self, number: u64) -> Option<Arc<ForExports>> {
        self.with(|all| all.exports.get(&number).cloned())
    }

    fn with<T>(&self, does: impl FnOnce(&mut All) -> T) -> T {
        does(&mut self.all.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The number the folder has in this list, or gets now.
fn number<T: PartialEq>(last: &mut u64, all: &mut BTreeMap<u64, Arc<T>>, folder: T) -> u64 {
    let has = all.iter().find(|(_, one)| ***one == folder);
    if let Some((number, _)) = has {
        return *number;
    }
    *last += 1;
    all.insert(*last, Arc::new(folder));
    *last
}

/// The Mac's own disk has all of these paths. The first is the part of it that nobody can change, and the last is where
/// everything else on it really is.
const DISK: [&str; 4] = ["/", "/System", "/System/Volumes", "/System/Volumes/Data"];

/// Where the folder really is. Refused if reading it would make the Mac ask about one place after another.
fn may_be_read(asked: &Path, home: &Path) -> Result<PathBuf, CantPick> {
    let not_there = |_| CantPick::NotThere;
    if !asked.is_absolute() {
        return Err(CantPick::NotThere);
    }
    let real = fs::canonicalize(asked).map_err(not_there)?;
    if !fs::metadata(&real).map_err(not_there)?.is_dir() {
        return Err(CantPick::NotThere);
    }
    let home = fs::canonicalize(home).map_err(not_there)?;
    let picked = which(&real).ok_or(CantPick::NotThere)?;
    let is_picked = |folder: &Path| which(folder) == Some(picked);
    if DISK.iter().any(|disk| is_picked(Path::new(disk))) {
        return Err(CantPick::WholeDisk);
    }
    if home.ancestors().any(is_picked) {
        return Err(CantPick::Home);
    }
    let is_in = |folder: &Path| {
        let folder = which(folder);
        folder.is_some() && real.ancestors().any(|one| which(one) == folder)
    };
    let library = home.join("Library");
    // iCloud Drive is in there, though nobody sees it there.
    if is_in(&library) && !is_in(&library.join("Mobile Documents")) {
        return Err(CantPick::Library);
    }
    Ok(real)
}

/// Which folder it is, whatever its path: on a Mac the same one can have several, such as in capitals. None if it isn't there.
fn which(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let found = fs::metadata(path).ok()?;
    Some((found.dev(), found.ino()))
}

#[cfg(test)]
mod tests;

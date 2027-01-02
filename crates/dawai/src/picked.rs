//! The folders that a person picked in the Mac's own dialog. The Mac app brings each, and whoever asked for it only gets a
//! number and what the folder is called.
//!
//! What a folder was picked for is its type. So one to look through can't be written to by mistake, nor the other way round,
//! and a number that's good for one is good for nothing at the other.
//!
//! Folders to keep songs in, and songs to open, are picked the same way: see `known.rs`.
//!
//! Those to look through are kept in [`FOLDERS`], in dawai's own folder: the number, name and path of each. It's never in a song.
//! Nothing on their disks is touched when dawai starts. Each is looked at again whenever it's read.
use crate::folder::Folder;
use crate::kept::Kept;
use crate::songs::ENDS;
use link::{CantPick, PickFor};
use serde_json::{Value, json};
use song::folders;
use song::saving::is_song;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The folders to look through, in dawai's own folder.
pub const FOLDERS: &str = "folders.json";

/// The number of the songs folder among those to look through. Nobody has to pick it. None that's picked ever gets as far.
pub(crate) const SONGS_FOLDER: u64 = 1 << 32;

/// A folder that dawai may read the sounds in. Nothing in it is changed but dawai's own songs: see [`ForSongs`].
pub struct ToBrowse {
    name: String,
    path: PathBuf,
    /// The person's home folder.
    home: PathBuf,
}

impl PartialEq for ToBrowse {
    fn eq(&self, other: &ToBrowse) -> bool {
        self.path == other.path
    }
}

/// A folder that exports may go in, and that isn't looked through.
pub struct ForExports {
    name: String,
    path: PathBuf,
    /// The person's home folder.
    home: PathBuf,
}

impl PartialEq for ForExports {
    fn eq(&self, other: &ForExports) -> bool {
        self.path == other.path
    }
}

impl ToBrowse {
    /// As if it had been picked.
    #[cfg(test)]
    pub(crate) fn of(path: &Path, home: &Path) -> ToBrowse {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        ToBrowse {
            name: name.into(),
            path: path.into(),
            home: home.into(),
        }
    }

    #[cfg(test)]
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether this is in it, going by the names alone.
    pub(crate) fn has(&self, at: &Path) -> bool {
        at.starts_with(&self.path)
    }

    /// Where it is, if it may be read now, by the same rules as when it was picked. Something else can have come in its place,
    /// also a link to elsewhere, and that wasn't picked. It touches the disk, so only the thread that reads the folder asks, and
    /// it's only for that one: it never goes to a window, an agent, a song or a log.
    pub(crate) fn may_be_read(&self) -> Result<PathBuf, Cant> {
        let real = may_be_read(&self.path, &self.home, PickFor::Browse)?;
        for folder in self.path.ancestors() {
            if fs::symlink_metadata(folder)?.is_symlink() {
                return Err(Cant::May(CantPick::NotThere));
            }
        }
        Ok(real)
    }
}

/// A folder that the person keeps songs in. dawai puts new songs in it, each whole in a folder of its own, and nothing else.
pub(crate) struct ForSongs(ForExports);

impl ForSongs {
    /// As it was picked at some time. It's only looked at once something is to go in it.
    pub fn at(path: PathBuf, home: &Path) -> ForSongs {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        ForSongs(ForExports {
            name: name.into(),
            path,
            home: home.into(),
        })
    }

    /// One that was picked just now, by the same rules as for exports.
    pub fn picked(asked: &Path, home: &Path) -> Result<ForSongs, CantPick> {
        let real = may_be_read(asked, home, PickFor::SaveIn)?;
        let real = folders::ours(&real).map_err(|_| CantPick::AnotherApp)?;
        if is_in_a_song(&real) {
            return Err(CantPick::IsASong);
        }
        // It's told and kept as text.
        match real.to_str() {
            Some(_) => Ok(ForSongs::at(real, home)),
            None => Err(CantPick::NotThere),
        }
    }

    pub fn name(&self) -> &str {
        self.0.name()
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    /// See [`ForExports::may_be_written`].
    pub fn may_be_written(&self) -> Result<PathBuf, Cant> {
        let real = self.0.may_be_written()?;
        match is_in_a_song(&real) {
            true => Err(Cant::May(CantPick::IsASong)),
            false => Ok(real),
        }
    }
}

/// Whoever throws that song away would lose what's in it too, and wouldn't know.
fn is_in_a_song(real: &Path) -> bool {
    real.ancestors().any(is_song)
}

/// Where a picked song really is. Only its folder's name and marks are looked at, so nothing is fetched.
pub(crate) fn picked_song(asked: &Path, home: &Path) -> Result<PathBuf, CantPick> {
    let real = may_be_read(asked, home, PickFor::Song)?;
    let real = folders::ours(&real).map_err(|_| CantPick::AnotherApp)?;
    if real.to_str().is_none() {
        return Err(CantPick::NotThere);
    }
    // A damaged one is opened all the same, because then the person is told what's wrong with it.
    let is_called_so = real.extension().is_some_and(|ends| ends == ENDS);
    let is_here = || fs::metadata(&real).is_ok_and(|its| !folders::is_only_online(&its));
    match is_called_so || (is_here() && is_song(&real)) {
        true => Ok(real),
        false => Err(CantPick::NotASong),
    }
}

/// Why a folder can't be read, or taken.
pub(crate) enum Cant {
    May(CantPick),
    /// What the system said. There's no path in it.
    Disk(io::Error),
}

impl From<io::Error> for Cant {
    fn from(e: io::Error) -> Cant {
        Cant::Disk(e)
    }
}

impl From<Cant> for CantPick {
    fn from(cant: Cant) -> CantPick {
        match cant {
            Cant::May(why) => why,
            Cant::Disk(_) => CantPick::NotThere,
        }
    }
}

impl ForExports {
    /// For windows.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where it was when it was picked. It never goes to a window, an agent, a song or a log. To write there, ask
    /// `may_be_written`.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Where it is, if it may be written to now, by the same rules as when it was picked. It's never made: where a disk was that's
    /// gone, that would be a folder on the Mac's own. Something else can have come in its place, also a link to elsewhere, and
    /// that wasn't picked. It touches the disk, so never on the song's thread.
    pub(crate) fn may_be_written(&self) -> Result<PathBuf, Cant> {
        let real = may_be_read(&self.path, &self.home, PickFor::Exports)?;
        let ours = folders::ours(&self.path).map_err(|_| Cant::May(CantPick::AnotherApp))?;
        match real == self.path && ours == self.path {
            true => Ok(real),
            false => Err(Cant::May(CantPick::NotThere)),
        }
    }
}

/// Those that were picked: for exports since dawai started, and to look through ever, until they're taken out. A number is
/// never given twice, whatever it's for.
pub struct Picked {
    home: Option<PathBuf>,
    all: Mutex<All>,
    /// None if nothing is kept. Whoever writes has it.
    kept: Mutex<Option<Kept>>,
}

/// What's wrong with [`FOLDERS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// It couldn't be read when dawai started, so the list was empty.
    Damaged,
    /// What's in the list now isn't on the disk.
    NotSaved,
}

#[derive(Default)]
struct All {
    trouble: Option<Trouble>,
    last: u64,
    /// The person's folder of songs, if dawai was given one. It's not in the file.
    songs: Option<Arc<ToBrowse>>,
    browse: BTreeMap<u64, Arc<ToBrowse>>,
    exports: BTreeMap<u64, Arc<ForExports>>,
}

impl Picked {
    /// None yet, and nothing is kept. `home`: the person's home folder. Without it nothing is taken, because nobody could tell
    /// what's in it.
    pub fn new(home: Option<PathBuf>) -> Picked {
        let (all, kept) = Default::default();
        Picked { home, all, kept }
    }

    /// With these, as if they had been picked.
    #[cfg(test)]
    pub(crate) fn holds(paths: &[&Path]) -> Picked {
        let picked = Picked::new(None);
        for path in paths {
            let folder = ToBrowse::of(path, Path::new("/usr"));
            picked.with(|all| number(&mut all.last, &mut all.browse, folder));
        }
        picked
    }

    /// Those that are kept in dawai's own folder. If they can't be read, it begins with none and says so, for the log.
    pub fn kept(home: Option<PathBuf>, folder: &Folder) -> (Picked, Option<String>) {
        let kept = folder.keeps(FOLDERS);
        let picked = Picked::new(home);
        // Without it nothing is ever read, so what's in the file stays as it is.
        let Some(home) = &picked.home else {
            return (picked, None);
        };
        let read = match kept.read() {
            Ok(None) => Ok(All::default()),
            Ok(Some(text)) => All::read(&text, home).map_err(String::from),
            Err(e) => Err(e.to_string()),
        };
        let (all, kept, said) = match read {
            Ok(all) => (all, Some(kept), None),
            Err(why) => {
                let all = All {
                    trouble: Some(Trouble::Damaged),
                    ..All::default()
                };
                let what = "the list of folders in the browser was damaged";
                match kept.set_aside() {
                    Ok(()) => {
                        let said = format!("{what} ({why}), so it's now {FOLDERS}.damaged.");
                        (all, Some(kept), Some(said))
                    }
                    // Nothing is written over it then.
                    Err(e) => {
                        let said = format!("{what} ({why}), and it couldn't be set aside: {e}.");
                        (all, None, Some(said))
                    }
                }
            }
        };
        picked.with(|its| *its = all);
        *picked.writes() = kept;
        (picked, said)
    }

    /// Looks at the folder, as long as its disk takes for that, and gives it a number. It opens nothing in it. The same folder
    /// for the same thing keeps its number. Beside that is what it's called, without where it is.
    pub fn takes(&self, what: PickFor, asked: &Path) -> Result<(u64, String), CantPick> {
        let home = self.home.as_deref().ok_or(CantPick::NotThere)?;
        // Before the list is locked, so a disk that hangs holds up no other pick.
        let real = may_be_read(asked, home, what)?;
        // It's told and kept as text. On a Mac every path is.
        let name = real.file_name().and_then(|name| name.to_str());
        let name = name.filter(|_| real.to_str().is_some());
        let name = name.ok_or(CantPick::NotThere)?.to_string();
        let number = match what {
            PickFor::Browse => {
                let folder = ToBrowse {
                    name: name.clone(),
                    home: home.into(),
                    path: real,
                };
                self.with(|all| {
                    let is_songs = all.songs.as_deref() == Some(&folder);
                    let number = number(&mut all.last, &mut all.browse, folder);
                    if is_songs { SONGS_FOLDER } else { number }
                })
            }
            PickFor::Exports => {
                // Reading in the other app's folders is allowed, and writing never is.
                let real = folders::ours(&real).map_err(|_| CantPick::AnotherApp)?;
                let folder = ForExports {
                    name: name.clone(),
                    home: home.into(),
                    path: real,
                };
                self.with(|all| number(&mut all.last, &mut all.exports, folder))
            }
            // Those are in `known.rs`.
            PickFor::SaveIn | PickFor::Song => return Err(CantPick::NotThere),
        };
        // Also for exports, so their numbers aren't given again later.
        self.save();
        Ok((number, name))
    }

    /// This is the person's folder of songs, which is always there to look through. It's not looked at yet.
    pub(crate) fn has_songs_folder(&self, path: &Path) {
        let Some(home) = &self.home else { return };
        let folder = ToBrowse {
            name: path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            path: path.into(),
            home: home.clone(),
        };
        self.with(|all| all.songs = Some(Arc::new(folder)));
    }

    /// Those to look through: the songs folder, and then the others in the order they were picked. If somebody picked the songs
    /// folder too, it's there only once.
    pub fn all_to_browse(&self) -> Vec<(u64, Arc<ToBrowse>)> {
        self.with(|all| {
            let songs = all.songs.iter().map(|songs| (SONGS_FOLDER, songs.clone()));
            let picked = all.browse.iter();
            let picked = picked.filter(|(_, one)| Some(*one) != all.songs.as_ref());
            songs
                .chain(picked.map(|(number, one)| (*number, one.clone())))
                .collect()
        })
    }

    /// Whether somebody has picked the songs folder as well.
    pub(crate) fn has_picked_songs(&self) -> bool {
        self.with(|all| {
            all.browse
                .values()
                .any(|one| Some(one) == all.songs.as_ref())
        })
    }

    /// One of those to look through, or a folder in it, to put a new song in. `way`: the names of the folders from that one on.
    pub(crate) fn for_songs(&self, number: u64, way: &[String]) -> Option<ForSongs> {
        let folder = self.with(|all| match number {
            SONGS_FOLDER => all.songs.clone(),
            _ => all.browse.get(&number).cloned(),
        })?;
        let path = way
            .iter()
            .fold(folder.path.clone(), |at, name| at.join(name));
        Some(ForSongs::at(path, &folder.home))
    }

    /// Takes it out of the list of those to look through, but for the songs folder. Nothing on its disk is touched. The list is
    /// only on the disk after [`save`](Self::save).
    pub(crate) fn takes_out(&self, number: u64) -> bool {
        self.with(|all| all.browse.remove(&number).is_some())
    }

    pub fn trouble(&self) -> Option<Trouble> {
        self.with(|all| all.trouble)
    }

    /// Writes the list down as it is now.
    pub(crate) fn save(&self) {
        // One at a time, and each writes the newest.
        let kept = self.writes();
        let written = kept
            .as_ref()
            .map(|kept| kept.write(&self.with(|all| all.text())));
        self.with(|all| match written {
            Some(Ok(())) => all.trouble = None,
            Some(Err(_)) => all.trouble = Some(Trouble::NotSaved),
            None => {}
        });
    }

    fn writes(&self) -> MutexGuard<'_, Option<Kept>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn for_exports(&self, number: u64) -> Option<Arc<ForExports>> {
        self.with(|all| all.exports.get(&number).cloned())
    }

    fn with<T>(&self, does: impl FnOnce(&mut All) -> T) -> T {
        does(&mut self.all.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl All {
    fn text(&self) -> String {
        let folders = self.browse.iter().map(
            |(number, one)| json!({"number": number, "name": one.name, "path": one.path.to_str()}),
        );
        let folders: Vec<Value> = folders.collect();
        format!("{:#}\n", json!({"last": self.last, "folders": folders}))
    }

    /// Why not has nothing of what's in it.
    fn read(text: &[u8], home: &Path) -> Result<All, &'static str> {
        let read: Value = serde_json::from_slice(text).map_err(|_| "it isn't JSON")?;
        let mut all = All {
            last: read["last"].as_u64().ok_or("it has no last number")?,
            ..All::default()
        };
        for one in read["folders"].as_array().ok_or("it has no folders")? {
            let number = one["number"].as_u64().filter(|number| *number > 0);
            let number = number.ok_or("a folder has no number")?;
            let name = one["name"].as_str().filter(|name| !name.is_empty());
            let path = one["path"].as_str().map(PathBuf::from);
            let path = path.filter(|path| path.is_absolute());
            let folder = ToBrowse {
                name: name.ok_or("a folder has no name")?.into(),
                path: path.ok_or("it doesn't say where a folder is")?,
                home: home.into(),
            };
            if all.browse.insert(number, Arc::new(folder)).is_some() {
                return Err("two folders have one number");
            }
            all.last = all.last.max(number);
        }
        Ok(all)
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

/// What may be picked in `Library`: iCloud Drive, though nobody sees it there, and to look through also other clouds, such as
/// Dropbox, and the Mac's own loops.
const FOR_EXPORTS: [&str; 1] = ["Mobile Documents"];
const TO_BROWSE: [&str; 3] = ["Mobile Documents", "CloudStorage", "Audio"];

/// Where the folder really is. Refused if reading it would make the Mac ask about one place after another.
fn may_be_read(asked: &Path, home: &Path, what: PickFor) -> Result<PathBuf, Cant> {
    const NOT_THERE: Cant = Cant::May(CantPick::NotThere);
    if !asked.is_absolute() {
        return Err(NOT_THERE);
    }
    let real = fs::canonicalize(asked)?;
    if !fs::metadata(&real)?.is_dir() {
        return Err(NOT_THERE);
    }
    let home = fs::canonicalize(home)?;
    let picked = which(&real).ok_or(NOT_THERE)?;
    let is_picked = |folder: &Path| which(folder) == Some(picked);
    if DISK.iter().any(|disk| is_picked(Path::new(disk))) {
        return Err(Cant::May(CantPick::WholeDisk));
    }
    if home.ancestors().any(is_picked) {
        return Err(Cant::May(CantPick::Home));
    }
    let library = home.join("Library");
    let fine: &[&str] = match what {
        PickFor::Browse => &TO_BROWSE,
        PickFor::Exports | PickFor::SaveIn | PickFor::Song => &FOR_EXPORTS,
    };
    let is_fine = || fine.iter().any(|one| is_in(&real, &library.join(one)));
    if is_in(&real, &library) && !is_fine() {
        return Err(Cant::May(CantPick::Library));
    }
    Ok(real)
}

/// Whether it's this folder, or in it. Both have to be there.
pub(crate) fn is_in(real: &Path, folder: &Path) -> bool {
    let folder = which(folder);
    folder.is_some() && real.ancestors().any(|one| which(one) == folder)
}

/// Which folder it is, whatever its path: on a Mac the same one can have several, such as in capitals. None if it isn't there.
fn which(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let found = fs::metadata(path).ok()?;
    Some((found.dev(), found.ino()))
}

#[cfg(test)]
mod tests;

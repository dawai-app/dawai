//! What saving asks of a disk, in small steps. A crash can come between any two, or halfway through one, and until
//! something is synced it may or may not have reached the disk. The tests have a disk of their own that does just that.
use super::IN_USE;
use crate::folders;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

/// One song's folder. A file in a folder in it is called `samples/name`.
pub trait Disk: Send {
    /// Nothing, if there's no such file.
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>>;
    /// How many bytes are in it. Nothing, if there's no such file.
    fn size(&mut self, name: &str) -> io::Result<Option<u64>> {
        Ok(self.read(name)?.map(|all| all.len() as u64))
    }
    /// Makes a file with this in it, or empties the one there first.
    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()>;
    /// Cuts a file off after so many bytes, and adds this. Refused if it's shorter than that, or isn't there.
    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()>;
    /// When this returns, what's in the file is on disk, whoever wrote it.
    fn sync(&mut self, name: &str) -> io::Result<()>;
    /// Gives a file the name of another, which is then gone. Or gives a folder another name, with what's in it: refused if a
    /// folder there has anything in it.
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
    fn remove(&mut self, name: &str) -> io::Result<()>;
    /// When this returns, which files are in this folder, and their names, is on disk. `""` is the song's own.
    fn sync_names(&mut self, folder: &str) -> io::Result<()>;
    /// Makes a folder, if it isn't there yet. The one it's in has to be there.
    fn make_folder(&mut self, name: &str) -> io::Result<()>;
    /// What the files and folders in a folder are called, but for the ones macOS puts beside others on some disks, such as
    /// `._song.jsonl` on exFAT. Nothing, if there's no such folder.
    fn names(&mut self, folder: &str) -> io::Result<Vec<String>>;
    /// The song goes on somewhere else, and this one's folder is found by a [`Place`] of its own from here on.
    fn stays_behind(&mut self, _its: Place) {}
}

/// So that the thread that saves can go on in another song's folder.
impl Disk for Box<dyn Disk> {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        (**self).read(name)
    }
    fn size(&mut self, name: &str) -> io::Result<Option<u64>> {
        (**self).size(name)
    }
    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()> {
        (**self).write(name, all)
    }
    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()> {
        (**self).add(name, after, more)
    }
    fn sync(&mut self, name: &str) -> io::Result<()> {
        (**self).sync(name)
    }
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        (**self).rename(from, to)
    }
    fn remove(&mut self, name: &str) -> io::Result<()> {
        (**self).remove(name)
    }
    fn sync_names(&mut self, folder: &str) -> io::Result<()> {
        (**self).sync_names(folder)
    }
    fn make_folder(&mut self, name: &str) -> io::Result<()> {
        (**self).make_folder(name)
    }
    fn names(&mut self, folder: &str) -> io::Result<Vec<String>> {
        (**self).names(folder)
    }
    fn stays_behind(&mut self, its: Place) {
        (**self).stays_behind(its);
    }
}

/// The folder a file is in.
fn folder_of(name: &str) -> &str {
    name.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// What a file is called until it's all there.
pub(super) fn half(name: &str) -> String {
    format!("{name}.new")
}

/// Puts a whole file in the place of another. After a crash it's one or the other. If it fails, the room it took is free
/// again: the history may need it.
pub(super) fn swap_in(disk: &mut impl Disk, name: &str, all: &[u8]) -> io::Result<()> {
    let new = half(name);
    let written = disk.write(&new, all);
    let there = written.and_then(|()| disk.sync(&new));
    if let Err(e) = there.and_then(|()| disk.rename(&new, name)) {
        let _ = disk.remove(&new);
        return Err(e);
    }
    disk.sync_names(folder_of(name))
}

/// Where an open song's folder is. Every clone is the same one, and nobody keeps the path beside it: whoever needs it asks here
/// each time, because the folder can get another place while the song is open. Asking never waits for a disk.
///
/// If somebody moves or renames the folder, whoever reads or writes in it next finds that it isn't there. Only then the system is
/// asked where it is, and what it says is believed only if it's the very folder whose lock this song holds. It's asked again each
/// time, so a song that's taken out of the Bin is saved again by itself.
///
/// After a "Save as" the open song's folder is another one, and every clone goes along with it.
#[derive(Clone)]
pub struct Place(Arc<Where>);

struct Where {
    /// **Nothing else is ever locked, and nobody is told anything, while this is:** the list of songs asks it while it's locked itself.
    at: Mutex<At>,
    keeps_up: OnceLock<Box<dyn KeepsUp>>,
    /// One at a time looks where it is, and everybody has heard before the next does.
    looks: Mutex<()>,
}

#[derive(Clone)]
struct At {
    path: PathBuf,
    /// The disk's numbers for its `in-use`.
    its: Option<Which>,
    /// The file whose lock says that nobody else is saving here. Without it, nothing is ever written.
    in_use: Option<Weak<File>>,
}

/// So often in a row something is done again because the folder was moved in the middle of it. Nobody does that faster.
const MOVES: usize = 6;

/// What a file is, whatever its path: its disk, and its number there.
pub(super) type Which = (u64, u64);

/// Whoever knows where files are, and has to hear of it when the folder of an open song gets another place.
pub trait KeepsUp: Send + Sync {
    /// Where the system says that this file is now. It may be wrong: that's looked at.
    fn where_is(&self, file: &File) -> io::Result<PathBuf>;
    /// The song's folder was at `from`, and is at `to`. Whatever reads or writes in it waits until this is done, so never the song's
    /// own thread.
    fn has_moved(&self, from: &Path, to: &Path);
    /// Something is about to be written in the song's folder. That's several times for each save.
    fn writes(&self) {}
    /// After a "Save as" the open song is in another folder, `now`, and `before` is the song it came from, which is closed next. Nothing is
    /// written in the new one until this is done. It's on the thread that saves.
    fn goes_on(&self, _before: &Place, _now: &Path) {}
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.debug_tuple("Place").field(&self.at()).finish()
    }
}

impl Place {
    fn new(path: PathBuf, in_use: Option<&Arc<File>>) -> Place {
        Place::of(At {
            path,
            its: in_use.and_then(|file| file.metadata().ok().map(|its| which(&its))),
            in_use: in_use.map(Arc::downgrade),
        })
    }

    fn of(at: At) -> Place {
        Place(Arc::new(Where {
            at: Mutex::new(at),
            keeps_up: OnceLock::new(),
            looks: Mutex::default(),
        }))
    }

    /// The open song goes on in this folder, whose `in-use` this is: everybody who asks here from now on is told that one. First
    /// `stays` gets a place of its own for the song that was here. Then whoever keeps up hears of it.
    pub(super) fn goes_on_in(&self, path: &Path, in_use: &Arc<File>, stays: impl FnOnce(Place)) {
        // Nobody looks meanwhile where the song before is.
        let _one_at_a_time = lock(&self.0.looks);
        let now = Place::new(path.into(), Some(in_use));
        let now = lock(&now.0.at).clone();
        let before = Place::of(lock(&self.0.at).clone());
        stays(before.clone());
        *lock(&self.0.at) = now;
        if let Some(keeps_up) = self.0.keeps_up.get() {
            keeps_up.goes_on(&before, path);
        }
    }

    /// The song's own folder, as far as it's known. Once the song is closed it's where that was last.
    pub fn at(&self) -> PathBuf {
        lock(&self.0.at).path.clone()
    }

    /// From here on the song goes on where its folder is, and this hears of it. Without one it isn't saved while that's somewhere
    /// else. Only the first counts.
    pub fn is_kept_up_by(&self, keeps_up: impl KeepsUp + 'static) {
        let _ = self.0.keeps_up.set(Box::new(keeps_up));
    }

    /// Whether the song's folder is still where it was last, and not another song's. Also once it's closed. It asks the disk.
    pub fn is_here(&self) -> bool {
        let At { path, its, .. } = lock(&self.0.at).clone();
        its.is_some_and(|its| is_it(&path, its))
    }

    /// Files are opened by their path, and the folder there can have become another one since. That one isn't locked by
    /// this, and its song would be written over.
    ///
    /// It's told by the number the disk gives `in-use`. Nothing may ever be written in that file: on exFAT an empty file
    /// gets another number once something is. Nor is the number kept for the next opening.
    ///
    /// Gives where the folder is, also if somebody has moved it, and an error if it's nowhere or the song is closed. It asks the disk,
    /// and can tell others of a move, so never on the song's thread, nor with anything locked.
    pub fn finds(&self) -> io::Result<PathBuf> {
        let At {
            path: at, in_use, ..
        } = lock(&self.0.at).clone();
        let Some(in_use) = in_use else {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "dawai isn't allowed to write in the song's folder",
            ));
        };
        let Some(in_use) = in_use.upgrade() else {
            return Err(io::Error::other("the song is closed"));
        };
        let its = which(&in_use.metadata()?);
        if is_it(&at, its) {
            return Ok(at);
        }
        if let Some(now) = self.looks(&in_use, its) {
            return Ok(now);
        }
        // Windows and agents are told this, and neither ever gets a path.
        let lay_in = at.parent().and_then(Path::file_name);
        let lay_in = lay_in.unwrap_or_default().to_string_lossy();
        Err(io::Error::new(
            ErrorKind::NotFound,
            format!("the song's folder isn't in “{lay_in}” any more"),
        ))
    }

    fn is_now(&self, path: PathBuf) {
        lock(&self.0.at).path = path;
    }

    /// The folder isn't where it was. Gives where it is, once everybody knows, or nothing if it's nowhere to save a song in.
    fn looks(&self, in_use: &File, its: Which) -> Option<PathBuf> {
        let keeps_up = self.0.keeps_up.get()?;
        let _one_at_a_time = lock(&self.0.looks);
        for _ in 0..MOVES {
            let At {
                path: from,
                its: now,
                ..
            } = lock(&self.0.at).clone();
            // The song has gone on in another folder since.
            if now != Some(its) {
                return Some(from);
            }
            // Another thread has just found it, or it's back. And telling everybody can take a while, so it's looked at after that.
            if is_it(&from, its) {
                return Some(from);
            }
            let file = keeps_up.where_is(in_use).ok()?;
            let to = file.parent()?;
            // Where a song isn't opened it isn't saved either, such as in the other app's folders.
            let may_be = !is_in_a_bin(to) && folders::ours(to).is_ok_and(|real| real == to);
            if !may_be || !is_it(to, its) {
                return None;
            }
            self.is_now(to.into());
            keeps_up.has_moved(&from, to);
        }
        Some(self.at())
    }
}

pub(super) fn which(its: &fs::Metadata) -> Which {
    (its.dev(), its.ino())
}

/// Whether this is the folder whose `in-use` has these numbers.
pub(super) fn is_it(folder: &Path, its: Which) -> bool {
    let there = fs::symlink_metadata(folder.join(IN_USE));
    there.is_ok_and(|there| which(&there) == its)
}

/// To the Mac a Bin is a folder like any other: `.Trash` in the home folder, and `.Trashes` on other disks. Saving there would seem
/// safe until somebody empties it.
pub fn is_in_a_bin(folder: &Path) -> bool {
    let is_a_bin = |name: &OsStr| {
        let bins = [".Trash", ".Trashes"];
        bins.iter().any(|bin| name.eq_ignore_ascii_case(bin))
    };
    folder.components().any(|part| is_a_bin(part.as_os_str()))
}

/// A folder on the Mac's own disk.
#[derive(Debug)]
pub(super) struct Folder {
    place: Place,
    /// The file whose lock says that nobody else is saving here, for the one that keeps it. Once that goes, the song is closed.
    keeps: Option<Arc<File>>,
    /// What was written last, still open: syncing it then also reports what went wrong while writing.
    written: Option<(String, File)>,
}

impl Folder {
    pub fn new(path: PathBuf, in_use: Option<File>) -> Folder {
        let keeps = in_use.map(Arc::new);
        Folder {
            place: Place::new(path, keeps.as_ref()),
            keeps,
            written: None,
        }
    }

    /// The same folder, for something else to work in for as long as this one is open.
    pub fn another(&self) -> Folder {
        Folder {
            place: self.place.clone(),
            keeps: None,
            written: None,
        }
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    /// The song in this folder is the open one from here on, and is found by `place` as that one was. `stays`: see
    /// [`Place::goes_on_in`]. Nothing, if nobody has it locked.
    pub fn goes_on_as(&mut self, place: &Place, stays: impl FnOnce(Place)) {
        if let Some(in_use) = &self.keeps {
            place.goes_on_in(&self.place.at(), in_use, stays);
            self.place = place.clone();
        }
    }

    /// Where to read this file. It asks the disk. If the folder is gone, it's where that was.
    pub fn to_read(&self, name: &str) -> PathBuf {
        self.may_read().join(name)
    }

    fn may_read(&self) -> PathBuf {
        self.place.finds().unwrap_or_else(|_| self.place.at())
    }

    /// Reads something in the folder, which is here. See [`once_it_rests`].
    pub fn reads<T>(&self, reads: impl FnMut(&Path) -> io::Result<T>) -> io::Result<T> {
        once_it_rests(|| Ok(self.may_read()), reads)
    }

    fn writes<T>(&self, writes: impl FnMut(&Path) -> io::Result<T>) -> io::Result<T> {
        once_it_rests(|| self.may_write(), writes)
    }

    /// It was made under another name.
    pub fn is_now(&mut self, path: PathBuf) {
        self.place.is_now(path);
    }

    /// Before anything is written. Gives where the folder is.
    fn may_write(&self) -> io::Result<PathBuf> {
        let at = self.place.finds()?;
        if let Some(keeps_up) = self.place.0.keeps_up.get() {
            keeps_up.writes();
        }
        Ok(at)
    }
}

/// Somebody can move the folder between the look where it is and what's done there. Then nothing is found in the old place, as if it
/// weren't in the song, so it's done again in the new one. That something isn't there counts only once it's said twice in one place:
/// the folder can have been away and back.
///
/// **Only what said that something isn't there is done again,** and `does` has changed nothing then: it opens a file, and what's
/// written in that comes after this, or it's a single step of the disk's. So no line is ever added twice.
fn once_it_rests<T>(
    finds: impl Fn() -> io::Result<PathBuf>,
    mut does: impl FnMut(&Path) -> io::Result<T>,
) -> io::Result<T> {
    let (mut at, mut is_sure) = (finds()?, false);
    for _ in 0..MOVES {
        let done = does(&at);
        if !matches!(&done, Err(e) if e.kind() == ErrorKind::NotFound) {
            return done;
        }
        let now = finds()?;
        if now == at && is_sure {
            return done;
        }
        is_sure = now == at;
        at = now;
    }
    Err(io::Error::other(Moving))
}

/// The folder was somewhere else each time. So nobody knows what's in it just now, and it's never said that something isn't there.
#[derive(Debug)]
struct Moving;

impl std::fmt::Display for Moving {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "the song's folder is being moved")
    }
}

impl std::error::Error for Moving {}

/// Whether that's all that was wrong. Then it's worth asking again in a moment.
pub fn is_being_moved(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|why| why.is::<Moving>())
}

/// Nothing, if it says that there's no such file.
fn if_there<T>(read: io::Result<T>) -> io::Result<Option<T>> {
    match read {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

/// Where to write this file. A folder that's a link would take it somewhere else.
fn to_write_in(at: &Path, name: &str) -> io::Result<PathBuf> {
    let mut folder = folder_of(name);
    while !folder.is_empty() {
        if at.join(folder).is_symlink() {
            let why = format!("{folder} is a link, and should be a folder");
            return Err(io::Error::other(why));
        }
        folder = folder_of(folder);
    }
    Ok(at.join(name))
}

/// One that has to be there, at this path. Someone can have taken it away while the song is open.
fn open(path: &Path, name: &str) -> io::Result<File> {
    let file = File::options().write(true).open(path);
    file.map_err(|e| match e.kind() {
        ErrorKind::NotFound => io::Error::new(
            ErrorKind::NotFound,
            format!("the file {name} is gone from the song's folder"),
        ),
        _ => e,
    })
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Closing the file isn't enough: a program that's just being started, such as a helper for players, has it open
        // too for a moment. If this fails, there was no lock.
        if let Some(in_use) = &self.keeps {
            let _ = in_use.unlock();
        }
    }
}

impl Disk for Folder {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        // In a song from someone else it could also be a pipe that never answers, or a link to something without an end.
        if_there(self.reads(|at| {
            let path = at.join(name);
            match fs::metadata(&path)?.is_file() {
                true => fs::read(path),
                false => Err(io::Error::other("it isn't a file")),
            }
        }))
    }

    fn size(&mut self, name: &str) -> io::Result<Option<u64>> {
        if_there(self.reads(|at| {
            let there = fs::metadata(at.join(name))?;
            match there.is_file() {
                true => Ok(there.len()),
                false => Err(io::Error::other("it isn't a file")),
            }
        }))
    }

    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()> {
        let mut file = self.writes(|at| {
            let path = to_write_in(at, name)?;
            // A link would take it somewhere else, and a pipe would wait for ever.
            if fs::symlink_metadata(&path).is_ok_and(|there| !there.is_file()) {
                fs::remove_file(&path)?;
            }
            File::create(path)
        })?;
        file.write_all(all)?;
        self.written = Some((name.into(), file));
        Ok(())
    }

    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()> {
        // Opened by its name each time, so it's noticed if someone has taken the folder away.
        let mut file = self.writes(|at| {
            let path = to_write_in(at, name)?;
            if path.is_symlink() {
                return Err(io::Error::other(format!("{name} is a link, not a file")));
            }
            open(&path, name)
        })?;
        let there = file.metadata()?.len();
        if there < after {
            let less = format!("{name} is shorter than dawai left it: {there} bytes, not {after}");
            return Err(io::Error::other(less));
        }
        if there > after {
            file.set_len(after)?;
        }
        file.seek(SeekFrom::Start(after))?;
        file.write_all(more)?;
        self.written = Some((name.into(), file));
        Ok(())
    }

    fn sync(&mut self, name: &str) -> io::Result<()> {
        to_write_in(&self.may_write()?, name)?;
        let file = match self.written.take().filter(|(written, _)| written == name) {
            Some((_, file)) => file,
            None => self.writes(|at| open(&to_write_in(at, name)?, name))?,
        };
        // On a Mac this waits until it's on the disk itself, and not only in the disk's own memory.
        file.sync_all()
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        // Both in the same place, wherever that is.
        self.writes(|at| fs::rename(to_write_in(at, from)?, to_write_in(at, to)?))
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.may_write()?;
        self.written = None;
        self.writes(|at| fs::remove_file(to_write_in(at, name)?))
    }

    fn sync_names(&mut self, folder: &str) -> io::Result<()> {
        self.writes(|at| File::open(at.join(folder)))?.sync_all()
    }

    fn make_folder(&mut self, name: &str) -> io::Result<()> {
        self.writes(|at| {
            let path = to_write_in(at, &format!("{name}/"))?;
            match fs::create_dir(&path) {
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    match fs::metadata(&path)?.is_dir() {
                        true => Ok(()),
                        false => Err(e),
                    }
                }
                done => done,
            }
        })
    }

    fn names(&mut self, folder: &str) -> io::Result<Vec<String>> {
        // Once it's open it's the same folder, wherever it goes.
        let Some(files) = if_there(self.reads(|at| fs::read_dir(at.join(folder))))? else {
            return Ok(vec![]);
        };
        let names = files.map(|file| Ok(file?.file_name().into_string()));
        let names: io::Result<Vec<_>> = names.collect();
        // One that isn't text isn't ours.
        let names = names?.into_iter().filter_map(Result::ok);
        Ok(names.filter(|name| !name.starts_with("._")).collect())
    }

    fn stays_behind(&mut self, its: Place) {
        self.place = its;
    }
}

//! What saving asks of a disk, in small steps. A crash can come between any two, or halfway through one, and until
//! something is synced it may or may not have reached the disk. The tests have a disk of their own that does just that.
use super::IN_USE;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak};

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
#[derive(Clone, Debug)]
pub struct Place(Arc<Mutex<PathBuf>>);

impl Place {
    pub(super) fn new(path: PathBuf) -> Place {
        Place(Arc::new(Mutex::new(path)))
    }

    /// The song's own folder, as far as it's known. Once the song is closed it's where that was last.
    pub fn at(&self) -> PathBuf {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn is_now(&self, path: PathBuf) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = path;
    }
}

/// A folder on the Mac's own disk.
#[derive(Debug)]
pub(super) struct Folder {
    place: Place,
    /// The file whose lock says that nobody else is saving here. Without it, nothing is ever written.
    in_use: Option<Weak<File>>,
    /// The same, for the one that keeps it. Once that goes, the song is closed.
    keeps: Option<Arc<File>>,
    /// What was written last, still open: syncing it then also reports what went wrong while writing.
    written: Option<(String, File)>,
}

impl Folder {
    pub fn new(path: PathBuf, in_use: Option<File>) -> Folder {
        let keeps = in_use.map(Arc::new);
        Folder {
            place: Place::new(path),
            in_use: keeps.as_ref().map(Arc::downgrade),
            keeps,
            written: None,
        }
    }

    /// The same folder, for something else to work in for as long as this one is open.
    pub fn another(&self) -> Folder {
        Folder {
            place: self.place.clone(),
            in_use: self.in_use.clone(),
            keeps: None,
            written: None,
        }
    }

    pub fn place(&self) -> &Place {
        &self.place
    }

    /// Where to read this file.
    pub fn to_read(&self, name: &str) -> PathBuf {
        self.place.at().join(name)
    }

    /// It was made under another name.
    pub fn is_now(&mut self, path: PathBuf) {
        self.place.is_now(path);
    }

    /// Files are opened by their path, and the folder there can have become another one since. That one isn't locked by
    /// this, and its song would be written over.
    ///
    /// It's told by the number the disk gives `in-use`. Nothing may ever be written in that file: on exFAT an empty file
    /// gets another number once something is. Nor is the number kept for the next opening.
    ///
    /// Gives where the folder is.
    fn may_write(&self) -> io::Result<PathBuf> {
        let Some(in_use) = &self.in_use else {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "dawai isn't allowed to write in the song's folder",
            ));
        };
        let Some(in_use) = in_use.upgrade() else {
            return Err(io::Error::other("the song is closed"));
        };
        let at = self.place.at();
        let there = fs::symlink_metadata(at.join(IN_USE));
        let ours = in_use.metadata()?;
        if there.is_ok_and(|there| (there.dev(), there.ino()) == (ours.dev(), ours.ino())) {
            return Ok(at);
        }
        // Windows and agents are told this, and neither ever gets a path.
        let lay_in = at.parent().and_then(Path::file_name);
        let lay_in = lay_in.unwrap_or_default().to_string_lossy();
        Err(io::Error::new(
            ErrorKind::NotFound,
            format!("the song's folder isn't in “{lay_in}” any more"),
        ))
    }

    /// Where to write this file. A folder that's a link would take it somewhere else.
    fn to_write(&self, name: &str) -> io::Result<PathBuf> {
        to_write_in(&self.may_write()?, name)
    }
}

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
        let path = self.to_read(name);
        // In a song from someone else it could also be a pipe that never answers, or a link to something without an end.
        match fs::metadata(&path) {
            Ok(there) if !there.is_file() => Err(io::Error::other("it isn't a file")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            _ => fs::read(path).map(Some),
        }
    }

    fn size(&mut self, name: &str) -> io::Result<Option<u64>> {
        match fs::metadata(self.to_read(name)) {
            Ok(there) if !there.is_file() => Err(io::Error::other("it isn't a file")),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            there => Ok(Some(there?.len())),
        }
    }

    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()> {
        let path = self.to_write(name)?;
        // A link would take it somewhere else, and a pipe would wait for ever.
        if fs::symlink_metadata(&path).is_ok_and(|there| !there.is_file()) {
            fs::remove_file(&path)?;
        }
        let mut file = File::create(path)?;
        file.write_all(all)?;
        self.written = Some((name.into(), file));
        Ok(())
    }

    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()> {
        let path = self.to_write(name)?;
        if path.is_symlink() {
            return Err(io::Error::other(format!("{name} is a link, not a file")));
        }
        // Opened by its name each time, so it's noticed if someone has taken the folder away.
        let mut file = open(&path, name)?;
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
        let path = self.to_write(name)?;
        let file = match self.written.take().filter(|(written, _)| written == name) {
            Some((_, file)) => file,
            None => open(&path, name)?,
        };
        // On a Mac this waits until it's on the disk itself, and not only in the disk's own memory.
        file.sync_all()
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        // Both in the same place, wherever that is.
        let at = self.may_write()?;
        fs::rename(to_write_in(&at, from)?, to_write_in(&at, to)?)
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        let path = self.to_write(name)?;
        self.written = None;
        fs::remove_file(path)
    }

    fn sync_names(&mut self, folder: &str) -> io::Result<()> {
        File::open(self.may_write()?.join(folder))?.sync_all()
    }

    fn make_folder(&mut self, name: &str) -> io::Result<()> {
        let path = self.to_write(&format!("{name}/"))?;
        match fs::create_dir(&path) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists && path.is_dir() => Ok(()),
            done => done,
        }
    }

    fn names(&mut self, folder: &str) -> io::Result<Vec<String>> {
        let files = match fs::read_dir(self.to_read(folder)) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
            files => files?,
        };
        let names = files.map(|file| Ok(file?.file_name().into_string()));
        let names: io::Result<Vec<_>> = names.collect();
        // One that isn't text isn't ours.
        let names = names?.into_iter().filter_map(Result::ok);
        Ok(names.filter(|name| !name.starts_with("._")).collect())
    }
}

//! What saving asks of a disk, in small steps. A crash can come between any two, or halfway through one, and until
//! something is synced it may or may not have reached the disk. The tests have a disk of their own that does just that.
use super::IN_USE;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Seek, SeekFrom, Write};
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

/// One song's folder.
pub trait Disk: Send {
    /// Nothing, if there's no such file.
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>>;
    /// Makes a file with this in it, or empties the one there first.
    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()>;
    /// Cuts a file off after so many bytes, and adds this. Refused if it's shorter than that, or isn't there.
    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()>;
    /// When this returns, what's in the file is on disk, whoever wrote it.
    fn sync(&mut self, name: &str) -> io::Result<()>;
    /// Gives a file the name of another, which is then gone.
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()>;
    fn remove(&mut self, name: &str) -> io::Result<()>;
    /// When this returns, which files there are, and their names, is on disk.
    fn sync_names(&mut self) -> io::Result<()>;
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
    disk.sync_names()
}

/// A folder on the Mac's own disk.
pub(super) struct Folder {
    path: PathBuf,
    /// The file whose lock says that nobody else is saving here. Without it, nothing is ever written.
    in_use: Option<File>,
    /// What was written last, still open: syncing it then also reports what went wrong while writing.
    written: Option<(String, File)>,
}

impl Folder {
    pub fn new(path: PathBuf, in_use: Option<File>) -> Folder {
        Folder {
            path,
            in_use,
            written: None,
        }
    }

    /// It was made under another name.
    pub fn is_now(&mut self, path: PathBuf) {
        self.path = path;
    }

    /// Files are opened by their path, and the folder there can have become another one since. That one isn't locked by
    /// this, and its song would be written over.
    ///
    /// It's told by the number the disk gives `in-use`. Nothing may ever be written in that file: on exFAT an empty file
    /// gets another number once something is. Nor is the number kept for the next opening.
    fn may_write(&self) -> io::Result<()> {
        let Some(in_use) = &self.in_use else {
            return Err(io::Error::new(
                ErrorKind::PermissionDenied,
                "dawai isn't allowed to write in the song's folder",
            ));
        };
        let there = fs::symlink_metadata(self.path.join(IN_USE));
        let ours = in_use.metadata()?;
        if there.is_ok_and(|there| (there.dev(), there.ino()) == (ours.dev(), ours.ino())) {
            return Ok(());
        }
        let path = self.path.display();
        Err(io::Error::new(
            ErrorKind::NotFound,
            format!("the song's folder isn't at {path} any more"),
        ))
    }
}

impl Folder {
    /// One that has to be there. Someone can have taken it away while the song is open.
    fn open(&self, name: &str) -> io::Result<File> {
        let file = File::options().write(true).open(self.path.join(name));
        file.map_err(|e| match e.kind() {
            ErrorKind::NotFound => io::Error::new(
                ErrorKind::NotFound,
                format!("the file {name} is gone from the song's folder"),
            ),
            _ => e,
        })
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Closing the file isn't enough: a program that's just being started, such as a helper for players, has it open
        // too for a moment. If this fails, there was no lock.
        if let Some(in_use) = &self.in_use {
            let _ = in_use.unlock();
        }
    }
}

impl Disk for Folder {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        match fs::read(self.path.join(name)) {
            Ok(all) => Ok(Some(all)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()> {
        self.may_write()?;
        let path = self.path.join(name);
        // A link would take it somewhere else.
        if path.is_symlink() {
            fs::remove_file(&path)?;
        }
        let mut file = File::create(path)?;
        file.write_all(all)?;
        self.written = Some((name.into(), file));
        Ok(())
    }

    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()> {
        self.may_write()?;
        let path = self.path.join(name);
        if path.is_symlink() {
            return Err(io::Error::other(format!("{name} is a link, not a file")));
        }
        // Opened by its name each time, so it's noticed if someone has taken the folder away.
        let mut file = self.open(name)?;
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
        self.may_write()?;
        let file = match self.written.take().filter(|(written, _)| written == name) {
            Some((_, file)) => file,
            None => self.open(name)?,
        };
        // On a Mac this waits until it's on the disk itself, and not only in the disk's own memory.
        file.sync_all()
    }

    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.may_write()?;
        fs::rename(self.path.join(from), self.path.join(to))
    }

    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.may_write()?;
        self.written = None;
        fs::remove_file(self.path.join(name))
    }

    fn sync_names(&mut self) -> io::Result<()> {
        self.may_write()?;
        File::open(&self.path)?.sync_all()
    }
}

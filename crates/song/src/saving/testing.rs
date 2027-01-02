//! Saving one step at a time, on any disk, so a test can stop it wherever it likes. The program uses
//! [`Saver`](super::Saver), which does the same on a thread.
use super::samples::{add, put_back};
use super::write::{Whole, Writer};
use super::{
    Begun, Beside, CantOpen, CantVersion, Disk, Ending, MadeVersion, NewVersion, Note, Opened,
    ReadVersion, Versions, begin, open_on,
};
use crate::aside::{LOT, Numbers};
use crate::{Nodes, People, Song};
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The song as [`make_from`](super::make_from) begins with it, and the last number that was given out before.
pub fn made_before(song: Song) -> (Song, u64) {
    let last = song.given().changes;
    (song.without_history(), last)
}

pub struct Steps<D> {
    writer: Writer<D>,
    aside: Numbers,
    pub people: People,
    pub beside: Beside,
}

impl<D: Disk> Steps<D> {
    /// The files of a new song, or of one from [`made_before`].
    pub fn make(disk: D, song: &Song) -> io::Result<Steps<D>> {
        let given = song.given();
        let aside = given.plus(LOT);
        let writer = Writer::make(disk, song.records().clone(), given.changes, aside)?;
        Ok(Steps {
            writer,
            aside,
            people: People::default(),
            beside: Beside::default(),
        })
    }

    /// The files of a song that this one is to go on in: see [`Half`](super::Half).
    pub fn half<E: Disk>(&self, disk: E, song: &Song) -> io::Result<Steps<E>> {
        let aside = song.given().plus(LOT);
        let whole = Whole::of(song, &self.people, &self.beside);
        let mut writer = Writer::make_whole(disk, whole, aside)?;
        writer.find_versions()?;
        Ok(Steps {
            writer,
            aside,
            people: self.people.clone(),
            beside: self.beside.clone(),
        })
    }

    /// `half` gets everything that came since. Then it can have its name, and the song goes on there. Gives what couldn't be read here.
    pub fn catches_up<E: Disk>(
        &mut self,
        half: &mut Steps<E>,
        song: &Song,
    ) -> io::Result<Vec<String>> {
        let more = song.shared_since(half.writer.last());
        let more: Vec<_> = more.cloned().collect();
        let aside = self.aside.max(song.given().plus(LOT));
        let left_out = half.writer.catches_up(&mut self.writer, &more, aside)?;
        (half.aside, half.people, half.beside) = (aside, self.people.clone(), self.beside.clone());
        Ok(left_out)
    }

    /// The song, and what was wrong with it.
    pub fn open(disk: D, nodes: Arc<Nodes>) -> Result<(Song, Steps<D>, Vec<Note>), String> {
        Steps::open_as(disk, nodes, false)
    }

    /// The same, as [`open_renamed`](super::open_renamed) does it if the person is `renamed`.
    pub fn open_as(
        disk: D,
        nodes: Arc<Nodes>,
        renamed: bool,
    ) -> Result<(Song, Steps<D>, Vec<Note>), String> {
        let Begun {
            song,
            writer,
            notes,
            on_disk,
        } = begin(disk, nodes, renamed)?;
        let aside = on_disk.map_err(|e| e.to_string())?;
        let (people, beside) = (writer.people().clone(), writer.beside().clone());
        let steps = Steps {
            writer,
            aside,
            people,
            beside,
        };
        Ok((song, steps, notes))
    }

    /// As far as each count is taken: changes, then ids.
    pub fn aside(&self) -> (u64, u64) {
        (self.aside.changes, self.aside.ids)
    }

    /// Sets a lot more numbers aside.
    pub fn set_aside(&mut self) -> io::Result<()> {
        let more = self.aside.plus(LOT);
        self.writer.set_aside(more)?;
        self.aside = more;
        Ok(())
    }

    /// Adds everything new to the history.
    pub fn add(&mut self, song: &Song) -> io::Result<()> {
        let new: Vec<_> = song.shared_since(self.writer.last()).cloned().collect();
        let added = self.writer.add(&new);
        self.writer.follow_versions();
        added
    }

    pub fn write_people(&mut self) -> io::Result<()> {
        self.writer.set_people(self.people.clone());
        self.writer.write_people()
    }

    pub fn write_beside(&mut self) -> io::Result<()> {
        self.writer.set_beside(self.beside.clone());
        let went = self.writer.write_beside();
        self.writer.follow_versions();
        went
    }

    /// The song in a version, to open it.
    pub fn read_version(&mut self, number: u64) -> Result<ReadVersion, CantVersion> {
        self.writer.read_version(number)
    }

    /// Puts a recording in, and gives its file's name.
    pub fn add_sample(&mut self, contents: &[u8], ending: Ending) -> io::Result<String> {
        add(&mut self.writer.disk, contents, ending).map(|(file, _)| file)
    }

    pub fn put_back(&mut self, file: &str, contents: &[u8]) -> io::Result<bool> {
        put_back(&mut self.writer.disk, file, contents)
    }

    /// The song's versions, as they are on disk.
    pub fn versions(&mut self) -> io::Result<Versions> {
        self.writer.find_versions()?;
        Ok(self.writer.versions().expect("they've been found"))
    }

    pub fn make_version(&mut self, new: &NewVersion) -> Result<MadeVersion, CantVersion> {
        self.writer.make_version(new)
    }

    pub fn name_version(&mut self, number: u64, name: Option<String>) -> Result<(), CantVersion> {
        self.writer.name_version(number, name)
    }

    pub fn write_song(&mut self) -> io::Result<()> {
        self.writer.write_song()
    }

    /// Everything that's done when a song is closed.
    pub fn close(mut self, song: &Song) -> io::Result<D> {
        self.write_people()?;
        self.add(song)?;
        self.write_beside()?;
        self.writer.write_song()?;
        self.writer.set_aside(song.given())?;
        Ok(self.writer.disk)
    }

    /// The last change that's on disk.
    pub fn saved(&self) -> u64 {
        self.writer.saved()
    }

    pub fn disk(&mut self) -> &mut D {
        &mut self.writer.disk
    }
}

/// As [`open`](super::open), on a disk that takes as long as it's told to: nothing more gets on it while someone holds this.
pub fn open_slowly(
    folder: &Path,
    nodes: Arc<Nodes>,
    holds: Arc<Mutex<()>>,
) -> Result<Opened, CantOpen> {
    let full = Arc::default();
    open_on(folder, nodes, false, |disk| Slow { disk, holds, full })
}

/// The same on a disk that, for as long as this says so, has room for what's added to the history and for no whole file.
pub fn open_nearly_full(
    folder: &Path,
    nodes: Arc<Nodes>,
    full: Arc<AtomicBool>,
) -> Result<Opened, CantOpen> {
    let holds = Arc::default();
    open_on(folder, nodes, false, |disk| Slow { disk, holds, full })
}

struct Slow<D> {
    disk: D,
    holds: Arc<Mutex<()>>,
    full: Arc<AtomicBool>,
}

impl<D: Disk> Slow<D> {
    fn waits(&mut self) -> &mut D {
        drop(self.holds.lock().unwrap_or_else(PoisonError::into_inner));
        &mut self.disk
    }
}

impl<D: Disk> Disk for Slow<D> {
    fn read(&mut self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.waits().read(name)
    }
    fn write(&mut self, name: &str, all: &[u8]) -> io::Result<()> {
        match self.full.load(Ordering::SeqCst) {
            true => Err(io::ErrorKind::StorageFull.into()),
            false => self.waits().write(name, all),
        }
    }
    fn add(&mut self, name: &str, after: u64, more: &[u8]) -> io::Result<()> {
        self.waits().add(name, after, more)
    }
    fn sync(&mut self, name: &str) -> io::Result<()> {
        self.waits().sync(name)
    }
    fn rename(&mut self, from: &str, to: &str) -> io::Result<()> {
        self.waits().rename(from, to)
    }
    fn remove(&mut self, name: &str) -> io::Result<()> {
        self.waits().remove(name)
    }
    fn sync_names(&mut self, folder: &str) -> io::Result<()> {
        self.waits().sync_names(folder)
    }
    fn make_folder(&mut self, name: &str) -> io::Result<()> {
        self.waits().make_folder(name)
    }
    fn names(&mut self, folder: &str) -> io::Result<Vec<String>> {
        self.waits().names(folder)
    }
}

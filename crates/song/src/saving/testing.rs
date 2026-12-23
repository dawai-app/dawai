//! Saving one step at a time, on any disk, so a test can stop it wherever it likes. The program uses
//! [`Saver`](super::Saver), which does the same on a thread.
use super::samples::{add, put_back};
use super::write::Writer;
use super::{Begun, Disk, Ending, begin};
use crate::aside::{LOT, Numbers};
use crate::{Nodes, People, Song};
use std::io;
use std::sync::Arc;

pub struct Steps<D> {
    writer: Writer<D>,
    aside: Numbers,
    pub people: People,
}

impl<D: Disk> Steps<D> {
    /// The files of a new song.
    pub fn make(disk: D, song: &Song) -> io::Result<Steps<D>> {
        let aside = song.given().plus(LOT);
        let writer = Writer::make(disk, song.records().clone(), aside)?;
        Ok(Steps {
            writer,
            aside,
            people: People::default(),
        })
    }

    /// The song, and what was wrong with it.
    pub fn open(disk: D, nodes: Arc<Nodes>) -> Result<(Song, Steps<D>, Vec<String>), String> {
        let Begun {
            song,
            writer,
            notes,
            on_disk,
        } = begin(disk, nodes, true)?;
        let aside = on_disk.map_err(|e| e.to_string())?;
        let steps = Steps {
            aside,
            people: writer.people().clone(),
            writer,
        };
        Ok((song, steps, notes))
    }

    /// The same on a disk that can't lock, so another dawai may have the song open too.
    pub fn open_unprotected(disk: D, nodes: Arc<Nodes>) -> Result<D, String> {
        Ok(begin(disk, nodes, false)?.writer.disk)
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
        self.writer.add(&new)
    }

    pub fn write_people(&mut self) -> io::Result<()> {
        self.writer.set_people(self.people.clone());
        self.writer.write_people()
    }

    /// Puts a recording in, and gives its file's name.
    pub fn add_sample(&mut self, contents: &[u8], ending: Ending) -> io::Result<String> {
        add(&mut self.writer.disk, contents, ending)
    }

    pub fn put_back(&mut self, file: &str, contents: &[u8]) -> io::Result<bool> {
        put_back(&mut self.writer.disk, file, contents)
    }

    pub fn write_song(&mut self) -> io::Result<()> {
        self.writer.write_song()
    }

    /// Everything that's done when a song is closed.
    pub fn close(mut self, song: &Song) -> io::Result<D> {
        self.write_people()?;
        self.add(song)?;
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

//! Recordings that come into a song together with an edit. Each is made or read away from the song, and it's in the song's
//! folder and in memory before the edit is done. If no edit uses it after all, everything it took is given back. An edit in a private
//! try goes on holding its own for as long as it's there.
//!
//! It takes files out of a person's song, so when in doubt they stay: one too many only takes room, and one too few is a lost
//! recording. The song's thread only ever hands things over here. What touches the disk is done on other threads.
use crate::memory::{Full, LETS_GO, Memory};
use crate::render::Renders;
use song::saving::{Ending, Found, Samples};
use sound_files::float_wav;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use tools::{BroughtIn, Holds, Recording};

/// Every recording that an edit waits for, by its file. Cloning it gives the same ones.
#[derive(Clone)]
pub struct Fresh {
    all: Arc<Mutex<All>>,
    /// Whoever puts a file in or takes one out has this from looking at the folder until it's done, or one could find a file
    /// there just before the other removes it. That waits for the disk, so never on the song's thread.
    folder: Arc<Mutex<()>>,
    samples: Samples,
    /// Without a count nothing is counted.
    memory: Option<Memory>,
    /// Where files are taken out.
    lets_go: Renders,
}

/// For a moment only: the song's thread waits for this one.
#[derive(Default)]
struct All {
    held: BTreeMap<String, Held>,
    /// Every file that a sample of the song had since this began, so also those its history needs.
    named: BTreeSet<String>,
}

/// What two edits hold at once is the same recording, and only the last to let go gives it back.
#[derive(Default)]
struct Held {
    by: usize,
    /// One that let go had used it, so it's the song's now.
    stays: bool,
    /// The file wasn't there before.
    is_new: bool,
    took_room: bool,
}

/// One edit's hold on one.
struct Hold {
    file: String,
    /// Its edit is done, or it's being done.
    stays: AtomicBool,
    fresh: Fresh,
}

impl Fresh {
    pub fn new(samples: Samples, memory: Option<Memory>, lets_go: Renders) -> Fresh {
        Fresh {
            all: Arc::default(),
            folder: Arc::default(),
            samples,
            memory,
            lets_go,
        }
    }

    fn lock(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn folder(&self) -> MutexGuard<'_, ()> {
        self.folder.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The song has these files, so they stay whatever becomes of an edit.
    pub fn are_named<'a>(&self, files: impl Iterator<Item = &'a str>) {
        let mut all = self.lock();
        for file in files {
            if !all.named.contains(file) {
                all.named.insert(file.into());
            }
        }
    }

    /// For an edit that will use this file, until that's dropped. `is_new` if the file goes again when nothing uses it.
    fn hold(&self, file: &str, is_new: bool, took_room: bool) -> Arc<dyn Holds> {
        let mut all = self.lock();
        let held = all.held.entry(file.into()).or_default();
        held.by += 1;
        held.is_new |= is_new;
        held.took_room |= took_room;
        Arc::new(Hold {
            file: file.into(),
            stays: AtomicBool::new(false),
            fresh: self.clone(),
        })
    }

    /// Copies a file into the song's folder as it is, and holds it: it goes again with that. Any thread but the song's.
    pub fn copy_in(&self, from: impl Read, ending: Ending) -> io::Result<(String, Arc<dyn Holds>)> {
        let _folder = self.folder();
        let (file, is_new) = self.samples.add_new(from, ending)?;
        let held = self.hold(&file, is_new, false);
        Ok((file, held))
    }

    /// Where a file is that someone holds. It reads through all of it.
    pub fn find(&self, file: &str) -> io::Result<Found> {
        self.samples.find(file)
    }

    /// How many bytes the disk with the song on it can still take, if that can be found out.
    pub fn free_on_disk(&self) -> Option<u64> {
        system::free_on_disk(&self.samples.song_folder())
    }

    /// Whether there's room for so many samples now.
    pub fn room_for(&self, frames: u64) -> Result<(), Full> {
        let memory = self.memory.as_ref();
        memory.map_or(Ok(()), |memory| memory.has_room(frames))
    }

    /// Takes room for a file that someone holds, and it's given back with that.
    pub fn takes_room(&self, file: &str, frames: u64) -> Result<(), Full> {
        let Some(memory) = &self.memory else {
            return Ok(());
        };
        let ends = Instant::now() + LETS_GO;
        loop {
            let went = {
                // Together, or another that lets go in between would leave it taken.
                let mut all = self.lock();
                let went = memory.tries(file, frames, true);
                if let (Ok(true), Some(held)) = (&went, all.held.get_mut(file)) {
                    held.took_room = true;
                }
                went
            };
            match went {
                Ok(_) => return Ok(()),
                // The song's thread waits for that lock, so nothing is freed or waited for with it.
                Err(why) => why.goes_on(ends)?,
            }
        }
    }

    /// If nobody holds it any more, what it took is given back: its room in memory unless its sound is used, and its file
    /// unless the song ever had it. It waits for the disk.
    fn lets_go(&self, file: &str) {
        let _folder = self.folder();
        let (held, is_named) = {
            let mut all = self.lock();
            let held = match all.held.get(file) {
                Some(held) if held.by == 0 => all.held.remove(file),
                _ => None,
            };
            if held.is_some()
                && let Some(memory) = &self.memory
            {
                memory.is_let_go(file);
            }
            (held, all.named.contains(file))
        };
        let Some(held) = held.filter(|held| !held.stays) else {
            return;
        };
        if held.took_room
            && let Some(memory) = &self.memory
        {
            memory.is_given_up(file);
        }
        if held.is_new && !is_named {
            // A file that can't be removed takes room, and nothing else is wrong with it.
            let _ = self.samples.take_out(file);
        }
    }
}

impl Holds for Hold {
    fn stays(&self, stays: bool) {
        self.stays.store(stays, Ordering::Relaxed);
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(held) = self.fresh.lock().held.get_mut(&self.file) {
            held.by -= 1;
            held.stays |= *self.stays.get_mut();
        }
        let (fresh, file) = (self.fresh.clone(), std::mem::take(&mut self.file));
        self.fresh.lets_go.ask(move || fresh.lets_go(&file));
    }
}

impl tools::Recorder for Fresh {
    fn has_room(&self, samples: usize) -> Result<(), String> {
        self.room_for(samples as u64).map_err(|full| too_big(&full))
    }

    fn keep(&self, recording: Recording) -> Result<BroughtIn, String> {
        let couldnt = |e: io::Error| match e.kind() {
            io::ErrorKind::StorageFull => "the disk is full".to_string(),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                "dawai isn't allowed to write in the song's folder".into()
            }
            kind => format!("its file couldn't be written: {kind}"),
        };
        let bytes = float_wav(&recording.sound, recording.rate).map_err(couldnt)?;
        let _folder = self.folder();
        let added = self.samples.add_new(&bytes[..], Ending::Wav);
        let (file, is_new) = added.map_err(couldnt)?;
        drop(bytes);
        let room = match &self.memory {
            Some(memory) => memory.take(&file, recording.sound.len() as u64, true),
            None => Ok(false),
        };
        // From here on it goes again by itself.
        let held = self.hold(&file, is_new, room == Ok(true));
        room.map_err(|full| too_big(&full))?;
        Ok(BroughtIn {
            file,
            recording,
            held,
        })
    }
}

fn too_big(Full { needs, used, limit }: &Full) -> String {
    let mb = |bytes: &u64| bytes.div_ceil(1_000_000);
    format!(
        "it needs {} MB of memory, and the other samples use {} of {} MB",
        mb(needs),
        mb(used),
        mb(limit)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use song::saving;
    use std::fs;
    use std::sync::mpsc::channel;
    use tools::Recorder;

    /// Until everything asked before is done.
    fn all_done(renders: &Renders) {
        let (tell, told) = channel();
        renders.ask(move || tell.send(()).unwrap());
        told.recv().unwrap();
    }

    fn one(level: f32) -> Recording {
        Recording {
            rate: 48_000,
            sound: vec![[level, 3.5]; 1_000].into(),
        }
    }

    #[test]
    fn it_goes_with_the_last_that_holds_it_unless_an_edit_used_it() {
        let name = format!("fresh-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder); // from a test that was stopped
        let opened = saving::make(&folder, translator::nodes()).unwrap();
        let (memory, renders) = (Memory::new(1 << 20), Renders::start("renders").unwrap());
        let fresh = Fresh::new(
            opened.samples.clone(),
            Some(memory.clone()),
            renders.clone(),
        );
        let is_there = |file: &str| folder.join("samples").join(file).exists();

        let (first, second) = (fresh.keep(one(0.5)).unwrap(), fresh.keep(one(0.5)).unwrap());
        assert_eq!(first.file, second.file);
        assert!(is_there(&first.file));
        assert_eq!(memory.used(), 8_000);
        let file = first.file.clone();
        drop(first);
        all_done(&renders);
        assert!(is_there(&file), "the second still holds it");
        assert_eq!(memory.used(), 8_000);
        drop(second);
        all_done(&renders);
        assert!(!is_there(&file));
        assert_eq!(memory.used(), 0);

        // One uses it, and the other is refused after that.
        let (first, second) = (fresh.keep(one(0.5)).unwrap(), fresh.keep(one(0.5)).unwrap());
        first.held.stays(true);
        // Its own edit is refused, and that says nothing of the other's.
        second.held.stays(true);
        second.held.stays(false);
        drop(first);
        all_done(&renders);
        drop(second);
        all_done(&renders);
        assert!(is_there(&file));
        assert_eq!(memory.used(), 8_000);
        // It's the song's now, so another that isn't used takes nothing away.
        drop(fresh.keep(one(0.5)).unwrap());
        all_done(&renders);
        assert!(is_there(&file));
        assert_eq!(memory.used(), 8_000);

        // Without room it's not left in the folder either.
        let big = Recording {
            rate: 48_000,
            sound: vec![[0.1; 2]; 200_000].into(),
        };
        assert!(fresh.keep(big).is_err());
        all_done(&renders);
        assert_eq!(fs::read_dir(folder.join("samples")).unwrap().count(), 1);

        // What a sample of the song names stays, though it was put there just now and its edit is refused.
        let named = fresh.keep(one(0.25)).unwrap();
        let file = named.file.clone();
        fresh.are_named([&*file].into_iter());
        assert_eq!(memory.used(), 16_000);
        drop(named);
        all_done(&renders);
        assert!(is_there(&file));
        assert_eq!(
            memory.used(),
            8_000,
            "nothing plays it, so its room is free again"
        );

        // One puts the same file in, on a thread of its own, while another lets it go.
        for _ in 0..10 {
            let first = fresh.keep(one(0.75)).unwrap();
            let other = fresh.clone();
            let second = std::thread::spawn(move || other.keep(one(0.75)).unwrap());
            drop(first);
            let second = second.join().unwrap();
            assert!(is_there(&second.file));
            drop(second);
        }
        all_done(&renders);
        assert_eq!(fs::read_dir(folder.join("samples")).unwrap().count(), 2);
        assert!(fresh.lock().held.is_empty());
        drop((opened, fresh));
        fs::remove_dir_all(&folder).unwrap();
    }
}

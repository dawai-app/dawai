//! Recordings that come into a song together with an edit. Each is made or read away from the song, and it's in the song's
//! folder and in memory before the edit is done. If no edit uses it after all, everything it took is given back.
//!
//! The song's thread only ever hands things over here. What touches the disk is done where renders are.
use crate::memory::{Full, Memory};
use crate::render::Renders;
use song::saving::{Ending, Samples};
use sound_files::float_wav;
use std::collections::BTreeMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tools::{BroughtIn, Holds, Recording};

/// Every recording that an edit waits for, by its file. Cloning it gives the same ones.
#[derive(Clone)]
pub struct Fresh {
    held: Arc<Mutex<BTreeMap<String, Held>>>,
    samples: Samples,
    /// Without a count nothing is counted.
    memory: Option<Memory>,
    renders: Renders,
}

/// What two edits hold at once is the same recording, and only the last to let go gives it back.
#[derive(Default)]
struct Held {
    by: usize,
    /// An edit used it, so it's the song's now.
    stays: bool,
    /// The file wasn't there before.
    is_new: bool,
    took_room: bool,
}

/// One edit's hold on one.
struct Hold {
    file: String,
    all: Fresh,
}

impl Fresh {
    pub fn new(samples: Samples, memory: Option<Memory>, renders: Renders) -> Fresh {
        Fresh {
            held: Arc::default(),
            samples,
            memory,
            renders,
        }
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// For an edit that will use this file, until that's dropped. `is_new` if the file goes again when nothing uses it.
    pub fn hold(&self, file: &str, is_new: bool, took_room: bool) -> Arc<dyn Holds> {
        let mut all = self.lock();
        let held = all.entry(file.into()).or_default();
        held.by += 1;
        held.is_new |= is_new;
        held.took_room |= took_room;
        Arc::new(Hold {
            file: file.into(),
            all: self.clone(),
        })
    }

    /// If nobody holds it any more and nothing used it, it goes. Only where renders are: it waits for the disk, and
    /// [`keep`](tools::Recorder::keep) can't put the same one in meanwhile.
    fn lets_go(&self, file: &str) {
        let held = {
            let mut all = self.lock();
            match all.get(file) {
                Some(held) if held.by == 0 => all.remove(file),
                _ => None,
            }
        };
        let Some(held) = held.filter(|held| !held.stays) else {
            return;
        };
        if held.took_room
            && let Some(memory) = &self.memory
        {
            memory.give_back(file);
        }
        if held.is_new {
            // A file that can't be removed takes room, and nothing else is wrong with it.
            let _ = self.samples.take_out(file);
        }
    }
}

impl Holds for Hold {
    fn stays(&self) {
        if let Some(held) = self.all.lock().get_mut(&self.file) {
            held.stays = true;
        }
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(held) = self.all.lock().get_mut(&self.file) {
            held.by -= 1;
        }
        let (all, file) = (self.all.clone(), std::mem::take(&mut self.file));
        self.all.renders.ask(move || all.lets_go(&file));
    }
}

impl tools::Recorder for Fresh {
    fn has_room(&self, samples: usize) -> Result<(), String> {
        let memory = self.memory.as_ref();
        memory.map_or(Ok(()), |memory| {
            memory
                .has_room(samples as u64)
                .map_err(|full| too_big(&full))
        })
    }

    /// It's called where renders are, so nothing is taken out while this puts something in.
    fn keep(&self, recording: Recording) -> Result<BroughtIn, String> {
        let couldnt = |e: io::Error| match e.kind() {
            io::ErrorKind::StorageFull => "the disk is full".to_string(),
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                "dawai isn't allowed to write in the song's folder".into()
            }
            kind => format!("its file couldn't be written: {kind}"),
        };
        let bytes = float_wav(&recording.sound, recording.rate).map_err(couldnt)?;
        let added = self.samples.add_new(&bytes[..], Ending::Wav);
        let (file, is_new) = added.map_err(couldnt)?;
        drop(bytes);
        let room = match &self.memory {
            Some(memory) => memory.take(&file, recording.sound.len() as u64),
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
        "it needs {} MB of memory, and the other recordings use {} of {} MB",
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
    use std::path::Path;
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
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
        let folder = folder.join(name);
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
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
        first.held.stays();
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
        drop((opened, fresh));
        fs::remove_dir_all(&folder).unwrap();
    }
}

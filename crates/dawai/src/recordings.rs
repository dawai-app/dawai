//! Reads a song's recordings, on a thread of its own, so that opening a song waits for nothing. Whoever has the song says
//! which it needs and takes what has arrived. Everything here that's called from the song's thread is quick.
//!
//! It says of each one whether it's loading, loaded, missing, can't be read or doesn't fit in memory.
use crate::memory::{BYTES_A_FRAME, Full, Memory};
use song::saving::{Found, Samples};
use song::{Kind, Records};
use sound_files::{SoundFile, Unreadable};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::ErrorKind;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

/// From what a sample has in `file` to where that file is, or nothing if it isn't there. An error is a sentence on why the one
/// that's there can't be used, such as that it isn't the recording the song had. It's asked on the reader's thread, so it can
/// look at the disk and take its time.
pub type Find = Box<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send>;

/// Looks in the folder of a song that's open.
pub fn find_in(samples: Samples) -> Find {
    Box::new(move |file| match samples.find(file) {
        Ok(Found::At(path)) => Ok(Some(path)),
        Ok(Found::Missing) => Ok(None),
        Ok(Found::Changed) => Err("The file isn't the recording this song had.".into()),
        Err(e) => Err(format!("{e}.")),
    })
}

/// How far it is with a recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Loading,
    Loaded,
    Missing,
    /// With the reader's reason, a sentence for a person.
    CantBeRead(String),
    DoesntFit(Full),
}

/// What it says after the name of a recording: `is missing`.
impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mb = |bytes: &u64| bytes.div_ceil(1_000_000);
        match self {
            State::Loading => write!(f, "is still loading"),
            State::Loaded => write!(f, "is loaded"),
            State::Missing => write!(f, "is missing"),
            State::CantBeRead(why) => write!(f, "can't be read: {why}"),
            State::DoesntFit(Full { needs, used, limit }) => write!(
                f,
                "doesn't fit in memory: it needs {} MB, and the other recordings use {} of {} MB",
                mb(needs),
                mb(used),
                mb(limit)
            ),
        }
    }
}

/// One that's been read.
pub struct Arrived {
    pub file: String,
    pub rate: u32,
    /// Left and right. Handing it on copies nothing.
    pub sound: Arc<[[f32; 2]]>,
}

/// See the top of this file. The thread ends by itself soon after this is dropped.
pub struct Reader {
    ask: Sender<String>,
    read: Receiver<(String, Result<Arrived, State>)>,
    states: BTreeMap<String, State>,
    memory: Memory,
    stops: Arc<AtomicBool>,
}

impl Reader {
    pub fn start(memory: Memory, find: Find) -> Result<Reader, String> {
        let (ask, asked) = channel::<String>();
        let (tell, read) = channel();
        let stops = Arc::new(AtomicBool::new(false));
        let (its_memory, its_stops) = (memory.clone(), stops.clone());
        let work = move || {
            for file in asked {
                let done = read_one(&file, &find, &its_memory, &its_stops);
                if its_stops.load(Ordering::Relaxed) || tell.send((file, done)).is_err() {
                    return;
                }
            }
        };
        let thread = thread::Builder::new().name("recordings".into());
        let started = thread.spawn(work);
        started.map_err(|e| format!("it couldn't start the thread for recordings: {e}"))?;
        Ok(Reader {
            ask,
            read,
            states: BTreeMap::new(),
            memory,
            stops,
        })
    }

    /// Reads whatever this song needs that isn't here yet. For the song with all its edits, also those that haven't landed:
    /// they may be waiting for just that. Say it again whenever a sample or a slice has changed.
    ///
    /// They're read in the order the song has them, and one that doesn't fit doesn't stop those after it.
    pub fn needs(&mut self, song: &Records) {
        let (files, slices) = files(song);
        // If one that couldn't be had is wanted again later, it's looked for again.
        self.states.retain(|file, state| {
            files.contains(file) || matches!(state, State::Loading | State::Loaded)
        });
        self.memory.slices_take(slices);
        for file in files {
            if self.states.contains_key(&file) {
                continue;
            }
            // The thread only ends when this does.
            let _ = self.ask.send(file.clone());
            self.states.insert(file, State::Loading);
        }
    }

    /// This one is here already, from elsewhere, such as a file that was just imported. So it isn't read again. Whoever has
    /// it has taken room for it in the same [`Memory`].
    pub fn is_here(&mut self, file: &str) {
        self.states.insert(file.into(), State::Loaded);
    }

    /// All that's done since this was last asked. One that can't come is only its file: [`states`](Self::states) says why.
    pub fn arrived(&mut self) -> Vec<Result<Arrived, String>> {
        let all: Vec<_> = self.read.try_iter().collect();
        all.into_iter()
            .filter_map(|one| self.is_done(one))
            .collect()
    }

    fn is_done(
        &mut self,
        (file, done): (String, Result<Arrived, State>),
    ) -> Option<Result<Arrived, String>> {
        // It came from elsewhere while it was being looked for.
        if self.states.get(&file) == Some(&State::Loaded) {
            return None;
        }
        let (state, done) = match done {
            Ok(arrived) => (State::Loaded, Ok(arrived)),
            Err(state) => (state, Err(file.clone())),
        };
        self.states.insert(file, state);
        Some(done)
    }

    /// The count it takes its room from.
    pub fn memory(&self) -> &Memory {
        &self.memory
    }

    /// Whether there's something to look for in [`arrived`](Self::arrived), now or soon.
    pub fn is_reading(&self) -> bool {
        self.states.values().any(|state| *state == State::Loading)
    }

    /// Each recording by its file, as of the last [`arrived`](Self::arrived).
    pub fn states(&self) -> &BTreeMap<String, State> {
        &self.states
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stops.store(true, Ordering::Relaxed);
    }
}

/// Every file that a sample of this song plays, each once, in the song's order. And what the slices of each take, in bytes.
fn files(song: &Records) -> (Vec<String>, BTreeMap<String, u64>) {
    let (mut files, mut all) = (vec![], BTreeMap::<String, u64>::new());
    let mut met = BTreeSet::new();
    for (id, sample) in song.of(Kind::Sample) {
        let Some(file) = sample.get("file").and_then(|file| file.text()) else {
            continue;
        };
        if met.insert(file.to_string()) {
            files.push(file.to_string());
        }
        let whole = |name| {
            let value = sample.get(name).and_then(|value| value.whole());
            value.and_then(|n| u64::try_from(n).ok()).unwrap_or(0)
        };
        let at = |slice| song.value(slice, "set.at")?.whole();
        let slices: Vec<i64> = song.naming_of(id, Kind::Entry).filter_map(at).collect();
        // Together they go from the first to the end, and each runs on for 1 ms.
        let first = slices.iter().min().and_then(|at| u64::try_from(*at).ok());
        let frames = first.map_or(0, |first| {
            let run_on = whole("rate").div_ceil(1000) * slices.len() as u64;
            whole("frames").saturating_sub(first).saturating_add(run_on)
        });
        let bytes = all.entry(file.to_string()).or_default();
        *bytes = bytes.saturating_add(frames.saturating_mul(BYTES_A_FRAME));
    }
    (files, all)
}

fn read_one(
    file: &str,
    find: &Find,
    memory: &Memory,
    stops: &AtomicBool,
) -> Result<Arrived, State> {
    let path = find(file).map_err(State::CantBeRead)?;
    let path = path.ok_or(State::Missing)?;
    let found = SoundFile::open(&path).map_err(|why| cant(&why))?;
    let rate = found.rate;
    let took = memory.take(file, found.frames);
    let took = took.map_err(State::DoesntFit)?;
    let sound = found.read(|_| match stops.load(Ordering::Relaxed) {
        true => ControlFlow::Break(()),
        false => ControlFlow::Continue(()),
    });
    let sound = sound.map_err(|why| {
        if took {
            memory.give_back(file);
        }
        cant(&why)
    })?;
    Ok(Arrived {
        file: file.into(),
        rate,
        // This copies it once, so for a moment it takes twice as much.
        sound: sound.into(),
    })
}

fn cant(why: &Unreadable) -> State {
    match why {
        Unreadable::NoAccess(why) if why.kind() == ErrorKind::NotFound => State::Missing,
        // That it can't be read is said already.
        Unreadable::NoAccess(why) => State::CantBeRead(format!("{why}.")),
        why => State::CantBeRead(why.to_string()),
    }
}

#[cfg(test)]
mod tests;

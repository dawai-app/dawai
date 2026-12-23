//! Reads a song's recordings, on a thread of its own, so that opening a song waits for nothing. Whoever has the song says
//! which it needs and takes what has arrived. Everything here that's called from the song's thread is quick.
//!
//! It says of each one whether it's loading, loaded, missing, can't be read or doesn't fit in memory.
use song::{Kind, Records};
use sound_files::{SoundFile, Unreadable};
use std::collections::BTreeMap;
use std::fmt;
use std::io::ErrorKind;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

/// Left and right, 4 bytes each.
const BYTES_A_FRAME: u64 = 8;

/// From what a sample has in `file` to where that file is, or nothing if it isn't there. An error is a sentence on why the one
/// that's there can't be used, such as that it isn't the recording the song had. It's asked on the reader's thread, so it can
/// look at the disk and take its time.
pub type Find = Box<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send>;

/// How far it is with a recording.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Loading,
    Loaded,
    Missing,
    /// With the reader's reason, a sentence for a person.
    CantBeRead(String),
    /// In bytes: what it needs, with its slices, and what the others used of what there is.
    DoesntFit {
        needs: u64,
        used: u64,
        limit: u64,
    },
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
            State::DoesntFit { needs, used, limit } => write!(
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
    memory: Arc<Mutex<Memory>>,
    stops: Arc<AtomicBool>,
}

/// What the recordings take, in bytes.
struct Memory {
    limit: u64,
    /// Each that's loaded or being read, without its slices.
    sounds: BTreeMap<String, u64>,
    /// Each slice is a copy. This is what those of each file take, also of files that aren't loaded.
    slices: BTreeMap<String, u64>,
}

impl Memory {
    fn of_slices(&self, file: &str) -> u64 {
        self.slices.get(file).copied().unwrap_or(0)
    }

    fn used(&self) -> u64 {
        let each = self.sounds.iter();
        let each = each.map(|(file, sound)| sound.saturating_add(self.of_slices(file)));
        each.fold(0, u64::saturating_add)
    }

    /// Asked before a file is read, from its length.
    fn take(&mut self, file: &str, frames: u64) -> Result<(), State> {
        let sound = frames.saturating_mul(BYTES_A_FRAME);
        let needs = sound.saturating_add(self.of_slices(file));
        let (used, limit) = (self.used(), self.limit);
        if used.saturating_add(needs) > limit {
            return Err(State::DoesntFit { needs, used, limit });
        }
        self.sounds.insert(file.into(), sound);
        Ok(())
    }
}

/// Nothing in it is half done if a thread that had it is gone.
fn lock(memory: &Mutex<Memory>) -> MutexGuard<'_, Memory> {
    memory.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Reader {
    /// `limit` is how many bytes all of them together can take. `wake` is called after each one, on the reader's thread, when
    /// there's something for [`arrived`](Self::arrived).
    pub fn start(
        limit: u64,
        find: Find,
        wake: impl Fn() + Send + 'static,
    ) -> Result<Reader, String> {
        let (ask, asked) = channel::<String>();
        let (tell, read) = channel();
        let memory = Arc::new(Mutex::new(Memory {
            limit,
            sounds: BTreeMap::new(),
            slices: BTreeMap::new(),
        }));
        let stops = Arc::new(AtomicBool::new(false));
        let (its_memory, its_stops) = (memory.clone(), stops.clone());
        let work = move || {
            for file in asked {
                let done = read_one(&file, &find, &its_memory, &its_stops);
                if its_stops.load(Ordering::Relaxed) || tell.send((file, done)).is_err() {
                    return;
                }
                wake();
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
    /// Nothing is refused for more slices of what's loaded already. But they count for what's read after that.
    pub fn needs(&mut self, song: &Records) {
        let slices = files(song);
        // If one that couldn't be had is wanted again later, it's looked for again.
        self.states.retain(|file, state| {
            slices.contains_key(file) || matches!(state, State::Loading | State::Loaded)
        });
        let new: Vec<String> = slices
            .keys()
            .filter(|file| !self.states.contains_key(*file))
            .cloned()
            .collect();
        lock(&self.memory).slices = slices;
        for file in new {
            // The thread only ends when this does.
            let _ = self.ask.send(file.clone());
            self.states.insert(file, State::Loading);
        }
    }

    /// All that has been read since this was last asked.
    pub fn arrived(&mut self) -> Vec<Arrived> {
        let mut all = vec![];
        for (file, done) in self.read.try_iter() {
            let state = match done {
                Ok(arrived) => {
                    all.push(arrived);
                    State::Loaded
                }
                Err(state) => state,
            };
            self.states.insert(file, state);
        }
        all
    }

    /// Each recording by its file, as of the last [`arrived`](Self::arrived).
    pub fn states(&self) -> &BTreeMap<String, State> {
        &self.states
    }

    /// How many bytes they take now.
    pub fn used(&self) -> u64 {
        lock(&self.memory).used()
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.stops.store(true, Ordering::Relaxed);
    }
}

/// Every file that a sample of this song plays, and what the slices of it take.
fn files(song: &Records) -> BTreeMap<String, u64> {
    let mut all: BTreeMap<String, u64> = BTreeMap::new();
    for (id, sample) in song.of(Kind::Sample) {
        let Some(file) = sample.get("file").and_then(|file| file.text()) else {
            continue;
        };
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
    all
}

fn read_one(
    file: &str,
    find: &Find,
    memory: &Mutex<Memory>,
    stops: &AtomicBool,
) -> Result<Arrived, State> {
    let path = find(file).map_err(State::CantBeRead)?;
    let path = path.ok_or(State::Missing)?;
    let found = SoundFile::open(&path).map_err(|why| cant(&why))?;
    let rate = found.rate;
    lock(memory).take(file, found.frames)?;
    let sound = found.read(|_| match stops.load(Ordering::Relaxed) {
        true => ControlFlow::Break(()),
        false => ControlFlow::Continue(()),
    });
    let sound = sound.map_err(|why| {
        lock(memory).sounds.remove(file);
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
        why => State::CantBeRead(why.to_string()),
    }
}

#[cfg(test)]
mod tests;

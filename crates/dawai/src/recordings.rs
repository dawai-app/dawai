//! Reads a song's recordings, on a thread of its own, so that opening a song waits for nothing. Whoever has the song says
//! which it needs and takes what has arrived. Everything here that's called from the song's thread is quick.
//!
//! It says of each one whether it's loading, loaded, missing, can't be read or doesn't fit in memory. One that's missing or
//! can't be read is looked for again now and then, and comes like any other once it's there. So does one that doesn't fit, once
//! there's room.
use crate::memory::{Full, LETS_GO, Memory, NoRoom};
use song::saving::{Found, Glance, Samples, is_being_moved};
use song::{Kind, Records};
use sound_files::{SoundFile, Unreadable};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::ErrorKind;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

/// How often it looks for one that's missing.
const LOOKS: Duration = Duration::from_secs(5);

/// How long something new has to stand still before it's read. A long file can take a while to be copied to its place. And
/// how often it asks whether there's room by now for one that didn't fit.
const SETTLES: Duration = Duration::from_secs(1);

/// How long it waits for a song that's being moved again and again.
const MOVES: Duration = Duration::from_millis(10);

type Finds = Box<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send>;

/// Where the recordings are. It's asked on the reader's thread, so it can look at the disk and take its time.
pub struct Find {
    /// From what a sample has in `file` to where that file is, or nothing if it isn't there. An error is a sentence on why the
    /// one that's there can't be used, such as that it isn't the recording the song had.
    find: Finds,
    /// What stands there now, without opening anything. Only if this has changed is the one above asked again.
    glance: Box<dyn Fn(&str) -> Glance + Send>,
    looks: Duration,
    settles: Duration,
}

impl Find {
    pub fn new(
        find: impl Fn(&str) -> Result<Option<PathBuf>, String> + Send + 'static,
        glance: impl Fn(&str) -> Glance + Send + 'static,
    ) -> Find {
        Find {
            find: Box::new(find),
            glance: Box::new(glance),
            looks: LOOKS,
            settles: SETTLES,
        }
    }

    /// Where nothing ever turns up later.
    pub fn once(find: impl Fn(&str) -> Result<Option<PathBuf>, String> + Send + 'static) -> Find {
        Find::new(find, |_| Glance::default())
    }

    /// Looks this often for what's missing, and reads it once it has stood still for this long. For tests, which can't wait.
    pub fn looking_every(self, looks: Duration, settles: Duration) -> Find {
        Find {
            looks,
            settles,
            ..self
        }
    }
}

/// Looks in the folder of a song that's open.
pub fn find_in(samples: Samples) -> Find {
    let its = samples.clone();
    let find = move |file: &str| loop {
        return match samples.find(file) {
            Ok(Found::At(path)) => Ok(Some(path)),
            Ok(Found::Missing) => Ok(None),
            Ok(Found::Changed) => Err("The file isn't the sample this song had.".into()),
            // It looks the same there afterwards, so nobody would ask again.
            Err(e) if is_being_moved(&e) => {
                thread::sleep(MOVES);
                continue;
            }
            Err(e) => Err(format!("{e}.")),
        };
    };
    Find::new(find, move |file| its.glance(file))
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
                "doesn't fit in memory: it needs {} MB, and the other samples use {} of {} MB",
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

/// What comes of a file, which is named first.
type Done = (String, Result<Arrived, State>);

/// What the song's thread asks of the reader's.
enum Asked {
    Read(String),
    /// Nobody needs it any more, or it's here from elsewhere. So it isn't looked for again.
    Forget(String),
}

/// See the top of this file. The thread ends by itself soon after this is dropped.
pub struct Reader {
    ask: Sender<Asked>,
    read: Receiver<Done>,
    states: BTreeMap<String, State>,
    memory: Memory,
    stops: Arc<AtomicBool>,
}

impl Reader {
    pub fn start(memory: Memory, find: Find) -> Result<Reader, String> {
        let (ask, asked) = channel();
        let (tell, read) = channel();
        let stops = Arc::new(AtomicBool::new(false));
        let (its_memory, its_stops) = (memory.clone(), stops.clone());
        let work = move || {
            let mut works = Works {
                find,
                memory: its_memory,
                stops: its_stops,
                away: BTreeMap::new(),
            };
            while let Some(done) = works.next(&asked) {
                let Some(done) = done else { continue };
                if works.stops.load(Ordering::Relaxed) || tell.send(done).is_err() {
                    return;
                }
            }
        };
        let thread = thread::Builder::new().name("recordings".into());
        let started = thread.spawn(work);
        started.map_err(|e| format!("it couldn't start the thread for samples: {e}"))?;
        Ok(Reader {
            ask,
            read,
            states: BTreeMap::new(),
            memory,
            stops,
        })
    }

    /// Reads whichever of these isn't here yet. They're all that are [`used`]. Say it again whenever that may have changed.
    ///
    /// They're read in this order, and one that doesn't fit doesn't stop those after it.
    pub fn needs(&mut self, files: &[String]) {
        // If one that couldn't be had is wanted again later, it's looked for again.
        self.states.retain(|file, state| {
            let stays = files.contains(file) || matches!(state, State::Loading | State::Loaded);
            if !stays {
                let _ = self.ask.send(Asked::Forget(file.clone()));
            }
            stays
        });
        for file in files {
            if self.states.contains_key(file) {
                continue;
            }
            // The thread only ends when this does.
            let _ = self.ask.send(Asked::Read(file.clone()));
            self.states.insert(file.clone(), State::Loading);
        }
    }

    /// This one isn't in memory any more, so it's read if the song needs it again.
    pub fn went(&mut self, file: &str) {
        self.states.remove(file);
    }

    /// This one is here already, from elsewhere, such as a file that was just imported. So it isn't read again. Whoever has
    /// it has taken room for it in the same [`Memory`].
    pub fn is_here(&mut self, file: &str) {
        let was = self.states.insert(file.into(), State::Loaded);
        if was.is_some_and(|was| was != State::Loaded) {
            let _ = self.ask.send(Asked::Forget(file.into()));
        }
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
        match (self.states.get(&file), &done) {
            // It came from elsewhere while it was being looked for.
            (Some(State::Loaded), _) => return None,
            // It was looked for once more just as the song stopped needing it.
            (None, Err(_)) => return None,
            _ => {}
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

/// What the reader's thread has.
struct Works {
    find: Find,
    memory: Memory,
    stops: Arc<AtomicBool>,
    /// Those it couldn't have, by their file. While there are none, it looks at nothing.
    away: BTreeMap<String, Away>,
}

/// One that's missing, can't be read or doesn't fit.
struct Away {
    is: State,
    /// It doesn't fit, but it may in a moment. So the song isn't told before this.
    tells: Option<Instant>,
    /// What stood there just before it was last read.
    glance: Glance,
    /// Something else that has turned up, and isn't read before it's seen like this twice in a row.
    new: Option<Glance>,
    /// When to look again.
    due: Instant,
}

impl Works {
    /// Waits for the next thing to do, and does it. It gives what there's to tell of that, or nothing at all once nobody can
    /// ask for more.
    fn next(&mut self, asked: &Receiver<Asked>) -> Option<Option<Done>> {
        let first = self.away.iter().min_by_key(|(_, away)| away.due);
        let first = first.map(|(file, away)| (file.clone(), away.due));
        // What's asked for always comes before another look, also when that's long due.
        let next = match &first {
            None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some((_, due)) => asked.recv_timeout(due.saturating_duration_since(Instant::now())),
        };
        match (next, first) {
            (Ok(Asked::Read(file)), _) => {
                let glance = (self.find.glance)(&file);
                Some(self.reads(file, glance, None))
            }
            (Ok(Asked::Forget(file)), _) => {
                self.away.remove(&file);
                Some(None)
            }
            (Err(RecvTimeoutError::Timeout), Some((file, _))) => Some(self.looks(file)),
            (Err(_), _) => None,
        }
    }

    /// Looks for one of those that are away. It's only read if there's something else in its place than when it was last read.
    fn looks(&mut self, file: String) -> Option<Done> {
        let away = self.away.get_mut(&file)?;
        if let State::DoesntFit(full) = &away.is {
            if self.memory.could_have(full.needs).is_ok() {
                let was = away.tells.is_none().then(|| away.is.clone());
                let glance = away.glance.clone();
                return self.reads(file, glance, was);
            }
            let now = Instant::now();
            away.due = now + self.find.settles;
            let is_over = away.tells.take_if(|tells| *tells <= now).is_some();
            if let Some(tells) = away.tells {
                away.due = away.due.min(tells);
            }
            return is_over.then(|| (file, Err(away.is.clone())));
        }
        let glance = (self.find.glance)(&file);
        if away.new.as_ref() == Some(&glance) {
            let was = away.is.clone();
            return self.reads(file, glance, Some(was));
        }
        let is_new = glance != away.glance;
        away.due = Instant::now()
            + if is_new {
                self.find.settles
            } else {
                self.find.looks
            };
        away.new = is_new.then_some(glance);
        None
    }

    /// `glance`: what stands there now. `was`: what the song knows of it already, which isn't told again.
    fn reads(&mut self, file: String, glance: Glance, was: Option<State>) -> Option<Done> {
        let mut later = false;
        let done = read_one(
            &file,
            &self.find.find,
            &self.memory,
            &self.stops,
            &mut later,
        );
        self.away.remove(&file);
        // What still plays a spare is mostly done with it soon.
        let tells = (later && was.is_none()).then(|| Instant::now() + LETS_GO);
        if let Err(is) = &done {
            let each = match is {
                State::DoesntFit(_) => self.find.settles,
                _ => self.find.looks,
            };
            let away = Away {
                is: is.clone(),
                tells,
                glance,
                new: None,
                due: Instant::now() + each,
            };
            self.away.insert(file.clone(), away);
        }
        if tells.is_some() {
            return None;
        }
        let is_same = was.is_some() && done.as_ref().err() == was.as_ref();
        (!is_same).then_some((file, done))
    }
}

/// The recordings that are used, by their file, each once and in the song's order. What to load and what to give back both go by
/// this and nothing else. It's every one that a sample has: in the song, in the copy that's sounding, or once an edit that waits
/// has landed, which are the files `to_come`.
pub fn used(song: &Records, sounding: &Records, to_come: BTreeSet<&str>) -> Vec<String> {
    let samples = song.of(Kind::Sample).chain(sounding.of(Kind::Sample));
    let files = samples.filter_map(|(_, sample)| sample.get("file")?.text());
    let mut met = BTreeSet::new();
    let each = files.chain(to_come).filter(|file| met.insert(*file));
    each.map(String::from).collect()
}

fn read_one(
    file: &str,
    find: &Finds,
    memory: &Memory,
    stops: &AtomicBool,
    later: &mut bool,
) -> Result<Arrived, State> {
    let finds = || find(file).map_err(State::CantBeRead)?.ok_or(State::Missing);
    let mut path = finds()?;
    let found = loop {
        match SoundFile::open(&path).map_err(|why| cant(&why)) {
            // Somebody can just have moved the song. It would stay missing, because it looks the same there as it did here.
            Err(State::Missing) => match finds()? {
                now if now == path => return Err(State::Missing),
                now => path = now,
            },
            opened => break opened?,
        }
    };
    let rate = found.rate;
    // Without waiting for what still plays a spare, because others can be read meanwhile.
    let took = loop {
        match memory.tries(file, found.frames, false) {
            Ok(took) => break took,
            Err(NoRoom::Soon(going)) => going.makes_room(),
            Err(NoRoom::Full { full, later: it }) => {
                *later = it;
                return Err(State::DoesntFit(full));
            }
        }
    };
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

//! The beginning of a sound in one of the folders, for somebody who wants to hear it before it's in the song.
//!
//! - It's read on the library's own thread, only as far as it can be heard, and all of that is kept in memory. Nothing is
//!   copied into the song or on the disk. So playing never waits for that disk, also if it's unplugged meanwhile.
//! - Whoever asks gets a [`Reading`] at once. It only says whether anything has come, so the song's thread never waits.
//! - What's read counts in the song's [`Memory`], and is freed as soon as nothing plays it any more: see [`Kept`].
use super::{Browser, what_helps};
use crate::bring_in::TOO_LOUD;
use crate::library::{Open, State, Why};
use crate::memory::Memory;
use sound_files::{SoundFile, Unreadable, UpTo};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

/// A tried note ends after this long.
const SECONDS: u64 = 30;
/// That many seconds at 192,000 a second, which is 46 MB. No recording has more, but a strange file can say so.
const MOST: u64 = SECONDS * 192_000;
/// How long the fade is at the end of what's read, if the file goes on.
const FADE_MS: u64 = 5;
/// How often it's looked whether the disk still answers and anybody still wants it.
const LOOKS: Duration = Duration::from_millis(100);
/// And whether something still plays what's to be freed.
const FREES: Duration = Duration::from_millis(100);

/// What was read of it.
pub(crate) struct Beginning {
    /// The number of its row.
    pub number: u64,
    pub rate: u32,
    pub channels: usize,
    /// The note it was recorded at, if the file says so.
    pub note: Option<f64>,
    pub loops: Option<(u64, u64)>,
    /// How many beats long it is, if its name says so.
    pub beats: Option<f64>,
    /// In seconds, if that's all of it.
    pub length: Option<f64>,
    pub sound: Kept,
}

/// Why it can't be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CantHear {
    Gone,
    OnlyOnline,
    NotAllowed,
    NotAnswering,
    NotSound,
    Damaged,
    NoSound,
    NoMemory,
    /// Something else is in the file of a recording.
    Changed,
    Failed,
}

impl CantHear {
    /// What's wrong and what to do, for a person.
    pub fn says(self) -> (&'static str, &'static str) {
        match self {
            CantHear::Gone => ("That sound isn't there now", what_helps(Why::Gone)),
            CantHear::OnlyOnline => (
                "That sound is only online, not on this Mac yet",
                what_helps(Why::OnlyOnline),
            ),
            CantHear::NotAllowed => (
                "The Mac doesn't let dawai read that sound",
                what_helps(Why::NotAllowed),
            ),
            CantHear::NotAnswering => (
                "The disk with that sound isn't answering",
                what_helps(Why::NotAnswering),
            ),
            CantHear::NotSound => (
                "This isn't a sound file dawai can read",
                "Use a WAV, AIFF, FLAC, MP3 or M4A file",
            ),
            CantHear::Damaged => (
                "That sound file is damaged",
                "Use another copy of it, or another file",
            ),
            CantHear::NoSound => ("There's no sound in that file", "Use another file"),
            CantHear::NoMemory => (
                "There isn't enough memory left to play that sound",
                "Remove samples the song doesn't need, and then try again",
            ),
            CantHear::Changed => (
                "Something else is in that sound's file now",
                what_helps(Why::Changed),
            ),
            CantHear::Failed => ("That sound couldn't be read", what_helps(Why::Failed)),
        }
    }
}

impl From<Why> for CantHear {
    fn from(why: Why) -> CantHear {
        match why {
            Why::Gone => CantHear::Gone,
            Why::NotAllowed => CantHear::NotAllowed,
            Why::OnlyOnline => CantHear::OnlyOnline,
            Why::NotAnswering => CantHear::NotAnswering,
            Why::Changed => CantHear::Changed,
            Why::NotSafe | Why::MayNot(_) | Why::Failed => CantHear::Failed,
        }
    }
}

/// One that's asked for. Without this nobody wants it any more, and reading it stops.
pub(crate) struct Reading {
    came: Receiver<Result<Beginning, CantHear>>,
    _wanted: Arc<()>,
}

impl Reading {
    /// What came of it, once. It never waits.
    pub fn came(&self) -> Option<Result<Beginning, CantHear>> {
        match self.came.try_recv() {
            Ok(came) => Some(came),
            Err(TryRecvError::Empty) => None,
            // Only a fault ends it without a word, or a Mac that has no thread left for it.
            Err(TryRecvError::Disconnected) => Some(Err(CantHear::Failed)),
        }
    }
}

type Says = Sender<Result<Beginning, CantHear>>;

impl Browser {
    /// Reads the beginning of the sound with this number. It waits for nothing, not even for the list of what there is.
    /// `memory`: where it's counted.
    pub(crate) fn hears(self: &Arc<Self>, number: u64, memory: Option<Memory>) -> Reading {
        let (says, came) = channel();
        let wanted = Arc::new(());
        let is_wanted = Arc::downgrade(&wanted);
        let me = self.clone();
        let thread = thread::Builder::new().name("hears a file".into());
        // Without a thread nobody has `says`, and that's an answer too.
        let _ = thread.spawn(move || me.waits_for(number, memory, &says, &is_wanted));
        Reading {
            came,
            _wanted: wanted,
        }
    }

    /// This thread touches no disk, so it can tell when one hangs.
    fn waits_for(&self, number: u64, memory: Option<Memory>, says: &Says, wanted: &Weak<()>) {
        let Some(sound) = self.wanted(number) else {
            let _ = says.send(Err(CantHear::Gone)); // here and below, whoever asked can be gone
            return;
        };
        let (reads, is_over) = channel::<()>();
        let (its, name, is_wanted) = (says.clone(), sound.source(), wanted.clone());
        let (me, recording) = (self.me.clone(), sound.recording().map(String::from));
        let asked = self.library.open(&sound.what, move |open| {
            let _reads = reads;
            let went = open.map_err(CantHear::from).and_then(|mut open| {
                if let Some(file) = &recording {
                    let is_still = open.is_still(file, || is_wanted.strong_count() > 0)?;
                    let is_still = is_still.ok_or(CantHear::Failed)?; // nobody hears it
                    if let Some(me) = me.upgrade() {
                        me.knows_recording(number, is_still);
                    }
                    if !is_still {
                        return Err(CantHear::Changed);
                    }
                }
                begins(&open, number, &name, memory, &is_wanted)
            });
            // Some don't say how long they are before they're read. A song says it of its recordings.
            let read = went.as_ref().ok().filter(|_| recording.is_none());
            let length = read.and_then(|one| one.length);
            let _ = its.send(went);
            if let (Some(length), Some(me)) = (length, me.upgrade()) {
                me.knows_length(number, Ok(Some(length)));
            }
        });
        while is_over.recv_timeout(LOOKS) == Err(RecvTimeoutError::Timeout) {
            if wanted.strong_count() == 0 {
                return;
            }
            if matches!(asked.state(), State::NotAnswering | State::OthersHang) {
                let _ = says.send(Err(CantHear::NotAnswering));
                return;
            }
        }
    }
}

/// On the thread it's opened on, which may hang.
fn begins(
    open: &Open,
    number: u64,
    name: &str,
    memory: Option<Memory>,
    wanted: &Weak<()>,
) -> Result<Beginning, CantHear> {
    let goes_on = |_| match open.goes_on() && wanted.strong_count() > 0 {
        true => ControlFlow::Continue(()),
        false => ControlFlow::Break(()),
    };
    let cant = |why| match why {
        Unreadable::NoAccess(e) => open.failed(&e).into(),
        Unreadable::NotSound | Unreadable::Unsupported(..) => CantHear::NotSound,
        Unreadable::CutShort(_) | Unreadable::Damaged(_) => CantHear::Damaged,
        Unreadable::Empty => CantHear::NoSound,
        Unreadable::TooBig => CantHear::NoMemory,
        Unreadable::Stopped => CantHear::Failed, // nobody hears it
    };
    let file = open.file.try_clone();
    let file = file.map_err(|e| CantHear::from(open.failed(&e)))?;
    let up_to = UpTo {
        seconds: SECONDS,
        frames: MOST,
    };
    let file = SoundFile::first(file, up_to, goes_on).map_err(cant)?;
    // Before it takes any.
    let room = memory.map(|memory| Room::take(memory, file.frames));
    let room = room.transpose()?;
    let (rate, channels, note, loops) = (file.rate, file.channels, file.note, file.loops);
    let is_cut = file.goes_on;
    let mut sound = file.read(goes_on).map_err(cant)?;
    // As when it's brought in: a few wrong bytes make any number at all.
    if sound.iter().flatten().any(|x| x.abs() > TOO_LOUD) {
        return Err(CantHear::Damaged);
    }
    if is_cut {
        let long = (FADE_MS * u64::from(rate) / 1000).max(1) as usize;
        for (left, frame) in sound.iter_mut().rev().take(long).enumerate() {
            *frame = frame.map(|x| x * left as f32 / long as f32);
        }
    }
    let seconds = sound.len() as f64 / f64::from(rate);
    let length = (!is_cut).then_some(seconds);
    let beats = length.and_then(|seconds| tools::beats_of(name, seconds));
    let sound = Some(sound.into());
    Ok(Beginning {
        number,
        rate,
        channels,
        note,
        loops,
        beats,
        length,
        sound: Kept { sound, room },
    })
}

/// What it takes, in the count of all recordings.
struct Room {
    memory: Memory,
    /// Another one each time, and never a file's.
    name: String,
}

impl Room {
    fn take(memory: Memory, frames: u64) -> Result<Room, CantHear> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!("/heard/{}", NEXT.fetch_add(1, Relaxed));
        let took = memory.take(&name, frames, false);
        took.map_err(|_| CantHear::NoMemory)?;
        Ok(Room { memory, name })
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        self.memory.give_back(&self.name);
    }
}

/// Left and right. Once this is gone, a thread of its own waits until no plan has the sound any more, and frees it: that can take
/// some 10 ms, and mustn't happen on the song's thread or the audio thread. Only then does it stop counting.
pub(crate) struct Kept {
    /// Always there, until it goes.
    sound: Option<Arc<[[f32; 2]]>>,
    room: Option<Room>,
}

impl Kept {
    /// It counts in `memory` from now on.
    pub fn new(sound: Vec<[f32; 2]>, memory: Option<Memory>) -> Result<Kept, CantHear> {
        let room = memory.map(|memory| Room::take(memory, sound.len() as u64));
        Ok(Kept {
            room: room.transpose()?,
            sound: Some(sound.into()),
        })
    }

    pub fn sound(&self) -> Arc<[[f32; 2]]> {
        self.sound.clone().unwrap_or_default()
    }

    /// From now on it goes as soon as anything needs its room and nothing plays it. `rate`: its own.
    pub fn rests(mut self, rate: u32) -> Rests {
        let (sound, room) = (self.sound.take().unwrap_or_default(), self.room.take());
        let is = Arc::downgrade(&sound);
        let own = match &room {
            Some(Room { memory, name }) => {
                memory.remembers(name, rate, sound);
                None
            }
            None => Some(sound),
        };
        Rests { is, own, room }
    }
}

/// A sound that's kept only so it's there at once if it's wanted again.
pub(crate) struct Rests {
    is: Weak<[[f32; 2]]>,
    /// Only if nothing counts it. Else the count has it.
    own: Option<Arc<[[f32; 2]]>>,
    room: Option<Room>,
}

impl Rests {
    /// Nothing if it went.
    pub fn sound(&self) -> Option<Arc<[[f32; 2]]>> {
        self.is.upgrade()
    }
}

impl Drop for Rests {
    fn drop(&mut self) {
        let (is, own, room) = (self.is.clone(), self.own.take(), self.room.take());
        frees(move || is.strong_count() <= 1, (own, room));
    }
}

/// On a thread of its own, once it may go.
fn frees(may_go: impl Fn() -> bool + Send + 'static, what: impl Send + 'static) {
    let waits = move || {
        while !may_go() {
            thread::sleep(FREES);
        }
        drop(what);
    };
    let thread = thread::Builder::new().name("frees a sound".into());
    // Without a thread it's freed right here.
    let _ = thread.spawn(waits);
}

impl Drop for Kept {
    fn drop(&mut self) {
        let Some(sound) = self.sound.take() else {
            return;
        };
        let is = Arc::downgrade(&sound);
        // In this order, so it counts until it's gone.
        frees(move || is.strong_count() <= 1, (sound, self.room.take()));
    }
}

#[cfg(test)]
mod tests;

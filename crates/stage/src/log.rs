//! What happened, in one row by number: edits, cues, presses of Play, Pause and jumps, and what landed. "The log" in plan/core.md
//! has the rules.
//!
//! The edits themselves are the song's. What's kept here is everything else, and what was different in what's performed after each
//! step, **with how it was before.** So any moment is found by walking back from now: `then` does that, and `steps` writes.
use crate::{Act, Ended, Looping, OnTrack, Place, Stage};
use song::{By, Change, Fact, Id, Who};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use time::Ticks;

mod loops;
mod sets;
mod steps;
mod then;
pub use loops::LoopPlayed;
pub use sets::{SetBy, WasSet};
pub use then::Then;

/// How the song moves from a moment on. In ticks, so it's the same whatever the tempo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moves {
    pub is_playing: bool,
    /// The running tick it began on, and where the song was then.
    pub running: Ticks,
    pub song: Ticks,
    /// What it goes round once it gets to the end of it. The loop that's kept can be another for a while: after a new signature,
    /// what went round still does until the next bar line.
    pub round: Option<(Ticks, Ticks)>,
}

impl Moves {
    /// Where the song is on a running tick, as long as nothing else happens.
    pub fn at(&self, running: Ticks) -> Ticks {
        if !self.is_playing {
            return self.song;
        }
        let on = self.song.0 + (running.0 - self.running.0);
        match self.round {
            Some((from, to)) if on >= to.0 => Ticks(from.0 + (on - to.0) % (to.0 - from.0)),
            _ => Ticks(on),
        }
    }

    /// The stretches of the song from one running tick to another: from and to, how much further the running clock is than the
    /// song, and whether the song has just gone back.
    pub(crate) fn passes(&self, from: i64, to: i64) -> Vec<Pass> {
        let (mut all, mut at) = (vec![], from);
        while at < to {
            let song = self.at(Ticks(at)).0;
            let apart = at - song;
            let end = match self.round {
                Some((_, end)) if song < end.0 => to.min(end.0 + apart),
                _ => to,
            };
            all.push(Pass {
                from: at,
                to: end,
                apart,
                went_back: at > from || self.goes_back_at(at),
            });
            at = end;
        }
        all
    }

    /// Whether the song goes back right on this running tick.
    pub(crate) fn goes_back_at(&self, running: i64) -> bool {
        let on = self.song.0 + (running - self.running.0);
        match self.round {
            Some((from, to)) if self.is_playing => {
                running > self.running.0 && on >= to.0 && (on - to.0) % (to.0 - from.0) == 0
            }
            _ => false,
        }
    }

    /// Where the song comes to on this running tick, before it goes back there.
    pub(crate) fn comes_to(&self, running: i64) -> Ticks {
        match self.round {
            Some((_, end)) if self.goes_back_at(running) => end,
            _ => self.at(Ticks(running)),
        }
    }

    /// Whether both have the song in the same place on this running tick, and from then on.
    fn is_like(&self, other: &Moves, running: Ticks) -> bool {
        (self.is_playing, self.round) == (other.is_playing, other.round)
            && self.at(running) == other.at(running)
    }
}

/// The song goes straight on from one running tick to another.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pass {
    pub from: i64,
    pub to: i64,
    pub apart: i64,
    pub went_back: bool,
}

/// Whether a player ran.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Ran {
    /// Nobody had started it, or its first run hadn't decided that yet.
    #[default]
    No,
    Yes {
        by: Who,
        /// The cue that started it.
        cue: u64,
        /// The last of its loops that counts wasn't there in time.
        is_late: bool,
    },
    Ended(Ended),
}

/// One thing that's performed differently since, with how it was before.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Track {
        track: Id,
        was: OnTrack,
        now: OnTrack,
    },
    /// The song started, stopped or went elsewhere, other bars go round, or the running clock went back by what nobody heard.
    Course { was: Moves, now: Moves },
    /// The loop that's kept, on or off.
    Loop {
        was: Option<Looping>,
        now: Option<Looping>,
    },
    /// It started, stopped, failed, or was late. Each of its loops is in [`Stage::loops_played`].
    Player { player: Id, was: Ran, now: Ran },
    /// Which tracks are soloed, each with who did it. One that's gone from the song is still in here.
    Solo {
        was: BTreeMap<Id, Who>,
        now: BTreeMap<Id, Who>,
    },
}

/// A button that a person pressed. What they do by a cue is a cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Play,
    Pause,
    Jump,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// An edit or an undo that did something right when it was made. What it is, is in the song, under the same number.
    Edit,
    /// It was asked for. What it did is here too if that was at once, and otherwise in a landing.
    Cue {
        title: String,
        acts: Vec<Act>,
    },
    /// A cue that was still waiting was taken back.
    TookBack,
    /// Everything that agents had waiting or running was ended. What it cancelled in the song is a change with the same number.
    StoppedAgents,
    Press(Press),
    /// Something's moment came, or its recording.
    Landing,
    /// dawai did it by itself, such as pausing because the speakers are gone.
    Itself,
}

/// Some edits that landed as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Together {
    pub edits: Vec<u64>,
    facts: Facts,
}

#[derive(Clone, Debug, PartialEq)]
enum Facts {
    /// Just what the edits say.
    AsMade,
    /// What they really changed. Something later about the same thing can have landed before.
    Own(Vec<Fact>),
    /// They were too old, or too many.
    Gone,
}

/// What's known of one step besides the edit itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Noted {
    pub number: u64,
    /// Nobody if it's a landing, or if dawai did it by itself. For an edit the song says who.
    pub by: Option<By>,
    /// Where the song was once it was done. Read by number first: the running clock goes back by what nobody heard.
    pub at: Place,
    pub what: What,
    /// The edits that landed in it, in the order they did.
    pub landed: Vec<Together>,
    /// The cues that did what they were for in it.
    pub cues: Vec<u64>,
    pub did: Vec<Did>,
    /// The cues that waited and don't any more, though they did nothing.
    pub took_out: Vec<u64>,
}

/// One number in the row: an edit, something else, or an edit that also did something right away.
#[derive(Clone, Copy, Debug)]
pub struct Entry<'a> {
    pub number: u64,
    pub change: Option<&'a Change>,
    pub noted: Option<&'a Noted>,
}

impl<'a> Entry<'a> {
    pub fn by(&self) -> Option<&'a By> {
        let changed = self.change.map(|change| &change.by);
        changed.or(self.noted.and_then(|noted| noted.by.as_ref()))
    }
}

/// How it was when the last step was over.
#[derive(Clone, Debug)]
struct Known {
    running: Ticks,
    course: Moves,
    looping: Option<Looping>,
    /// Those that don't follow the timeline.
    tracks: BTreeMap<Id, OnTrack>,
    /// Those that run, or did.
    players: BTreeMap<Id, Ran>,
    soloed: BTreeMap<Id, Who>,
    /// The cues that wait.
    cues: BTreeSet<u64>,
}

/// Someone has pressed something, and the program isn't done with it yet.
#[derive(Clone, Debug)]
struct Pressed {
    by: Option<By>,
    what: What,
    /// The cues it has taken out before it did anything else. They're in its entry, also if something lands in between.
    took_out: Vec<u64>,
    /// The course and the running tick before it, and its number once it's in the row.
    before: Moves,
    running: Ticks,
    number: Option<u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct Log {
    /// By number.
    pub(crate) all: VecDeque<Noted>,
    known: Known,
    pressed: Option<Pressed>,
    loops: loops::Loops,
    sets: sets::Sets,
    /// The edits and the cues that have landed in the step that isn't over yet.
    landed: (Vec<Together>, Vec<u64>),
    /// What a press had taken out before, for the entry that's written next.
    took_out: Vec<u64>,
    /// The stage is only looking ahead, and will take all of it back. Nothing is written then, and nothing old goes.
    pub is_looking: bool,
    /// The entries that have facts of their own, with about how many bytes those are, and all of these together.
    own: VecDeque<(u64, usize)>,
    bytes: usize,
    /// About once a second of playing: how many samples had been played, and the running tick.
    marks: VecDeque<(i64, Ticks)>,
    /// No moment before this one can be found any more, besides those that are too old.
    from: Ticks,
    /// The newest entry that's gone, besides edits.
    dropped: u64,
    /// The newest that's gone, of edits too.
    pub(crate) gone: u64,
    since_tidied: usize,
}

impl Log {
    pub fn new() -> Log {
        let course = Moves {
            is_playing: false,
            running: Ticks(0),
            song: Ticks(0),
            round: None,
        };
        Log {
            all: VecDeque::new(),
            known: Known {
                running: Ticks(0),
                course,
                looping: None,
                tracks: BTreeMap::new(),
                players: BTreeMap::new(),
                soloed: BTreeMap::new(),
                cues: BTreeSet::new(),
            },
            pressed: None,
            loops: loops::Loops::default(),
            sets: sets::Sets::default(),
            landed: (vec![], vec![]),
            took_out: vec![],
            is_looking: false,
            own: VecDeque::new(),
            bytes: 0,
            marks: VecDeque::new(),
            from: Ticks(0),
            dropped: 0,
            gone: 0,
            since_tidied: 0,
        }
    }

    fn since(&self, number: u64) -> impl Iterator<Item = &Noted> {
        let from = self.all.partition_point(|noted| noted.number <= number);
        self.all.range(from..)
    }
}

impl Stage {
    /// Everything after this number, the oldest first: every edit, and whatever else is still kept. It's as quick however much
    /// there is before it.
    pub fn log_since(&self, number: u64) -> impl Iterator<Item = Entry<'_>> {
        let mut changes = self.song.since(number).peekable();
        let mut noted = self.log.since(number).peekable();
        std::iter::from_fn(move || {
            let change = changes.peek().map(|change| change.number);
            let other = noted.peek().map(|noted| noted.number);
            let number = change.into_iter().chain(other).min()?;
            Some(Entry {
                number,
                change: changes.next_if(|change| change.number == number),
                noted: noted.next_if(|noted| noted.number == number),
            })
        })
    }

    /// Whether everything after this number is still there, besides old edits: those are the song's to keep.
    pub fn log_reaches(&self, number: u64) -> bool {
        number >= self.log.dropped
    }

    /// From this running tick on, any moment can be found again: ten minutes of playing, or less if there's been less, or if too
    /// much has changed.
    pub fn log_goes_back_to(&self) -> Ticks {
        let first = self.log.marks.front();
        first.map_or(self.log.from, |(_, running)| self.log.from.max(*running))
    }
}

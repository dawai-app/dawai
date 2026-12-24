//! Players that run. "Performing" in plan/core.md has the rules.
//!
//! The stage never runs a player's code, and never waits for it. It looks a little ahead, says which loops are to be run, and is
//! told what each gave: [`Stage::loops_to_run`] and [`Stage::loop_came`]. If that isn't there when the loop begins, what's written
//! plays.
//!
//! - Here is what's kept of each, and what others can ask about it.
//! - `rounds` works out where a clip's loops begin.
//! - `ahead` looks for those that come soon, and makes what their players are given.
//! - `going` is what happens: a loop begins, its notes come, a player starts, stops or fails.
use crate::log::Ran;
use crate::{Place, Stage};
use players::{Ask, Gave, Stopped};
use song::{Id, Kind, Who};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use time::Ticks;
use translator::{ByPlayer, Given, Note};

mod ahead;
mod going;
mod rounds;
pub(crate) use ahead::Expected;
use rounds::Round;

/// A loop only counts as late if it was asked for this long before it began, in seconds.
const EARLY: f64 = 0.5;

/// Why a player doesn't run any more.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    By(Who),
    /// This one was started on its clip.
    TookOver(Id),
    /// It ran out of its own time in three loops in a row.
    OutOfTime,
    /// It was late three times in a row, and not each time for that.
    Late,
    /// In this loop, and why.
    Failed {
        n: u64,
        why: String,
    },
    /// Its first run went wrong, so it never began.
    DidntStart(String),
}

/// Whoever says it knows the names of people and players.
impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Ended::By(_) => f.write_str("stopped"),
            Ended::TookOver(_) => f.write_str("stopped, because another took over on its clip"),
            Ended::OutOfTime => {
                f.write_str("stopped: it ran out of time three loops in a row. The Mac may be busy")
            }
            Ended::Late => f.write_str("stopped: it was late three loops in a row"),
            Ended::Failed { n, why } => write!(f, "failed in loop {n}: {why}"),
            Ended::DidntStart(why) => write!(f, "didn't start: {why}"),
        }
    }
}

/// How it is with a player.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayerIs {
    /// Nobody has started it since the song was opened.
    NotStarted,
    /// It was started, and what its first run gives isn't there yet.
    Starting { by: Who },
    Running {
        by: Who,
        /// The loop that plays. Nothing while its clip doesn't.
        in_loop: Option<InLoop>,
    },
    /// And where the song was then.
    Ended { how: Ended, at: Place },
}

#[derive(Clone, Debug, PartialEq)]
pub struct InLoop {
    pub n: u64,
    /// Where it was first heard.
    pub began: Place,
    pub plays: LoopPlays,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LoopPlays {
    Given(Arc<Gave>),
    /// What's written, until it's ready. It couldn't be asked for in time.
    WrittenYet,
    /// What's written, because it wasn't ready in time.
    Written,
}

/// One that runs.
#[derive(Clone, Debug)]
struct Runs {
    by: Who,
    /// The cue that started it, for whoever has to be told.
    number: u64,
    /// How many loops have begun.
    n: u64,
    now: Option<Now>,
    /// The loop before, for when the clock goes back over where this one began.
    before: Option<Now>,
    /// For each loop in a row that counts as late, whether it ran out of its own time.
    row: Vec<bool>,
}

/// The loop that plays.
#[derive(Clone, Debug)]
struct Now {
    round: Round,
    n: u64,
    /// Where it began to be heard. After a jump into the middle of it that's where the song went on.
    began: Place,
    is: Is,
}

#[derive(Clone, Debug)]
enum Is {
    /// The track goes over to it once this has been answered.
    Waits(u64),
    Given {
        gave: Arc<Gave>,
        notes: Arc<[Note]>,
    },
    /// What's written plays for all of it.
    Written,
}

/// One whose first run decides whether it starts.
#[derive(Clone, Debug)]
struct Starts {
    by: Who,
    number: u64,
    since: Ticks,
    /// Its first run, once that's asked for.
    waits: Option<u64>,
}

/// A loop that was asked for.
#[derive(Clone, Debug)]
struct Asked {
    id: u64,
    player: Id,
    n: u64,
    /// Nothing for a first run while its clip doesn't play.
    round: Option<Round>,
    code: String,
    /// Long enough ahead to count.
    early: bool,
    went: Option<Result<Arc<Gave>, Stopped>>,
}

/// A loop the runner has.
#[derive(Clone, Debug)]
struct Away {
    id: u64,
    player: Id,
    /// One before it was stopped for taking too long, while this one waited.
    was_held_up: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Players {
    runs: BTreeMap<Id, Runs>,
    starting: BTreeMap<Id, Starts>,
    ended: BTreeMap<Id, (Ended, Place)>,
    asked: Vec<Asked>,
    to_run: Vec<(u64, Ask)>,
    /// Those the runner has, or is about to get, and hasn't answered, in its order, also if nobody wants them any more.
    away: Vec<Away>,
    last_id: u64,
    /// By track, where the loop began that plays: what began before that is over. It only goes back with the clock.
    over: BTreeMap<Id, Ticks>,
    /// The tracks that play a loop, and which one, as whoever makes the plans was last told.
    sounding: Sounding,
    /// Every loop is known that began up to this running tick.
    seen: Ticks,
    /// Something can have changed since it last looked ahead.
    pub is_stale: bool,
    /// How many samples had been played then.
    looked: i64,
    /// The loops it comes across while it looks.
    pub expected: Vec<Expected>,
    /// What turned when the song was moved by hand, until somebody asks.
    by_hand: Turned,
}

/// A loop as the log needs it.
pub(crate) struct LoopHeard {
    pub track: Id,
    pub clip: Id,
    pub player: Id,
    pub n: u64,
    /// On the running clock.
    pub begins: Ticks,
    pub long: Ticks,
    pub over: Ticks,
    /// Nothing while what's written plays.
    pub notes: Option<Arc<[Note]>>,
}

/// Two loops that came with the same notes are still two, so it's by where those are kept.
type Sounding = BTreeMap<Id, (Round, usize)>;

/// What sounds otherwise by it, for whoever makes the plans.
#[derive(Clone, Debug, Default)]
pub(crate) struct Turned {
    /// The tracks that play another loop.
    pub loops: BTreeSet<Id>,
    /// The tracks that begin afresh.
    pub afresh: BTreeSet<Id>,
}

impl Turned {
    pub fn is_nothing(&self) -> bool {
        self.loops.is_empty() && self.afresh.is_empty()
    }
}

impl Players {
    fn is_idle(&self) -> bool {
        self.runs.is_empty() && self.starting.is_empty()
    }

    /// Whether it runs, or is about to.
    pub fn has(&self, player: Id) -> bool {
        self.runs.contains_key(&player) || self.starting.contains_key(&player)
    }

    /// Every loop is known up to here, so that it's never asked for the same one again.
    pub fn has_seen(&mut self, running: Ticks) {
        self.seen = self.seen.max(running);
    }

    fn take(&mut self, id: u64) -> Option<Asked> {
        let at = self.asked.iter().position(|asked| asked.id == id)?;
        Some(self.asked.remove(at))
    }

    /// The runner is done with this one. It takes one at a time, so if this took too long, all after it had to wait for that.
    fn came(&mut self, id: u64, went: &Result<Gave, Stopped>) {
        let Some(at) = self.away.iter().position(|one| one.id == id) else {
            return;
        };
        let player = self.away.remove(at).player;
        if matches!(went, Err(Stopped::OutOfTime { .. } | Stopped::Late(_))) {
            for one in self.away.iter_mut().filter(|one| one.player != player) {
                one.was_held_up |= one.id > id;
            }
        }
    }

    /// Whether this one isn't there because of another player: that's still before it, or was stopped while it waited.
    fn is_held_up(&self, id: u64) -> bool {
        let one = self.away.iter().find(|one| one.id == id);
        one.is_some_and(|one| {
            let mut all = self.away.iter();
            one.was_held_up || all.any(|other| other.id < id && other.player != one.player)
        })
    }

    /// Nobody waits for its loops any more.
    fn forgets(&mut self, player: Id) {
        self.asked.retain(|asked| asked.player != player);
    }
}

impl Stage {
    /// Every player that's in the sounding copy, and how it is.
    pub fn players(&self) -> Vec<(Id, PlayerIs)> {
        let all = self.sound().of(Kind::Player);
        all.map(|(id, _)| (id, self.player(id))).collect()
    }

    pub fn player(&self, id: Id) -> PlayerIs {
        let players = &self.players;
        if let Some(starts) = players.starting.get(&id) {
            let by = starts.by.clone();
            return PlayerIs::Starting { by };
        }
        if let Some(runs) = players.runs.get(&id) {
            let in_loop = runs.now.as_ref().map(|now| InLoop {
                n: now.n,
                began: now.began,
                plays: match &now.is {
                    Is::Given { gave, .. } => LoopPlays::Given(gave.clone()),
                    Is::Waits(_) => LoopPlays::WrittenYet,
                    Is::Written => LoopPlays::Written,
                },
            });
            let by = runs.by.clone();
            return PlayerIs::Running { by, in_loop };
        }
        let ended = players.ended.get(&id).cloned();
        ended.map_or(PlayerIs::NotStarted, |(how, at)| PlayerIs::Ended {
            how,
            at,
        })
    }

    /// The clip a player is on, as it sounds.
    fn clip_of(&self, player: Id) -> Option<Id> {
        let on = self.sound().value(player, "on")?.id()?;
        (on.kind() == Kind::Clip && self.sound().get(on).is_some()).then_some(on)
    }

    fn track_of_player(&self, player: Id) -> Option<Id> {
        self.sound().get(self.clip_of(player)?)?.owner()
    }

    /// What they do on each track, for the translator. `began` is as in [`Stage::performed`].
    pub(crate) fn by_players(&self, began: Ticks) -> impl Iterator<Item = (Id, ByPlayer)> {
        let over = self.players.over.iter();
        let mut all: BTreeMap<Id, ByPlayer> = over
            .map(|(track, over)| {
                let over = Ticks(over.0.saturating_sub(began.0));
                (*track, ByPlayer { over, given: None })
            })
            .collect();
        for (player, runs) in &self.players.runs {
            let Some(Now {
                round,
                is: Is::Given { notes, .. },
                ..
            }) = &runs.now
            else {
                continue;
            };
            let track = self.track_of_player(*player);
            if let Some(by) = track.and_then(|track| all.get_mut(&track))
                && let Some(clip) = self.clip_of(*player)
            {
                let more = if round.is_launched { began.0 } else { 0 };
                by.given = Some(Given {
                    clip,
                    from: Ticks(round.from.0 - more),
                    long: round.long,
                    notes: notes.clone(),
                });
            }
        }
        all.into_iter()
    }

    /// Every player that somebody has started, for the log. One whose first run hasn't decided yet isn't here.
    pub(crate) fn players_ran(&self) -> BTreeMap<Id, Ran> {
        let ended = self.players.ended.iter();
        let ended = ended.map(|(player, (how, _))| (*player, Ran::Ended(how.clone())));
        let runs = self.players.runs.iter().map(|(player, runs)| {
            let ran = Ran::Yes {
                by: runs.by.clone(),
                cue: runs.number,
                is_late: !runs.row.is_empty(),
            };
            (*player, ran)
        });
        ended.chain(runs).collect()
    }

    /// The loop that each running player is in, for the log.
    pub(crate) fn loops_heard(&self) -> impl Iterator<Item = LoopHeard> {
        self.players.runs.iter().filter_map(|(player, runs)| {
            let now = runs.now.as_ref()?;
            let track = self.track_of_player(*player)?;
            Some(LoopHeard {
                track,
                clip: self.clip_of(*player)?,
                player: *player,
                n: now.n,
                begins: Ticks(now.round.from.0 + now.round.apart),
                long: now.round.long,
                over: *self.players.over.get(&track)?,
                notes: match &now.is {
                    Is::Given { notes, .. } => Some(notes.clone()),
                    Is::Waits(_) | Is::Written => None,
                },
            })
        })
    }

    fn loops_now(&self) -> Sounding {
        let runs = self.players.runs.iter();
        let each = runs.filter_map(|(player, runs)| match runs.now.as_ref()? {
            Now {
                round,
                is: Is::Given { notes, .. },
                ..
            } => {
                let which = notes.as_ptr() as usize;
                Some((self.track_of_player(*player)?, (*round, which)))
            }
            _ => None,
        });
        each.collect()
    }
}

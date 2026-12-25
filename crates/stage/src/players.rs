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
//! - `settings` is what loops give for settings, and who's heard on each.
use crate::log::Ran;
use crate::taken::setting;
use crate::{Place, Stage};
use players::{Ask, Gave, Stopped};
use song::{Id, Kind, Records, Value, Who};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use time::Ticks;
use translator::{ByPlayer, Given, IsSet, Note};

mod ahead;
mod going;
mod line;
mod rounds;
mod settings;

pub(crate) use ahead::Expected;
use line::Line;
use rounds::Round;
pub use rounds::is_too_short;
pub(crate) use settings::Were;
use settings::{Came, GivenBack, Moved, Names, Which};
pub use settings::{Finds, PlayersSetting, PutRight};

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
        /// Its clip plays, but goes round too fast for a player, so what's written plays and it waits.
        too_short: bool,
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
    /// The values it gave that a setting can't have.
    pub put_right: Vec<PutRight>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LoopPlays {
    Given(Arc<Gave>),
    /// What's written, until it's ready. It couldn't be asked for in time.
    WrittenYet,
    /// What's written, until it's ready. It had to wait for other players.
    WrittenBehind,
    /// What's written, because it wasn't ready in time.
    Written,
}

/// One that runs.
#[derive(Clone, Debug)]
struct Runs {
    by: Who,
    /// The cue that started it, for whoever has to be told.
    number: u64,
    /// The highest is the one that was started last.
    start: u64,
    /// How many loops have begun.
    n: u64,
    now: Option<Now>,
    /// The loop before, for when the clock goes back over where this one began.
    before: Option<Now>,
    /// While none plays: the running tick on which the one before ended. The clock can go back over that too.
    ended: Option<Ticks>,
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
    /// What began on its track before this running tick is over.
    over: Ticks,
    is: Is,
    /// Nothing until one of its loops has given a setting.
    moved: Option<Moved>,
}

#[derive(Clone, Debug)]
enum Is {
    /// The track goes over to it once this has been answered.
    Waits {
        id: u64,
        /// Other players were before it, so it's not late by itself.
        behind: bool,
    },
    Given {
        came: Arc<Came>,
        /// Nothing if it only gave settings. Then what's written plays.
        notes: Option<Arc<[Note]>>,
    },
    /// What's written plays for all of it.
    Written,
}

/// One whose first run decides whether it starts.
#[derive(Clone, Debug)]
struct Starts {
    by: Who,
    number: u64,
    start: u64,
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
    went: Option<Result<Arc<Came>, Stopped>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Players {
    runs: BTreeMap<Id, Runs>,
    starting: BTreeMap<Id, Starts>,
    ended: BTreeMap<Id, (Ended, Place)>,
    asked: Vec<Asked>,
    to_run: Vec<(u64, Ask)>,
    /// All that the runner has, also what nobody wants any more.
    line: Line,
    last_id: u64,
    /// By track, where a loop last began or ended for which a player gave the notes: what began before that is over. It only goes
    /// back with the clock.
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
    /// Only while it looks: what the tracks play, so that loops with the same beginning and length share it.
    shared: Option<Vec<(Stretch, Tracks)>>,
    /// What turned when the song was moved by hand, until somebody asks.
    by_hand: Turned,
    /// How many times a player was started, or launched with its clip.
    starts: u64,
    /// For the code that plays, and for newer code that a loop was asked for with.
    names: BTreeMap<Id, Vec<Names>>,
    given_back: BTreeMap<Which, GivenBack>,
    /// What players set each setting to that they have, as whoever makes the plans was last told.
    moving: BTreeMap<Which, IsSet>,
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

/// Where a loop begins, by the running clock and in the song, and for how much of it the tracks are read.
type Stretch = (i64, Ticks, i64);
/// What each track plays there.
type Tracks = Arc<Vec<(String, Vec<players::Note>)>>;

/// What a player is on. One runs on each.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum On {
    Clip(Id),
    Setting(Which),
}

impl On {
    /// Nothing if that's gone in this copy of the song, or if it's something no player can run on yet.
    fn of(song: &Records, player: Id) -> Option<On> {
        let on = song.value(player, "on")?.id()?;
        match on.kind() {
            Kind::Clip => song.get(on).map(|_| On::Clip(on)),
            Kind::Node => {
                let id = song.value(player, "setting")?.text()?.to_string();
                setting(song, on, &id)?;
                Some(On::Setting((on, id)))
            }
            _ => None,
        }
    }
}

/// By track.
type Sounding = BTreeMap<Id, Loop>;

/// Two loops that came with the same notes are still two, so it's by where those are kept. That's why it holds on to them: once
/// they're gone, others could be kept in the same place.
#[derive(Clone, Debug)]
struct Loop {
    round: Round,
    notes: Arc<[Note]>,
}

impl PartialEq for Loop {
    fn eq(&self, other: &Loop) -> bool {
        self.round == other.round && Arc::ptr_eq(&self.notes, &other.notes)
    }
}

/// What sounds otherwise by it, for whoever makes the plans.
#[derive(Clone, Debug, Default)]
pub(crate) struct Turned {
    /// The tracks that play another loop.
    pub loops: BTreeSet<Id>,
    /// The tracks that begin afresh.
    pub afresh: BTreeSet<Id>,
    /// The settings that a player moves in another way, or doesn't any more.
    pub settings: BTreeSet<Which>,
}

impl Turned {
    pub fn is_nothing(&self) -> bool {
        self.loops.is_empty() && self.afresh.is_empty() && self.settings.is_empty()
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

    /// Nobody waits for its loops any more.
    fn forgets(&mut self, player: Id) {
        self.asked.retain(|asked| asked.player != player);
        self.line.forgets(player);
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
                    Is::Given { came, .. } => LoopPlays::Given(came.gave.clone()),
                    Is::Waits { behind: false, .. } => LoopPlays::WrittenYet,
                    Is::Waits { behind: true, .. } => LoopPlays::WrittenBehind,
                    Is::Written => LoopPlays::Written,
                },
                put_right: match &now.is {
                    Is::Given { came, .. } => came.put_right.clone(),
                    Is::Waits { .. } | Is::Written => vec![],
                },
            });
            let by = runs.by.clone();
            let too_short = in_loop.is_none()
                && self
                    .clip_of(id)
                    .is_some_and(|clip| self.is_too_short_now(clip));
            return PlayerIs::Running {
                by,
                in_loop,
                too_short,
            };
        }
        let ended = players.ended.get(&id).cloned();
        ended.map_or(PlayerIs::NotStarted, |(how, at)| PlayerIs::Ended {
            how,
            at,
        })
    }

    /// What a player is on, as it sounds.
    fn on(&self, player: Id) -> Option<On> {
        On::of(self.sound(), player)
    }

    fn clip_of(&self, player: Id) -> Option<Id> {
        match self.on(player)? {
            On::Clip(clip) => Some(clip),
            On::Setting(_) => None,
        }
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
                is: Is::Given {
                    notes: Some(notes), ..
                },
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
                    Is::Given { notes, .. } => notes.clone(),
                    Is::Waits { .. } | Is::Written => None,
                },
            })
        })
    }

    fn loops_now(&self) -> Sounding {
        let runs = self.players.runs.iter();
        let each = runs.filter_map(|(player, runs)| match runs.now.as_ref()? {
            Now {
                round,
                is: Is::Given {
                    notes: Some(notes), ..
                },
                ..
            } => {
                let (round, notes) = (*round, notes.clone());
                Some((self.track_of_player(*player)?, Loop { round, notes }))
            }
            _ => None,
        });
        each.collect()
    }
}

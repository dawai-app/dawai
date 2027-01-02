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
//! - `as_notes` is what "Keep as notes" writes.
//! - `left_out` is which of them a file misses.
//! - `repeated` is the loops that play now, again and again, for measuring what's playing.
//! - `settings` is what loops give for settings, and who's heard on each.
use crate::log::Ran;
use crate::taken::setting;
use crate::{OnTrack, Place, Stage};
use players::{Ask, Gave, Stopped};
use song::{Id, Kind, Records, Who};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use time::Ticks;
use translator::{ByPlayer, Given, IsSet, Note};

mod ahead;
mod as_notes;
mod first;
mod going;
mod left_out;
mod line;
mod repeated;
mod rounds;
mod settings;
mod tracks;

pub(crate) use ahead::Expected;
pub use as_notes::NoNotes;
pub use first::FirstLoops;
pub use left_out::LeftOut;
use line::Line;
pub(crate) use rounds::Plays;
use rounds::Round;
pub use rounds::is_too_short;
pub(crate) use settings::Were;
use settings::{Came, GivenBack, Moved, Names, Which};
pub use settings::{Finds, PlayersSetting, Points, PutRight, SetsTried, sets_tried};
pub use tracks::TrackGiven;

/// A loop only counts as late if it was asked for this long before it began, in seconds.
const EARLY: f64 = 0.5;

/// Why a player doesn't run any more.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    By(Who),
    /// It was on a setting, and this one gave that back.
    TookBack(Who),
    /// This one was started on the same clip or setting.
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
    /// Its first run went wrong, so it never began. `by` tried to start it.
    DidntStart {
        why: String,
        by: Who,
        /// It ran out of its own time, or no answer came. A busy computer can do that to a good one.
        busy: bool,
    },
}

/// Whoever says it knows the names of people and players.
impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Ended::By(_) | Ended::TookBack(_) => f.write_str("stopped"),
            Ended::TookOver(_) => f.write_str("stopped, because another took over"),
            Ended::OutOfTime => {
                f.write_str("stopped: it ran out of time three loops in a row. The Mac may be busy")
            }
            Ended::Late => f.write_str("stopped: it was late three loops in a row"),
            Ended::Failed { n, why } => write!(f, "failed in loop {n}: {why}"),
            Ended::DidntStart { why, .. } => write!(f, "didn't start: {why}"),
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
    /// The running tick on which it began to run.
    since: Ticks,
    /// How many loops have begun.
    n: u64,
    now: Option<Now>,
    /// The loop before, for when the clock goes back over where this one began.
    before: Option<Now>,
    /// Where that one was heard, what was over on each track when it ended, as in [`Players::over`].
    over: BTreeMap<Id, Ticks>,
    /// While none plays: the running tick on which the one before ended. The clock can go back over that too.
    ended: Option<Ticks>,
    /// For each loop in a row that counts as late, whether it ran out of its own time.
    row: Vec<bool>,
    /// The tracks on which its last loop that was ready was heard. While a later one is late, or still to come, what's written plays
    /// there, and nobody behind it steps in.
    held: BTreeSet<Id>,
}

/// The loop that plays.
#[derive(Clone, Debug)]
struct Now {
    round: Round,
    n: u64,
    /// The code that it began with.
    code: String,
    /// Where it began to be heard. After a jump into the middle of it that's where the song went on.
    began: Place,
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
        notes: Notes,
    },
    /// What's written plays for all of it.
    Written,
}

/// What a loop has for tracks.
#[derive(Clone, Debug)]
enum Notes {
    /// It only gave settings. Then what's written plays, or what another player gives.
    None,
    /// For its clip.
    Clip(Arc<[Note]>),
    /// From a player on the song, by track. One it left out isn't here. No notes is silence.
    Tracks(BTreeMap<Id, Arc<[Note]>>),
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
    /// For a player on the song: which track each name stood for when it was asked.
    called: BTreeMap<String, Id>,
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
    /// The tracks where a loop was joined after it began, or came back with the clock, since then. So what sounds there
    /// isn't over.
    joined: BTreeSet<Id>,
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
    /// Nothing for a player on the song.
    pub clip: Option<Id>,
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

/// What a player is on. One runs on each clip and each setting, and any number on the song.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum On {
    Clip(Id),
    Setting(Which),
    Song,
}

/// Whether it's on the whole song or on a setting, and not on a clip.
pub(crate) fn is_on_the_song(song: &Records, player: Id) -> bool {
    matches!(On::of(song, player), Some(On::Song | On::Setting(_)))
}

impl On {
    /// Nothing if that's gone in this copy of the song.
    fn of(song: &Records, player: Id) -> Option<On> {
        let on = song.value(player, "on")?.id()?;
        match on.kind() {
            Kind::Clip => song.get(on).map(|_| On::Clip(on)),
            Kind::Node => {
                let id = song.value(player, "setting")?.text()?.to_string();
                setting(song, on, &id)?;
                Some(On::Setting((on, id)))
            }
            Kind::Song => Some(On::Song),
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
    player: Id,
    /// Nothing for a player on the song.
    clip: Option<Id>,
    round: Round,
    notes: Arc<[Note]>,
}

impl PartialEq for Loop {
    fn eq(&self, other: &Loop) -> bool {
        (self.player, self.clip, self.round) == (other.player, other.clip, other.round)
            && Arc::ptr_eq(&self.notes, &other.notes)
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
    /// Whether one runs on the song or on a setting, or is about to. Those go on for as long as the song plays.
    pub(crate) fn players_on_the_song(&self) -> impl Iterator<Item = Id> {
        let all = self.players.runs.keys().chain(self.players.starting.keys());
        all.copied().filter(|id| is_on_the_song(self.sound(), *id))
    }

    /// Whoever ran them is gone, and every loop that was asked for goes unanswered. Call it once none runs any more.
    pub(crate) fn forgets_the_runner(&mut self) {
        self.players.line = Line::default();
        self.players.asked.clear();
        self.players.to_run.clear();
    }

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
            On::Setting(_) | On::Song => None,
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
                (
                    *track,
                    ByPlayer {
                        over,
                        given: vec![],
                    },
                )
            })
            .collect();
        for (track, one) in self.loops_now() {
            let Some(by) = all.get_mut(&track) else {
                continue;
            };
            let from = match (one.clip, self.on_tracks.of(track)) {
                (Some(_), _) if one.round.is_launched => one.round.from.0 - began.0,
                // The song's loop, by the clock of a track that plays a launched clip.
                (None, OnTrack::Clip { .. }) => one.round.from.0 + one.round.apart - began.0,
                _ => one.round.from.0,
            };
            by.given = vec![Given {
                clip: one.clip,
                from: Ticks(from),
                begins: Ticks(from),
                long: one.round.long,
                notes: one.notes,
            }];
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
}

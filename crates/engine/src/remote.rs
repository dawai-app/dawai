//! Speaks with a [`Player`](crate::Player) from another thread. Neither ever waits for the other.
use crate::joined::Described;
use crate::levels::{Levels, taken};
use crate::notes_box::V;
use crate::place::{Place, Start};
use crate::plan::{CableId, NodeId, Plan};
use crate::ready::Ready;
use crate::settings::blocks_ahead;
use crate::spare::Spare;
use kit::SampleRate;
use kit::describe::Def;
use rtrb::{Consumer, Producer, RingBuffer};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

/// How many things can be asked for before the player gets to them.
const ASKS: usize = 1024;

/// How many plans can be on their way at once, from being sent until the one before them comes back.
pub(crate) const WAITING: usize = 8;

/// How many things the player can tell before this end looks.
const TELLS: usize = 4096;

/// What a player is asked while it plays.
pub(crate) enum Ask {
    /// Which of the cables that can be shut, and whether to.
    Shut(CableId, bool),
    Stop,
    Turn(Knob),
    Change(Box<Swap>),
}

/// A knob that's turned, in one plan.
pub(crate) struct Knob {
    pub plan: u64,
    /// Which node there, in the order they run, and which of those in it if it's a box.
    pub node: usize,
    pub inside: Option<usize>,
    pub setting: usize,
    pub value: f32,
}

/// A plan on its way to the player, with all the room it needs. Afterwards it takes the one before back the same way.
pub(crate) struct Swap {
    pub ready: Ready,
    pub number: u64,
    /// On which sample since the player began. Nothing for as soon as it can.
    pub at: Option<i64>,
    /// Its tempo map is another one.
    pub tempo: bool,
    /// The tracks that begin afresh.
    pub afresh: Vec<usize>,
    pub places: Vec<Box<[Place]>>,
    pub spare: Spare<1>,
    pub eight: Spare<V>,
}

/// When another plan takes over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// As soon as it can: after the plans that were asked for before it, and once the one that plays has taken over
    /// everywhere. A node that runs late gets there later. When nothing is on its way, it's with the next block.
    Now,
    /// On this sample since the player began, by the samples it has been asked for. What's heard is behind that by
    /// [`Player::late`](crate::Player::late). If the sample is past, it's as soon as it can.
    At(i64),
}

/// A node that was switched off because it went wrong. Sound passes round it from then on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    pub node: NodeId,
    pub why: Why,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It gave something that isn't a number, or is far too large to be sound.
    NotSound,
    /// Its code stopped with a mistake.
    Stopped,
}

/// The other end of a player. Keep it on any thread but the audio one.
pub struct Remote {
    asks: Producer<Ask>,
    failed: Consumer<Failed>,
    landed: Consumer<(u64, i64)>,
    over: Consumer<u64>,
    back: Consumer<Box<Swap>>,
    rate: u32,
    /// The last plan, with what still rings of those before it.
    described: Described,
    /// Those the player may still have, each with its number, and how many haven't come back yet.
    plans: VecDeque<(u64, Knobs)>,
    /// How loud the tracks are in each of those.
    levels: VecDeque<(u64, Levels)>,
    away: usize,
    /// How many plans there have been after the first.
    count: u64,
    /// The tempo map of the last one.
    time: time::TimeMap,
    /// The tick the player has got to.
    at: Arc<AtomicI64>,
    start: Start,
}

/// Where the nodes of a plan are, for turning their knobs.
type Knobs = HashMap<NodeId, (usize, Option<usize>, &'static Def)>;

/// The player's end.
pub(crate) struct Line {
    pub asks: Consumer<Ask>,
    pub failed: Producer<Failed>,
    /// Which plan has taken over, and on which sample.
    pub landed: Producer<(u64, i64)>,
    /// What has fallen silent, by its number.
    pub over: Producer<u64>,
    pub back: Producer<Box<Swap>>,
    pub at: Arc<AtomicI64>,
}

pub(crate) fn connect(ready: &mut Ready, start: Start) -> (Line, Remote) {
    let (ask, asks) = RingBuffer::new(ASKS);
    // Each node says so once at most.
    let (fail, failed) = RingBuffer::new(ready.count.max(TELLS));
    let (land, landed) = RingBuffer::new(TELLS);
    let (tell, over) = RingBuffer::new(TELLS);
    let (hand, back) = RingBuffer::new(WAITING);
    let at = Arc::new(AtomicI64::new(start.at.0));
    let line = Line {
        asks,
        failed: fail,
        landed: land,
        over: tell,
        back: hand,
        at: at.clone(),
    };
    let described = ready.described.take().unwrap_or_default();
    let remote = Remote {
        asks: ask,
        failed,
        landed,
        over,
        back,
        rate: ready.rate,
        plans: VecDeque::from([(0, knobs(&described))]),
        levels: VecDeque::from([(0, ready.levels.clone())]),
        described,
        away: 0,
        count: 0,
        time: ready.time.clone(),
        at,
        start,
    };
    (line, remote)
}

fn knobs(described: &Described) -> Knobs {
    let nodes = &described.nodes;
    let stays = |i: &usize| !described.each[*i].leaves;
    let knob = |i: usize| {
        let at = described.each[nodes.outermost(i)].at;
        let inside = nodes.boxes[i].map(|_| described.places[i]);
        (nodes.all[i].id, (at, inside, nodes.all[i].is))
    };
    (0..nodes.all.len()).filter(stays).map(knob).collect()
}

impl Remote {
    /// Shuts a sound cable between two tracks, or opens it again, from the next block on. It fades over 5 ms, but
    /// what's shut before the first block starts shut.
    /// Nothing else changes: whatever comes before it goes on playing.
    pub fn shut(&mut self, cable: CableId, shut: bool) -> Result<(), String> {
        let mut lines = self.described.lines.iter();
        if !lines.any(|line| line.id == Some(cable) && line.shuts && !line.old) {
            return Err(format!(
                "cable {} doesn't take sound from one track to another, so it can't be shut",
                cable.0
            ));
        }
        self.ask(Ask::Shut(cable, shut))
    }

    /// Stops the song a few milliseconds from now, and it stands still there. Every note is let go, and the player goes on
    /// giving what still rings.
    pub fn stop(&mut self) -> Result<(), String> {
        self.ask(Ask::Stop)
    }

    /// Another plan takes over while the song goes on. What's in both goes on as it was, and only what differs changes:
    /// settings slide, cables fade, and a note that sounds keeps sounding until its new end. In `afresh` are the tracks,
    /// by their place in the plan, that begin as if the song had started there. It gives the plan's number, for
    /// [`Remote::landed`]. A plan that's refused changes nothing.
    pub fn change(&mut self, plan: Plan, when: When, afresh: &[usize]) -> Result<u64, String> {
        self.tidy();
        if self.away == WAITING {
            return Err("the player hasn't taken the plans before this one yet".into());
        }
        let (ready, described) = Ready::after(plan, self.rate, &mut self.described)?;
        let ahead = blocks_ahead(SampleRate(self.rate as f32));
        let room = |_: &usize| vec![Place::NOWHERE; ahead].into_boxed_slice();
        let (number, time) = (self.count + 1, ready.time.clone());
        let levels = ready.levels.clone();
        let swap = Swap {
            number,
            at: match when {
                When::Now => None,
                When::At(at) => Some(at),
            },
            tempo: !time.has_the_tempo_of(&self.time),
            afresh: afresh.to_vec(),
            places: ready.latenesses.iter().map(room).collect(),
            spare: Spare::new(ready.most),
            eight: Spare::new(ready.most),
            ready,
        };
        self.ask(Ask::Change(Box::new(swap)))?;
        (self.count, self.time) = (number, time);
        self.away += 1;
        self.plans.push_back((number, knobs(&described)));
        self.levels.push_back((number, levels));
        self.described = described;
        Ok(number)
    }

    /// Someone turns a knob to this. It counts from the next block on, until a plan sets it again, and it doesn't wait for
    /// a plan that's still to come.
    pub fn turn(&mut self, node: NodeId, setting: &str, value: f32) -> Result<(), String> {
        let mut knobs = self
            .plans
            .iter()
            .rev()
            .filter_map(|(_, knobs)| knobs.get(&node));
        let (_, _, is) = *knobs
            .next()
            .ok_or_else(|| format!("there's no node {}", node.0))?;
        let found = is.settings.iter().position(|s| s.id == setting);
        let found = found.ok_or_else(|| format!("{} has no setting \"{setting}\"", is.name))?;
        is.settings[found].check(value)?;
        if self.asks.slots() < self.plans.len() {
            return Err("the player hasn't kept up with what it was asked".into());
        }
        for (plan, knobs) in &self.plans {
            if let Some((at, inside, same)) = knobs.get(&node)
                && same.id == is.id
            {
                let knob = Knob {
                    plan: *plan,
                    node: *at,
                    inside: *inside,
                    setting: found,
                    value,
                };
                let asked = self.asks.push(Ask::Turn(knob));
                asked.map_err(|_| "the player hasn't kept up with what it was asked")?;
            }
        }
        Ok(())
    }

    /// Frees what the player has handed back. Call it now and then, when nothing is more pressing: an echo can have many
    /// megabytes.
    pub fn tidy(&mut self) {
        while let Ok(swap) = self.back.pop() {
            self.away -= 1;
            // The plans before that one can't be asked anything any more.
            self.plans.retain(|(number, _)| *number >= swap.number);
            self.levels.retain(|(number, _)| *number >= swap.number);
        }
        let over: Vec<_> = std::iter::from_fn(|| self.over.pop().ok()).collect();
        if !over.is_empty() {
            self.described.forget(&over);
        }
    }

    /// The next plan that has taken over since this was last asked: its number, and on which sample since the player began.
    pub fn landed(&mut self) -> Option<(u64, i64)> {
        self.landed.pop().ok()
    }

    fn ask(&mut self, ask: Ask) -> Result<(), String> {
        let asked = self.asks.push(ask);
        asked.map_err(|_| "the player hasn't kept up with what it was asked".into())
    }

    /// Where in the song the sound is that the player hands over next, not counting what nodes delay. It's the first
    /// tick that hasn't been heard, so another player that starts there leaves none out and repeats none.
    pub fn place(&self) -> Start {
        let mut place = self.start;
        place.at.0 = self.at.load(Ordering::Relaxed);
        place
    }

    /// How far from 0 each track's sound has been at most, left and right, since this was last asked: 1 is as loud as a sound
    /// device can play. It's for the node that each [`Track`](crate::Track) of the last plan names. The player is ahead of what's
    /// heard, by what the device has asked for.
    pub fn levels(&mut self) -> Vec<(NodeId, [f32; 2])> {
        taken(self.levels.iter().map(|(_, levels)| levels))
    }

    /// The next node that failed since this was last asked.
    pub fn failed(&mut self) -> Option<Failed> {
        self.failed.pop().ok()
    }
}

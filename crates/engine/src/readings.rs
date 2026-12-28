//! The numbers that nodes show, such as how far a compressor turns the sound down, for whoever draws them. Only for the nodes that
//! somebody asks for. As with [`levels`](crate::levels), the audio thread writes with single steps, and the other thread takes what's
//! there and leaves nothing, so nobody waits.
use crate::plan::NodeId;
use kit::describe::Setting;
use kit::engine::SHOWS;
use kit::{Which, Wide};
use std::collections::{HashSet, VecDeque};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

/// Belongs to one plan. The player has it, and its [`Remote`](crate::Remote) too.
pub(crate) type Readings = Arc<[Reading]>;

/// One number of a node since it was last taken: the least and the most, over all its voices that sound. The most says how far a
/// compressor went, and the least whether a gate was ever open.
pub(crate) type Read = (NodeId, &'static str, [f32; 2]);

pub(crate) struct Reading {
    node: NodeId,
    /// Somebody asks for it. If not, the audio thread looks at this and does nothing more.
    wanted: AtomicBool,
    /// Each with its id, in the order the node shows them.
    numbers: Box<[(&'static str, Span)]>,
}

/// The least and the most, as the bits of an `f32`. Neither is finite while there's nothing.
struct Span {
    least: AtomicU32,
    most: AtomicU32,
}

impl Span {
    const LEAST: f32 = f32::INFINITY;
    const MOST: f32 = f32::NEG_INFINITY;

    fn new() -> Span {
        Span {
            least: AtomicU32::new(Self::LEAST.to_bits()),
            most: AtomicU32::new(Self::MOST.to_bits()),
        }
    }

    /// Only the audio thread does this. If it's taken in between, what's left out here was in what was taken.
    fn hear(&self, x: f32) {
        if x < f32::from_bits(self.least.load(Relaxed)) {
            self.least.store(x.to_bits(), Relaxed);
        }
        if x > f32::from_bits(self.most.load(Relaxed)) {
            self.most.store(x.to_bits(), Relaxed);
        }
    }

    fn take(&self) -> Option<[f32; 2]> {
        let least = f32::from_bits(self.least.swap(Self::LEAST.to_bits(), Relaxed));
        let most = f32::from_bits(self.most.swap(Self::MOST.to_bits(), Relaxed));
        // The two aren't taken in one step, so the audio thread can have written only one of them since the last time.
        match (least.is_finite(), most.is_finite()) {
            (true, true) => Some([least, most]),
            (true, false) => Some([least; 2]),
            (false, true) => Some([most; 2]),
            (false, false) => None,
        }
    }
}

impl Reading {
    pub fn new(node: NodeId, shows: &[Setting]) -> Reading {
        Reading {
            node,
            wanted: AtomicBool::new(false),
            numbers: shows.iter().map(|show| (show.id, Span::new())).collect(),
        }
    }

    /// Takes in what it showed in this block, for these of its voices. What isn't a number is left out.
    pub fn hear<const V: usize>(&self, shown: &[Wide<V>; SHOWS], voices: Which<V>) {
        for ((_, span), x) in self.numbers.iter().zip(shown) {
            let all = x.0.iter().zip(voices.0);
            let sounds = all.filter(|(x, sounds)| *sounds && x.is_finite());
            sounds.for_each(|(x, _)| span.hear(*x));
        }
    }

    /// It starts with nothing each time somebody begins to ask, so nobody gets a number from long ago.
    fn want(&self, wanted: bool) {
        if wanted && !self.wanted.load(Relaxed) {
            for _ in self.take() {}
        }
        self.wanted.store(wanted, Relaxed);
    }

    fn take(&self) -> impl Iterator<Item = Read> {
        let all = self.numbers.iter();
        all.filter_map(|(id, span)| Some((self.node, *id, span.take()?)))
    }
}

/// The one at this place, if somebody asks for it. A render has none at all.
pub(crate) fn wanted(readings: &[Reading], at: Option<usize>) -> Option<&Reading> {
    readings.get(at?).filter(|one| one.wanted.load(Relaxed))
}

/// The other thread's end of all of a player's.
pub(crate) struct Reader {
    /// Those of the plans that the player may still have, each with the plan's number. Two can count while one takes over.
    plans: VecDeque<(u64, Readings)>,
    /// What was left in plans that are gone.
    kept: Vec<Read>,
    asked: HashSet<NodeId>,
}

impl Reader {
    pub fn new(first: Readings) -> Reader {
        Reader {
            plans: VecDeque::from([(0, first)]),
            kept: vec![],
            asked: HashSet::new(),
        }
    }

    /// From now on it's these nodes. One that isn't there counts as soon as a plan has it.
    pub fn watch(&mut self, nodes: &[NodeId]) {
        self.asked = nodes.iter().copied().collect();
        self.kept.retain(|(node, ..)| self.asked.contains(node));
        for (_, readings) in &self.plans {
            self.ask(readings);
        }
    }

    /// Another plan is on its way to the player.
    pub fn comes(&mut self, plan: u64, readings: Readings) {
        self.ask(&readings);
        self.plans.push_back((plan, readings));
    }

    fn ask(&self, readings: &Readings) {
        let each = readings.iter();
        each.for_each(|one| one.want(self.asked.contains(&one.node)));
    }

    /// The player is done with every plan before this one.
    pub fn is_at(&mut self, plan: u64) {
        while let Some((_, gone)) = self.plans.pop_front_if(|(number, _)| *number < plan) {
            take(&gone, &mut self.kept);
        }
    }

    pub fn take(&mut self) -> Vec<Read> {
        let mut all = std::mem::take(&mut self.kept);
        for (_, readings) in &self.plans {
            take(readings, &mut all);
        }
        all
    }
}

fn take(readings: &Readings, all: &mut Vec<Read>) {
    let wanted = readings.iter().filter(|one| one.wanted.load(Relaxed));
    for (node, id, [least, most]) in wanted.flat_map(Reading::take) {
        match all.iter_mut().find(|(n, i, _)| (*n, *i) == (node, id)) {
            Some((.., now)) => *now = [now[0].min(least), now[1].max(most)],
            None => all.push((node, id, [least, most])),
        }
    }
}

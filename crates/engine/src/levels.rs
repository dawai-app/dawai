//! How loud nodes have been, for whoever shows it. The audio thread only ever raises these numbers, and the other thread takes
//! them and leaves nothing, each in one step. So no loud moment gets lost between two looks, and nobody waits.
use crate::out::{Out, sides};
use crate::plan::NodeId;
use std::array::from_fn;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// Belongs to one plan. The player has it, and its [`Remote`](crate::Remote) too.
pub(crate) type Levels = Arc<[Level]>;

pub(crate) struct Level {
    pub node: NodeId,
    /// Which of the plan's `outs` it gives.
    out: usize,
    /// The furthest from 0 on each side since it was last taken. As the bits of an `f32`.
    most: [AtomicU32; 2],
}

impl Level {
    pub fn new(node: NodeId, out: usize) -> Level {
        let most = Default::default();
        Level { node, out, most }
    }

    /// Takes in what it gave in this block. What isn't a number counts as silence.
    pub fn hear(&self, outs: &[Out]) {
        let Some(Out::Sound { now, .. }) = outs.get(self.out) else {
            return;
        };
        let mut most = [0.0f32; 2];
        for sample in now {
            let sample = sides(*sample);
            most = from_fn(|side| most[side].max(sample[side].abs()));
        }
        for (all, now) in self.most.iter().zip(most) {
            // Only this thread raises it. If it's taken in between, what's left out here was no louder than what was taken.
            let is_louder = now > f32::from_bits(all.load(Ordering::Relaxed));
            if is_louder && now.is_finite() {
                all.store(now.to_bits(), Ordering::Relaxed);
            }
        }
    }

    fn take(&self) -> [f32; 2] {
        from_fn(|side| f32::from_bits(self.most[side].swap(0, Ordering::Relaxed)))
    }
}

/// How loud nodes were in plans that are gone, and that nobody has asked for yet.
pub(crate) type Kept = Vec<(NodeId, [f32; 2])>;

fn raise(now: &mut [f32; 2], by: [f32; 2]) {
    *now = from_fn(|side| now[side].max(by[side]));
}

/// The player is done with this plan, and what's left in it is kept.
pub(crate) fn keep(kept: &mut Kept, levels: &Levels) {
    let left = levels.iter().map(|level| (level.node, level.take()));
    for (node, sides) in left.filter(|(_, sides)| *sides != [0.0; 2]) {
        match kept.iter_mut().find(|(there, _)| *there == node) {
            Some((_, now)) => raise(now, sides),
            None => kept.push((node, sides)),
        }
    }
}

/// The nodes of the last of these plans, and how loud each has been in any of them: while one takes over, both can have it. And
/// in those before them, whose levels were `kept`.
pub(crate) fn taken<'a>(
    plans: impl DoubleEndedIterator<Item = &'a Levels>,
    kept: &mut Kept,
) -> Vec<(NodeId, [f32; 2])> {
    let mut before = std::mem::take(kept);
    let mut all: Vec<(NodeId, [f32; 2])> = vec![];
    for (i, levels) in plans.rev().enumerate() {
        let new: Vec<_> = levels
            .iter()
            .map(|level| (level.node, level.take()))
            .collect();
        if i == 0 {
            all = new;
            continue;
        }
        before.extend(new.into_iter().filter(|(_, sides)| *sides != [0.0; 2]));
    }
    for (node, sides) in before {
        if let Some((_, now)) = all.iter_mut().find(|(there, _)| *there == node) {
            raise(now, sides);
        }
    }
    all
}

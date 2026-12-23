//! What each setting is in a block: what sets it, and everything that's added to that.
use crate::out::Out;
use crate::place::Place;
use crate::plan::{Curve, Set, Then};
use kit::describe::{Moves, Setting};
use kit::engine::Given;
use kit::{BLOCK, Wide};
use std::array::from_fn;
use time::{Ticks, TimeMap};

/// A cable that moves a setting.
pub(crate) struct Mover {
    /// Which node, in the order they run.
    pub from: usize,
    pub wait: usize,
    /// Along the setting's scale.
    pub amount: f32,
    /// It gives something for every sample, and the setting takes that.
    pub fast: bool,
}

/// One setting of one node.
pub(crate) struct Moving {
    of: &'static Setting,
    set: Set,
    movers: Vec<Mover>,
    /// What sets it, and how far the slow cables move it, at the end of the last block.
    was: (f32, f32),
    /// Everything together, at the end of the last block and of this one.
    from: f32,
    to: f32,
    /// The sample a switch or a choice changes on.
    step: usize,
    every: Option<Box<[Wide<1>; BLOCK]>>,
}

impl Moving {
    pub fn new(of: &'static Setting, set: Set, movers: Vec<Mover>) -> Self {
        let still = if let Set::Still(x) = set { x } else { 0.0 };
        let fast = movers.iter().any(|m| m.fast);
        Moving {
            of,
            set,
            movers,
            was: (still, 0.0),
            from: still,
            to: still,
            step: 0,
            every: fast.then(|| Box::new([Wide::ZERO; BLOCK])),
        }
    }

    /// Works it out for the next block.
    pub fn next(&mut self, place: &Place, time: &TimeMap, rate: f64, outs: &[Out]) {
        if self.movers.is_empty() && !matches!(self.set, Set::Curve(_)) {
            return; // it never moves
        }
        let slow = self.movers.iter().filter(|m| !m.fast);
        let by = slow.map(|m| m.amount * outs[m.from].end(m.wait)).sum();
        if let Some(start) = place.starts {
            // It begins at its value, and doesn't slide there.
            if let Set::Curve(curve) = &self.set {
                self.was.0 = value(self.of, curve, Ticks(start.0 + 1), start.0 as f64);
            }
            self.was.1 = by;
            self.to = self.moved(self.was.0, by);
        }
        let was = self.was;
        let set = self.set_at_end(place, time, rate);
        self.was = (set, by);
        self.from = self.to;
        let Some(every) = &mut self.every else {
            self.to = self.moved(set, by);
            return;
        };
        let mut moved = Wide::<BLOCK>(from_fn(|i| part_way(was.1, by, i)));
        for m in self.movers.iter().filter(|m| m.fast) {
            moved += Wide(outs[m.from].every(m.wait)) * m.amount;
        }
        let set = Wide::<BLOCK>(from_fn(|i| part_way(was.0, set, i)));
        **every = self.of.moved(set, moved).0.map(|x| Wide([x]));
        self.to = every[BLOCK - 1].0[0];
    }

    fn moved(&self, set: f32, by: f32) -> f32 {
        self.of.moved(set, Wide([by])).0[0]
    }

    /// What sets it, at the block's last sample. For a switch or a choice it also finds where in the block it changes.
    fn set_at_end(&mut self, place: &Place, time: &TimeMap, rate: f64) -> f32 {
        let Set::Curve(curve) = &self.set else {
            return self.was.0;
        };
        if self.of.unit.moves() != Moves::Never {
            let last = place.stretches().last();
            return last.map_or(self.was.0, |s| value(self.of, curve, s.ticks.1, s.last));
        }
        let mut now = self.was.0;
        self.step = 0;
        let mut change = |to, step| {
            if to != now {
                (now, self.step) = (to, step);
            }
        };
        for s in place.stretches() {
            let (start, end) = s.ticks;
            if s.after_jump {
                change(value(self.of, curve, start, start.0 as f64), s.first);
            }
            let first = curve.points.partition_point(|p| p.at < start);
            for p in curve.points[first..].iter().take_while(|p| p.at < end) {
                change(p.value, s.sample_of(p.at, time, rate));
            }
        }
        now
    }

    pub fn given(&self) -> Given<'_, 1> {
        Given {
            step: self.step,
            every: self.every.as_deref(),
            sample: match &self.set {
                Set::Sample(sample) => sample.as_deref(),
                _ => None,
            },
            ..Given::moving(Wide([self.from]), Wide([self.to]))
        }
    }
}

/// From one block's end to the next. What doesn't move stays exact.
fn part_way(from: f32, to: f32, i: usize) -> f32 {
    from + (to - from) * ((i + 1) as f32 / BLOCK as f32)
}

/// A curve's value at a place in ticks, once every point before `end` has been reached.
fn value(of: &Setting, curve: &Curve, end: Ticks, place: f64) -> f32 {
    let reached = curve.points.partition_point(|p| p.at < end);
    let Some(p) = reached.checked_sub(1).map(|i| curve.points[i]) else {
        return curve.points.first().map_or(of.start, |p| p.value);
    };
    match curve.points.get(reached) {
        Some(next) if p.then == Then::Line => {
            let part = (place - p.at.0 as f64) / (next.at.0 - p.at.0) as f64;
            of.between(p.value, next.value, part as f32)
        }
        _ => p.value,
    }
}

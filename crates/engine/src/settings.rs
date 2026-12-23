//! What each setting is in a block: what sets it, and everything that's added to that.
use crate::out::Out;
use crate::place::Place;
use crate::plan::{Curve, Point, Set, Then};
use kit::describe::Setting;
use kit::engine::{Given, Slide};
use kit::{BLOCK, SampleRate, Which, Wide};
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

/// How many samples a slide to a step takes, in whole blocks. A third of a millisecond or more of it goes to starting and
/// ending gently, half of it at each end. Without that, a pan from side to side leaves too much of a tick at 96,000.
fn with_soft_ends(rate: SampleRate) -> usize {
    (Slide::<1>::long(rate) + rate.samples(1.0 / 3.0)).next_multiple_of(BLOCK)
}

/// How many blocks have to be known: the next one, and those that a slide to a step in the last of them goes through.
pub(crate) fn blocks_ahead(rate: SampleRate) -> usize {
    with_soft_ends(rate) / BLOCK + 1
}

/// One setting of one node.
pub(crate) struct Moving {
    pub of: &'static Setting,
    set: Set,
    movers: Vec<Mover>,
    /// What sets it, and how far the slow cables move it, at the end of the last block.
    was: (f32, f32),
    /// Everything together, as the node gets it.
    slide: Slide<1>,
    /// What a switch is at the end of the last block and of this one. Its fade is in `slide`.
    whole: (f32, f32),
    /// The sample a switch or a choice changes on.
    step: usize,
    every: Option<Box<[Wide<1>; BLOCK]>>,
    /// From what to what a curve steps in the next block and in each after it, as far as a slide is long.
    steps: Box<[Option<(f32, f32)>]>,
    /// How many samples a slide takes, first without and then with its soft ends. And how many there have been since the
    /// last step or the start.
    long: usize,
    all: usize,
    since: usize,
    /// How far it has gone towards the next step, from 0 to 1.
    gone: f32,
    /// What went into this block, for voices that move it further.
    pub went: Went,
}

/// What a setting is made of in one block, before any voice of a Notes box moves it. Each from its start to its end.
pub(crate) struct Went {
    pub set: (f32, f32),
    /// How far slow cables move it.
    pub by: (f32, f32),
    pub coming: Option<Coming>,
    /// How far all of its cables move it at each sample, if one of them is fast.
    pub every: Option<Box<[f32; BLOCK]>>,
}

/// A step that's on its way, and how far towards it this block begins and ends, from 0 to 1.
#[derive(Clone, Copy)]
pub(crate) struct Coming {
    from: f32,
    to: f32,
    pub was: f32,
    pub part: f32,
}

impl Coming {
    /// How far it is from one to the other as the node gets it, with everything that moves it added to both.
    pub fn far<const V: usize>(&self, of: &Setting, by: Wide<V>) -> Wide<V> {
        let [from, to] = [self.from, self.to].map(|x| of.gets(of.moved(x, by)));
        to - from
    }
}

impl Moving {
    pub fn new(of: &'static Setting, set: Set, movers: Vec<Mover>, rate: SampleRate) -> Self {
        let still = if let Set::Still(x) = set { x } else { 0.0 };
        let fast = movers.iter().any(|m| m.fast);
        let mut slide = Slide::new(of, rate);
        slide.begin(Which::ALL, Wide([still]));
        slide.next(Wide([still]), Wide::ZERO);
        Moving {
            of,
            set,
            movers,
            was: (still, 0.0),
            slide,
            whole: (still, still),
            step: 0,
            every: fast.then(|| Box::new([Wide::ZERO; BLOCK])),
            steps: vec![None; blocks_ahead(rate)].into(),
            long: Slide::<1>::long(rate),
            all: with_soft_ends(rate),
            since: 0,
            gone: 0.0,
            went: Went {
                set: (still, still),
                by: (0.0, 0.0),
                coming: None,
                every: fast.then(|| Box::new([0.0; BLOCK])),
            },
        }
    }

    /// Whether anything can change it.
    pub fn moves(&self) -> bool {
        !self.movers.is_empty() || matches!(self.set, Set::Curve(_))
    }

    /// What it's set to at the end of the block, in its own unit.
    pub fn end(&self) -> f32 {
        if self.of.fades() {
            self.whole.1
        } else {
            self.slide.to().0[0]
        }
    }

    /// The same at its start, for a number that slides.
    pub fn start(&self) -> f32 {
        self.slide.from().0[0]
    }

    /// The most it can ever be.
    pub fn most(&self) -> f32 {
        match &self.set {
            _ if !self.movers.is_empty() => self.of.highest,
            Set::Still(x) => *x,
            Set::Curve(curve) => (curve.points.iter()).fold(self.of.lowest, |m, p| m.max(p.value)),
            Set::Sample(_) => 0.0,
        }
    }

    /// Works it out for the next block. `places` has that block, and then those after it, as far as a slide is long.
    pub fn next(&mut self, places: &[Place], time: &TimeMap, rate: f64, outs: &[Out]) {
        if !self.moves() {
            return; // it never moves
        }
        let Some(place) = places.first() else {
            return;
        };
        let slow = self.movers.iter().filter(|m| !m.fast);
        let by = slow.map(|m| m.amount * outs[m.from].end(m.wait).0[0]).sum();
        if let Some(start) = place.starts {
            // It begins at its value, and doesn't slide there.
            if let Set::Curve(curve) = &self.set {
                self.was.0 = value(self.of, curve, Ticks(start.0 + 1), start.0 as f64);
            }
            self.was.1 = by;
            self.slide.begin(Which::ALL, self.moved(self.was.0, by));
        }
        let from = self.was.0;
        if !self.of.slides() {
            self.change(place, time, rate);
        }
        let coming = if self.of.slides() || self.of.fades() {
            self.look_ahead(places)
        } else {
            None
        };
        let was = self.was;
        let set = match (&self.set, place.stretches().last()) {
            (Set::Curve(curve), Some(s)) => value(self.of, curve, s.ticks.1, s.last),
            _ => was.0,
        };
        self.was = (set, by);
        self.whole = (from, set);
        (self.went.set, self.went.by, self.went.coming) = ((was.0, set), (was.1, by), coming);
        let Some(every) = &mut self.every else {
            let coming = coming.map_or(Wide::ZERO, |c| c.far(self.of, Wide([by])) * c.part);
            self.slide.next(self.moved(set, by), coming);
            return;
        };
        let mut moved = Wide::<BLOCK>(from_fn(|i| part_way(was.1, by, i)));
        for m in self.movers.iter().filter(|m| m.fast) {
            moved += Wide(outs[m.from].every(m.wait).map(|x| x.0[0])) * m.amount;
        }
        if let Some(every) = &mut self.went.every {
            **every = moved.0;
        }
        let set = Wide::<BLOCK>(from_fn(|i| part_way(was.0, set, i)));
        **every = self.of.moved(set, moved).0.map(|x| Wide([x]));
        // What moves it changes how far the step is, so that's worked out at every sample too.
        let far = coming.map(|c| (c.far(self.of, moved), c.was, c.part));
        self.slide.next_every(every, |i| match &far {
            Some((far, was, part)) => Wide([far.0[i] * part_way(*was, *part, i)]),
            None => Wide::ZERO,
        });
    }

    fn moved(&self, set: f32, by: f32) -> Wide<1> {
        self.of.moved(set, Wide([by]))
    }

    /// How far it goes in this block towards the next step in the curve, so as to be there by the block that falls in.
    fn look_ahead(&mut self, places: &[Place]) -> Option<Coming> {
        let Set::Curve(curve) = &self.set else {
            return None;
        };
        if places[0].starts.is_some() {
            (self.since, self.gone) = (0, 0.0);
            for (step, place) in self.steps.iter_mut().zip(places) {
                *step = step_in(self.of, curve, place);
            }
        } else if let (Some(last), Some(place)) = (self.steps.last_mut(), places.last()) {
            // The rest were found in the blocks before.
            *last = step_in(self.of, curve, place);
        }
        if let Some(Some((from, to))) = self.steps.first() {
            // A line can still be on its way to where the loop goes round.
            self.was.0 = if self.was.0 == *from {
                *to
            } else {
                self.was.0 + to - from
            };
            (self.since, self.gone) = (0, 0.0);
        }
        let was = self.gone;
        let mut coming = None;
        let steps = self.steps.iter().enumerate().skip(1);
        if let Some((blocks, (from, to))) = steps.filter_map(|(i, s)| Some((i, (*s)?))).next() {
            // It takes 5 ms and its soft ends, or what there is since the step before.
            let room = self.since + blocks * BLOCK;
            let (long, all) = (self.long.min(room), self.all.min(room));
            let left = match (blocks - 1) * BLOCK {
                0 => 0.0,
                left => left as f32 - (all - long) as f32 / 2.0,
            };
            let part = (1.0 - left / long as f32).max(0.0);
            coming = Some(Coming {
                from,
                to,
                was,
                part,
            });
        }
        self.gone = coming.as_ref().map_or(0.0, |coming| coming.part);
        self.since += BLOCK;
        self.steps.rotate_left(1);
        coming
    }

    /// For a switch or a choice: where in the block it changes.
    fn change(&mut self, place: &Place, time: &TimeMap, rate: f64) {
        let Set::Curve(curve) = &self.set else {
            return;
        };
        let mut now = self.was.0;
        self.step = 0;
        let mut change = |to, step| {
            if to != now {
                (now, self.step) = (to, step);
            }
        };
        for s in place.stretches() {
            if s.jumped_from.is_some() {
                let start = s.ticks.0;
                change(value(self.of, curve, start, start.0 as f64), s.first);
            }
            for (_, p) in points_in(curve, s.ticks) {
                change(p.value, s.sample_of(p.at, time, rate));
            }
        }
    }

    pub fn given(&self) -> Given<'_, 1> {
        let slid = (self.slide.from(), self.slide.to());
        let fades = self.of.fades();
        let (from, to) = if fades {
            (Wide([self.whole.0]), Wide([self.whole.1]))
        } else {
            slid
        };
        Given {
            step: self.step,
            fade: fades.then_some(slid),
            every: self.every.as_deref(),
            sample: match &self.set {
                Set::Sample(sample) => sample.as_deref(),
                _ => None,
            },
            ..Given::moving(from, to)
        }
    }
}

/// The curve's points from one tick to before another, and which they are.
fn points_in(curve: &Curve, (start, end): (Ticks, Ticks)) -> impl Iterator<Item = (usize, &Point)> {
    let first = curve.points.partition_point(|p| p.at < start);
    let these = curve.points.iter().enumerate().skip(first);
    these.take_while(move |(_, p)| p.at < end)
}

/// From what to what a curve steps in a block, if it does. If it steps more than once, it's all of them together.
fn step_in(of: &Setting, curve: &Curve, place: &Place) -> Option<(f32, f32)> {
    let mut all: Option<(f32, f32)> = None;
    let mut add = |from: f32, to: f32| {
        if from != to {
            all = Some((all.map_or(from, |all| all.0), to));
        }
    };
    for s in place.stretches() {
        let (mut start, end) = s.ticks;
        if let Some(went_back_from) = s.jumped_from {
            let from = value(of, curve, went_back_from, went_back_from.0 as f64);
            add(from, value(of, curve, start, start.0 as f64));
        } else if let Some(starts) = place.starts {
            // It began with the value of a point right at the start, so that one isn't a step.
            start = start.max(Ticks(starts.0 + 1));
        }
        for (i, p) in points_in(curve, (start, end)) {
            // A line arrives at the next point, so only what held until now steps. A switch can only hold.
            let held = i.checked_sub(1).map(|i| curve.points[i]);
            if let Some(held) = held.filter(|held| held.then == Then::Hold || of.fades()) {
                add(held.value, p.value);
            }
        }
    }
    all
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

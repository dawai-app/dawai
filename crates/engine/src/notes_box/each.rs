//! What a setting is in each voice.
use super::{Around, Shared, V};
use crate::out::Out;
use crate::place::Place;
use crate::settings::{Mover, Moving};
use kit::describe::Setting;
use kit::engine::{Given, Slide};
use kit::{BLOCK, SampleRate, Which, Wide};

/// A setting that something in the box moves, so it's somewhere else in every voice.
pub(super) struct Each {
    slide: Slide<V>,
    /// How far the slow cables in the box moved it by the end of the last block.
    by: Wide<V>,
    /// Where it begins this block.
    from: Wide<V>,
    every: Option<Box<[Wide<V>; BLOCK]>>,
}

/// Part of the way along a line, for each voice.
fn along((from, to): (f32, f32), part: Wide<V>) -> Wide<V> {
    part * (to - from) + from
}

impl Shared {
    pub fn new(moving: Moving, movers: Vec<Mover>) -> Self {
        let every = moving.went.every.is_some();
        Shared {
            moving,
            movers,
            jumps: false,
            every: every.then(|| Box::new([Wide::ZERO; BLOCK])),
        }
    }

    /// Another plan takes over, in which it's like `next`, as [`Moving::go_on_as`] has it.
    pub fn go_on_as(&mut self, next: &mut Shared) {
        self.moving.go_on_as(&mut next.moving);
        std::mem::swap(&mut self.every, &mut next.every);
        for (mover, next) in self.movers.iter_mut().zip(&next.movers) {
            if mover.amount != next.amount {
                mover.amount = next.amount;
                self.moving.jumps();
                self.jumps = true;
            }
        }
    }

    /// Works out what's the same for every voice in the next block.
    pub fn next(&mut self, places: &[Place], around: &Around) {
        let Around {
            time, rate, before, ..
        } = *around;
        self.moving.next(places, time, rate.0 as f64, before);
        if let (Some(every), Some(one)) = (&mut self.every, self.moving.given().every) {
            for (every, one) in every.iter_mut().zip(one) {
                *every = Wide::all(one.0[0]);
            }
        }
    }

    /// What a node is given when nothing in the box moves it. `into` is how far into the engine's block each voice's own
    /// begins, from 0 to 1.
    pub fn given(&self, starts: Which<V>, into: Wide<V>) -> Given<'_, V> {
        let one = self.moving.given();
        let line = |from: Wide<1>, to: Wide<1>| {
            let (from, to) = (from.0[0], to.0[0]);
            // A note that begins partway through the block begins with the value that's there.
            (
                starts.pick(along((from, to), into), from),
                Wide::<V>::all(to),
            )
        };
        let (from, to) = line(one.from, one.to);
        Given {
            from,
            to,
            fade: one.fade.map(|(from, to)| line(from, to)),
            step: 0,
            every: self.every.as_deref(),
            sample: one.sample,
        }
    }

    /// Room for where it is in each voice, if something in the box moves it.
    pub(super) fn each(&self, rate: SampleRate) -> Option<Each> {
        let fast = self.every.is_some() || self.movers.iter().any(|m| m.fast);
        (!self.movers.is_empty()).then(|| Each {
            slide: Slide::new(self.moving.of, rate),
            by: Wide::ZERO,
            from: Wide::ZERO,
            every: fast.then(|| Box::new([Wide::ZERO; BLOCK])),
        })
    }
}

impl Each {
    /// Works it out for the next block. `inside` is what the nodes before it in the box gave.
    pub fn next(&mut self, shared: &Shared, starts: Which<V>, into: Wide<V>, inside: &[Out<V>]) {
        let (of, went): (&Setting, _) = (shared.moving.of, &shared.moving.went);
        let mut now = Wide::ZERO;
        for m in shared.movers.iter().filter(|m| !m.fast) {
            now += inside[m.from].end(m.wait) * m.much();
        }
        // A slow control is taken to have been where it is when the note began.
        let was = if shared.jumps { Which::ALL } else { starts }.pick(now, self.by);
        self.by = now;
        if let Some(sample) = went.turned {
            let outside = went.every.as_ref().map_or(went.by.0, |every| every[0]);
            let mut by = was + outside;
            for m in shared.movers.iter().filter(|m| m.fast) {
                by += inside[m.from].at(m.wait, 0) * m.much();
            }
            let to = of.moved(Wide::all(went.set.0), by);
            self.slide.turn(Which::ALL, sample, to, went.long);
        }
        if starts.any() {
            let by = along(went.by, into) + was;
            self.slide
                .begin(starts, of.moved(along(went.set, into), by));
        }
        let Some(every) = &mut self.every else {
            let by = now + went.by.1;
            let coming = went.coming.map(|c| c.far(of, by) * c.part);
            let to = of.moved(went.set.1, by);
            self.slide.next(to, coming.unwrap_or(Wide::ZERO));
            self.from = self.slide.from();
            if let (true, Some(c)) = (starts.any(), &went.coming) {
                let far = c.far(of, along(went.by, into) + was);
                let gone = far * along((c.was, c.part), into);
                self.from = starts.pick(self.from + gone, self.from);
            }
            return;
        };
        let mut coming = [Wide::ZERO; BLOCK];
        for (i, x) in every.iter_mut().enumerate() {
            let part = (i + 1) as f32 / BLOCK as f32;
            let place = starts.pick(into + (1.0 - into) * part, part);
            let outside = match &went.every {
                Some(every) => Wide::all(every[i]),
                None => along(went.by, place),
            };
            let mut by = outside + was + (now - was) * part;
            for m in shared.movers.iter().filter(|m| m.fast) {
                by += inside[m.from].at(m.wait, i) * m.much();
            }
            *x = of.moved(along(went.set, place), by);
            if let Some(c) = &went.coming {
                coming[i] = c.far(of, by) * along((c.was, c.part), place);
            }
        }
        self.slide.next_every(every, |i| coming[i]);
        self.from = self.slide.from();
    }

    pub fn given(&self) -> Given<'_, V> {
        Given {
            every: self.every.as_deref(),
            ..Given::moving(self.from, self.slide.to())
        }
    }
}

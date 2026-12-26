//! Another plan takes over while the song plays. What's in both goes on with everything it has. Its place, its cables and
//! its order are new from the block that has the moment in it, and what sets it changes on the exact sample, for each node
//! once it has got there: one that's late gets there later.
use super::{Before, Player, shut_failed};
use crate::joined::Turned;
use crate::place::Coming;
use crate::ready::{Does, Playing, Ready};
use crate::remote::{Knob, Move, Swap};
use crate::score::{Scores, latest};
use kit::{BLOCK, Stereo};

impl Player {
    /// Someone turns a knob. That counts for the plan it's meant for, whether that one plays or waits.
    pub(super) fn turn(&mut self, knob: &Knob) {
        if knob.plan != self.number {
            let mut waiting = self.waiting.iter_mut();
            if let Some(swap) = waiting.find(|swap| swap.number == knob.plan) {
                hold(&mut swap.ready, knob, self.played);
            }
            return;
        }
        // If this plan hasn't set it yet, it's still held once it does.
        let was = self.ready.nodes.get(knob.node).and_then(|node| node.was);
        if let (Some(before), Some(was)) = (&mut self.before, was)
            && let Some(node) = before.swap.ready.nodes.get_mut(was)
            && let Some(setting) = node.setting(knob.inside, knob.setting)
        {
            setting.hold(knob.value, self.played);
        }
        hold(&mut self.ready, knob, self.played);
    }

    /// The next plan, if it's time for it. That's some 6 ms before its moment: as far as settings look ahead, so that what slides
    /// or fades is over by then. The one before has to be over everywhere.
    pub(super) fn next_plan(&mut self) -> Option<Box<Swap>> {
        let next = self.waiting.front().filter(|_| self.before.is_none())?;
        let ahead = self.places.first().map_or(1, |places| places.len()) * BLOCK;
        let now = next.at.is_none_or(|at| at < self.played + ahead as i64);
        if now { self.waiting.pop_front() } else { None }
    }

    /// Takes in every move of the tempo whose sample comes soon, as with a plan. Says from which sample on the song goes by
    /// another tempo.
    pub(super) fn follow(&mut self) -> Option<i64> {
        let ahead = self.places.first().map_or(1, |places| places.len()) * BLOCK;
        let soon = self.played + ahead as i64;
        let mut first = None;
        while self.way.has_room() {
            let (number, played) = (self.number, self.played);
            let is_now = |next: &Move| next.after <= number && next.course.began() < soon;
            let Some(next) = self.line.moves.peek().ok().filter(|next| is_now(next)) else {
                break;
            };
            let course = next.course;
            let _ = self.line.moves.pop();
            // If the next one should have begun as well, only that one counts.
            let is_past = |next: &Move| next.after <= number && next.course.began() <= played;
            if self.line.moves.peek().is_ok_and(is_past) {
                continue;
            }
            first = first.or(self.way.follow(&course, played));
        }
        first
    }

    /// From this sample on the song goes by another tempo, so what's ahead is at another time.
    pub(super) fn has_other_tempo(&mut self, at: i64) {
        for (late, places) in self.ready.latenesses.iter().zip(&mut self.places) {
            for (i, place) in places.iter_mut().enumerate() {
                let ahead = self.played - *late as i64 + (i * BLOCK) as i64;
                // Where it stands still, it goes on doing so.
                if ahead + BLOCK as i64 > at
                    && let Some(moved) = self.way.block_until(ahead)
                {
                    *place = moved;
                }
            }
        }
        for node in &mut self.ready.nodes {
            node.settings.iter_mut().for_each(|s| s.look_again());
            if let Does::Holds(notes) = &mut node.does {
                notes.look_again();
            }
        }
        self.ready.chokes.iter_mut().for_each(|c| c.look_again());
    }

    /// Another plan takes over somewhere in the block that comes next, or soon after it. Until then the one before is heard.
    pub(super) fn take_over(&mut self, mut swap: Box<Swap>) {
        let mut at = swap.at.map_or(self.played, |at| at.max(self.played));
        if swap.timing.begins {
            at = at.max(self.way.may_begin());
            self.rests.begins_again();
            self.stands_at = None;
        }
        self.stands_at = swap.timing.stands_at.or(self.stands_at);
        at = self.way.may_turn(at);
        // If it comes late, this is where notes that have gone by since then are still played from.
        let longest = latest(self.ready.rate as f64) + self.ready.late as i64;
        let oldest = at - longest;
        let asked = swap.at.unwrap_or(at).max(oldest);
        let other_course = self.way.turn(at, asked, oldest, &mut swap.timing);
        std::mem::swap(&mut self.ready, &mut swap.ready);
        std::mem::swap(&mut self.spare, &mut swap.spare);
        std::mem::swap(&mut self.eight, &mut swap.eight);
        std::mem::swap(&mut self.places, &mut swap.places);
        self.number = swap.number;
        let mut tick = self.way.begins().unwrap_or_default();
        if let Some(at) = self.stands_at {
            tick.running += tick.song.0 - at.0;
            tick.song = at;
        }
        let skips = self.skips();
        let (now, was) = (&mut self.ready, &mut swap.ready);
        let coming = Coming {
            at,
            played: self.played,
            tick,
            skips,
            late: &now.latenesses,
        };
        for node in &mut now.nodes {
            let Some(old) = node.was.map(|i| &mut was.nodes[i]) else {
                node.begin_afresh();
                continue;
            };
            // One that runs later or earlier gets to what's ahead at another time too.
            let moves = now.latenesses[node.place] != was.latenesses[old.place];
            node.go_on_as(old, other_course || moves);
            node.sees(old, &coming);
            // Right after what a box gives come the controls that leave it.
            let outs = now.outs[node.out..].iter_mut();
            let outs = outs.zip(&mut was.outs[old.out..]);
            for (out, old) in outs.take(1 + node.leaving()) {
                out.go_on_from(old);
            }
        }
        // One that had failed stays off, and the new plan doesn't know that.
        shut_failed(&mut now.nodes);
        now.chokes.iter_mut().for_each(|c| c.begin_afresh());
        carry_gates(now, was, (at, self.played));

        let time = &self.way.times();
        for (late, places) in now.latenesses.iter().zip(&mut self.places) {
            // Where it stood still already, it goes on doing so.
            let same = was.latenesses.iter().position(|was| was == late);
            let old = &swap.places[same.unwrap_or(0)];
            for (i, place) in places.iter_mut().enumerate() {
                let ahead = self.played - *late as i64 + (i * BLOCK) as i64;
                *place = self.way.block_until(ahead).unwrap_or_else(|| {
                    let last = || old[old.len() - 1].standing();
                    old.get(i + 1).copied().unwrap_or_else(last)
                });
            }
        }
        if let Some(tick) = self.stands_at {
            let all = self.places.iter_mut().flat_map(|places| places.iter_mut());
            all.for_each(|place| place.stand_at(tick));
        }
        for node in &mut now.nodes {
            let (Some(newest), Some(i)) = (&mut node.newest, node.was) else {
                continue;
            };
            let old = &was.nodes[i];
            let late = now.latenesses[node.place] as i64;
            let by = late - was.latenesses[old.place] as i64;
            if by != 0 {
                let scores = Scores {
                    was: Some(&was.scores[old.track]),
                    before: None,
                    now: &now.scores[node.track],
                    afresh: false,
                };
                let block = |before: i64| {
                    let ahead = self.played - late - before;
                    self.way.block_until(ahead)
                };
                newest.moves(by, scores, block, time, now.rate as f64);
            }
        }
        // The other end is told, if it still listens.
        let _ = self.line.landed.push((swap.number, at));
        self.before = Some(Before { swap, at });
        self.tries_wait_for(at);
    }

    /// Whether a curve can have a step in what the song leaves out as the plan takes over, also if somebody went elsewhere while it
    /// stood still.
    fn skips(&self) -> bool {
        self.way.skips() || self.stands_at.is_some()
    }

    /// Where every lateness is in the next block, when no other plan takes over in it.
    pub(super) fn go_on(&mut self) {
        for (late, places) in self.ready.latenesses.iter().zip(&mut self.places) {
            // Only the last is new. The others move up.
            let last = places.len() - 1;
            let before = places[last];
            places.rotate_left(1);
            let ahead = self.played - *late as i64 + (last * BLOCK) as i64;
            let next = self.way.block_until(ahead);
            places[last] = next.unwrap_or_else(|| before.standing());
            if let Some(tick) = self.stands_at {
                places[last].stand_at(tick);
            }
        }
    }

    /// The nodes that have the moment in their next block are set by the new plan from there on.
    pub(super) fn set_by_plan(&mut self) {
        let Some(before) = &mut self.before else {
            return;
        };
        let (late, played, at) = (&self.ready.latenesses, self.played, before.at);
        let turns = |place: usize| {
            let starts = played - late[place] as i64;
            (starts..starts + BLOCK as i64).contains(&at)
        };
        if !(0..late.len()).any(turns) {
            return;
        }
        let skips = self.way.skips() || self.stands_at.is_some();
        for node in self.ready.nodes.iter_mut().filter(|node| !node.leaves) {
            if let Some(was) = node.was {
                node.turn(&mut before.swap.ready.nodes[was], turns, played, skips);
            }
        }
    }

    /// Hands back the plan before, once everything has passed the moment.
    pub(super) fn let_go(&mut self) {
        let late = self.ready.latenesses.last().copied().unwrap_or(0) as i64;
        let passed = self.played - late;
        // A late plan asks what was played a little before that.
        self.way
            .forget(passed - latest(self.ready.rate as f64) - BLOCK as i64);
        let Some(Before { mut swap, at }) = self.before.take_if(|before| before.at < passed) else {
            return;
        };
        if let Some(map) = self.way.over() {
            swap.timing.map = Some(map);
        }
        // It mustn't be freed here. Without room it waits for the next block.
        if let Err(rtrb::PushError::Full(swap)) = self.line.back.push(swap) {
            self.before = Some(Before { swap, at });
            return;
        }
        self.ready.nodes.iter_mut().for_each(|node| node.was = None);
    }
}

/// How open every cable is, and how long it waits, goes on from where it was.
/// The new plan's moment is on sample `at`.
///
/// **If the plan says which cables are shut,** a new one begins like that, with no fade, and one that goes on is there by the
/// moment. One that goes elsewhere with its id is new there. If the plan says nothing, a new one is open and the others stay
/// as they are, by their ids.
fn carry_gates(now: &mut Ready, was: &Ready, (at, played): (i64, i64)) {
    let (asked, left) = now.gates.split_at_mut(now.asked);
    let (had, left_had) = now.had.split_at(now.asked);
    let of = |had: &Option<usize>| had.map(|had| &was.gates[had].1);
    if now.says_shut {
        for ((_, gate), had) in asked.iter_mut().zip(had) {
            match of(had) {
                Some(was) => gate.goes_on_from(was, at, played),
                None => gate.begin(),
            }
        }
    } else {
        // Both are in the order of their ids.
        let mut old = was.gates[..was.asked].iter().peekable();
        for (id, gate) in asked {
            while old.next_if(|(old, _)| *old < *id).is_some() {}
            match old.peek() {
                Some((same, was)) if *same == *id => gate.is_now(was),
                _ => gate.begin(),
            }
        }
    }
    for ((_, gate), had) in left.iter_mut().zip(left_had) {
        match of(had) {
            Some(was) => gate.is_left_of(was),
            None => gate.begin(),
        }
    }
    for &(fade, from, wait) in &now.tails {
        let mut last = [Stereo::SILENCE; BLOCK];
        was.outs[was.nodes[from].out].add_to(&mut last, wait);
        now.fades[fade].tail = Some(last[BLOCK - 1]);
    }
    for fade in &mut now.fades {
        if let Some(old) = was.fades.iter().find(|old| old.serial == fade.serial) {
            fade.tail = fade.tail.and(old.tail).or(fade.tail);
            if fade.gate.go_on_from(&old.gate) {
                continue;
            }
        }
        // What nothing gives any more can't wait.
        if fade.tail.is_none() {
            fade.gate.is_there_by(at, played);
        }
    }
    for shift in &mut now.shifts {
        if let Some(old) = was.shifts.iter().find(|old| old.serial == shift.serial) {
            shift.go_on_from(old);
        }
    }
}

fn hold(ready: &mut Ready, knob: &Knob, played: i64) {
    let Some(node) = ready.nodes.get_mut(knob.node) else {
        return;
    };
    let Some(setting) = node.setting(knob.inside, knob.setting) else {
        return;
    };
    setting.hold(knob.value, played);
    let id = setting.of.id;
    if knob.inside.is_none() {
        let own = ready.chokes.iter_mut().filter(|c| c.of == knob.node);
        own.for_each(|chokes| chokes.hold(id, knob.value, played));
    }
}

impl Playing {
    /// It goes on from `old`, which gets what isn't needed any more, and what's only needed from the moment on. `again` is
    /// whether the song gets to what's ahead at another time than before.
    fn go_on_as(&mut self, old: &mut Playing, again: bool) {
        std::mem::swap(&mut self.does, &mut old.does);
        if let (Does::Holds(notes), Does::GoesOn(Some(parts))) = (&mut self.does, &mut old.does) {
            notes.go_on_as(parts, again);
        }
        std::mem::swap(&mut self.round, &mut old.round);
        std::mem::swap(&mut self.newest, &mut old.newest);
        std::mem::swap(&mut self.list, &mut old.list);
        std::mem::swap(&mut self.settings, &mut old.settings);
        for (setting, next) in self.settings.iter_mut().zip(&mut old.settings) {
            setting.go_on_as(next);
            if again {
                setting.look_again();
            }
        }
        // One that has failed stays off.
        (self.on, self.first) = (old.on, old.first);
        if let Some(behind) = &mut self.behind {
            let ms = self
                .time
                .and_then(|time| self.settings.get(time))
                .map_or(0.0, |time| time.end());
            let closes = |i: usize| self.back[i].turned == Turned::Closes;
            behind.go_on_from(old.behind.as_deref_mut(), ms, closes);
        }
        self.told = old.told;
    }

    /// `next` has what sets it from a moment that's still to come.
    fn sees(&mut self, next: &Playing, coming: &Coming) {
        if let Some(at) = coming.at(self.place) {
            for (setting, next) in self.settings.iter_mut().zip(&next.settings) {
                setting.sees(next, at, coming);
            }
        }
        if let (Does::Holds(notes), Does::GoesOn(Some(parts))) = (&mut self.does, &next.does) {
            notes.sees(parts, coming);
        }
    }

    /// `next` has what sets it from the moment on. `turns` are the places that have the moment in their next block,
    /// before which so many samples have been `played`. `skips` is as in [`Way::skips`](crate::place::Way::skips).
    fn turn(
        &mut self,
        next: &mut Playing,
        turns: impl Fn(usize) -> bool,
        played: i64,
        skips: bool,
    ) {
        if turns(self.place) {
            for (setting, next) in self.settings.iter_mut().zip(&mut next.settings) {
                setting.turn(next, played, skips);
            }
            std::mem::swap(&mut self.list, &mut next.list);
        }
        if let (Does::Holds(notes), Does::GoesOn(Some(parts))) = (&mut self.does, &mut next.does) {
            notes.turn(parts, turns, played, skips);
        }
    }

    /// It's new in a song that's playing already, or that stands still.
    pub(super) fn begin_afresh(&mut self) {
        self.settings.iter_mut().for_each(|s| s.begin_afresh());
        if let Does::Holds(notes) = &mut self.does {
            notes.begin_afresh();
        }
    }

    /// How many controls leave it.
    fn leaving(&self) -> usize {
        match &self.does {
            Does::Holds(notes) => notes.leaving(),
            _ => 0,
        }
    }
}

//! Plays what's ready, a block at a time. Nothing in here reserves or frees memory, or waits.
use crate::behind::Behind;
use crate::gate::Gates;
use crate::notes_box::{Around, V};
use crate::out::{Out, sides};
use crate::place::{Course, Place, Start, Way};
use crate::readings::wanted;
use crate::ready::{Does, Playing, Ready};
use crate::remote::{Ask, Failed, Line, Remote, Swap, WAITING, Why, connect};
use crate::round::is_sound;
use crate::score::Scores;
use crate::settings::blocks_ahead;
use crate::shift::Shift;
use crate::spare::Spare;
use crate::times::Lap;
use crate::wiring::Comes;
use kit::engine::mix;
use kit::{BLOCK, Came, Clock, Io, SampleRate, Sound, Stereo, Which};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use time::Ticks;

mod changes;
mod render;
mod rests;
pub(crate) mod tries;

pub use render::{Render, render};

/// Plays a plan from one place, and others after it.
pub struct Player {
    ready: Ready,
    /// Which plan that is.
    number: u64,
    /// The one before, until the last node has got to where this one took over.
    before: Option<Before>,
    /// Those that are still to come, in order.
    waiting: VecDeque<Box<Swap>>,
    way: Way,
    /// How fast what rings goes on while the song stands still.
    rests: rests::Rests,
    tries: tries::Tries,
    /// Where the song stands still, if that's elsewhere than where it stopped.
    stands_at: Option<Ticks>,
    /// How many samples have been played.
    played: i64,
    /// For how many of them, up to now, the final mix has been quiet.
    quiet: i64,
    /// For each lateness, where it is in the next block and in those after it, as far ahead as settings look.
    places: Vec<Box<[Place]>>,
    /// The last block, and how much of it has been handed over.
    sound: Sound<1>,
    handed: usize,
    /// Room for what a node is given, outside a box and in one.
    spare: Spare<1>,
    eight: Spare<V>,
    line: Line,
}

/// A plan that another one has taken over from.
struct Before {
    /// It holds the plan that was there before, and of the new one what isn't needed yet.
    swap: Box<Swap>,
    /// How many samples had been played.
    at: i64,
}

impl Player {
    /// Reserves what it needs, so make it away from the audio thread. The [`Remote`] is for speaking to it from there.
    pub fn new(ready: Ready, start: Start) -> Result<(Player, Remote), String> {
        Player::make(ready, start, false)
    }

    /// The same with the song standing still at `start`, as after a [`stop`](Remote::stop) that came before its first sample.
    /// Nothing of it is played until [`begin_again`](Remote::begin_again). It's for [`try_note`](Remote::try_note).
    pub fn standing(ready: Ready, start: Start) -> Result<(Player, Remote), String> {
        Player::make(ready, start, true)
    }

    fn make(mut ready: Ready, start: Start, stands: bool) -> Result<(Player, Remote), String> {
        let course = Course::new(start, &ready.time, ready.rate as f64)?;
        let (line, remote) = connect(&mut ready, start);
        // As they are before the first block, which moves them all up by one.
        let ahead = blocks_ahead(SampleRate(ready.rate as f32)) as i64;
        let mut way = Way::new(course, ready.time.clone());
        if stands {
            way.stop(0);
            // No block begins the song, so nothing else has them begin where automation is there.
            ready.nodes.iter_mut().for_each(|node| node.begin_afresh());
            ready.chokes.iter_mut().for_each(|c| c.begin_afresh());
        }
        let places = ready.latenesses.iter().map(|late| {
            let blocks = (-1..ahead - 1).map(|i| i * BLOCK as i64 - *late as i64);
            let mut before: Option<Place> = None;
            let place = |at| {
                // For a node that runs late the song can stand still from the middle of a block on.
                let until = way.block_until(at).filter(|_| stands);
                let place = match (until, before.filter(|_| stands)) {
                    (Some(place), _) => place.all_new(),
                    (None, Some(before)) => before.standing(),
                    (None, None) => course.block(at, &ready.time).all_new(),
                };
                before = Some(place);
                place
            };
            blocks.map(place).collect()
        });
        let places = places.collect();
        let player = Player {
            number: 0,
            before: None,
            waiting: VecDeque::with_capacity(WAITING),
            way,
            rests: rests::Rests::default(),
            tries: tries::Tries::new(),
            stands_at: None,
            played: 0,
            quiet: 0,
            places,
            sound: [Stereo::SILENCE; BLOCK],
            handed: BLOCK,
            spare: Spare::new(ready.most),
            eight: Spare::new(ready.most),
            ready,
            line,
        };
        Ok((player, remote))
    }

    /// How many samples later than written everything is heard, because of nodes that delay the sound.
    pub fn late(&self) -> usize {
        self.ready.late
    }

    /// The next part of the sound, left and right, as long as it's asked for.
    pub fn fill(&mut self, mut sound: &mut [[f32; 2]]) {
        while !sound.is_empty() {
            if self.handed == BLOCK {
                self.block();
                self.handed = 0;
            }
            let much = sound.len().min(BLOCK - self.handed);
            let (now, later) = sound.split_at_mut(much);
            for (to, from) in now.iter_mut().zip(&self.sound[self.handed..]) {
                *to = sides(*from);
            }
            self.handed += much;
            sound = later;
        }
        let waiting = BLOCK - self.handed + self.ready.late;
        self.line
            .at
            .say(self.way.next(self.played - waiting as i64));
        self.line.at.is_quiet_for(self.quiet);
    }

    /// Takes in everything that has been asked for.
    fn hear(&mut self) {
        let first = self.played == 0;
        while let Ok(ask) = self.line.asks.pop() {
            match ask {
                Ask::Shut(cable, shut, at) => {
                    let waiting = self.waiting.iter_mut().map(|swap| &mut swap.ready);
                    for ready in waiting.chain([&mut self.ready]) {
                        if let Some(gate) = ready.gate(cable) {
                            match at {
                                Some(at) => gate.shut_by(shut, at, self.played),
                                None => gate.shut(shut),
                            }
                        }
                    }
                }
                Ask::Stop(at) => {
                    // What settings already slide to is still played.
                    let ahead = self.places.first().map_or(1, |places| places.len());
                    let last = self.played + ((ahead - 1) * BLOCK) as i64;
                    self.way.stop(at.map_or(last, |at| at.max(last)));
                    // Only what's asked for after this makes the song begin again.
                    let waiting = self.waiting.iter_mut();
                    waiting.for_each(|swap| swap.timing.never_begins());
                }
                Ask::Turn(knob) => self.turn(&knob),
                Ask::Rests(beats) => self.rests.go(beats),
                Ask::Try(one) => self.hears_of_a_try(one),
                // The other end never has more on their way than there's room for.
                Ask::Change(swap) => self.waiting.push_back(swap),
            }
        }
        if first {
            // Nothing has been heard yet, so nothing fades.
            self.ready
                .gates
                .iter_mut()
                .for_each(|(_, gate)| gate.begin());
        }
    }

    fn block(&mut self) {
        self.hear();
        // Some were asked for before the next plan, and some after it.
        let before = self.follow();
        match self.next_plan() {
            Some(swap) => self.take_over(swap),
            None => self.go_on(),
        }
        let after = self.follow();
        if let Some(at) = before.into_iter().chain(after).min() {
            self.has_other_tempo(at);
        }
        self.rests.next(&mut self.places, self.ready.rate as f64);
        self.set_by_plan();
        self.does_tries();
        let Ready {
            rate,
            nodes,
            scores,
            played,
            outs,
            gates,
            fades,
            shifts,
            chokes,
            heard,
            levels,
            readings,
            times,
            ..
        } = &mut self.ready;
        let before = self.before.as_ref().map(|before| &before.swap);
        let time = &self.way.times();
        let now = self.played;
        gates.iter_mut().for_each(|(_, gate)| gate.next(now));
        fades.iter_mut().for_each(|fade| fade.gate.next(now));
        shifts.iter_mut().for_each(Shift::next);
        let gates = Gates {
            cables: gates,
            fades,
            shifts,
        };
        let rate = SampleRate(*rate as f32);
        for chokes in chokes.iter_mut() {
            chokes.next(&self.places[chokes.place], time, rate, outs);
        }
        let mut a_delay_failed = false;
        let mut lap = Lap::new(times, now);
        for node in nodes.iter_mut() {
            lap.next(node.track);
            let behind = node.behind.as_mut();
            let round = behind.map(|behind| comes_round(behind, &node.back, outs, gates));
            // Whatever it needs has run already, so that's all before it.
            let (given, rest) = outs.split_at_mut(node.out);
            let (out, leaving) = rest.split_at_mut(1);
            let out = &mut out[0];
            let places = &self.places[node.place];
            let first = Which([std::mem::take(&mut node.first)]);
            let scores = Scores {
                was: before.zip(node.was).map(|(swap, was)| {
                    let ready = &swap.ready;
                    &ready.scores[ready.nodes[was].track]
                }),
                before: before.and_then(|swap| {
                    let track = played.get(node.track).copied().flatten()?;
                    Some(&swap.ready.scores[track])
                }),
                now: &scores[node.track],
                afresh: before.is_some_and(|swap| swap.afresh.contains(&node.track)),
            };
            let mut io = io(&places[0], node.seed, rate);
            io.came = round.as_ref().map(|round| round.came);
            if let Some(newest) = &mut node.newest {
                newest.next(scores, &places[0], time, rate.0 as f64);
                newest.tell(&mut io, node.seed);
            }
            add_up(&mut io.sound, &node.sounds, given, gates);
            match &round {
                None => node.round.keep(&io.sound, first),
                Some(round) => {
                    add(&mut io.sound, &round.opened);
                    // While it's off or has failed, that's what it lets through.
                    let mut through = io.sound;
                    add(&mut through, &round.late);
                    node.round.keep(&through, first);
                }
            }
            if !node.on {
                node.round.go(&mut io);
                out.take(&io, first);
                // A box that's off has nothing left to ring.
                if node.leaves && !node.told && matches!(node.does, Does::Holds(_)) {
                    node.told = self.line.over.push(node.serial).is_ok();
                }
                continue;
            }
            for setting in &mut node.settings {
                setting.next(places, time, rate.0 as f64, given);
            }
            let runner = match &mut node.does {
                Does::Runs(runner) => runner,
                Does::Holds(notes) => {
                    let around = Around {
                        places: &self.places,
                        time,
                        rate,
                        gates,
                        before: given,
                        scores,
                        chokes,
                        readings,
                    };
                    let (sound, eight) = (&mut io.sound, &mut self.eight);
                    let (settings, serial) = (&node.settings, node.serial);
                    // There's room for every node to say it once.
                    let failed = |failed| {
                        let _ = self.line.failed.push((serial, failed));
                    };
                    notes.block(settings, &around, sound, leaving, eight, failed);
                    if let Some(reading) = wanted(readings, node.reads) {
                        reading.sees(Which::ALL, |i| settings[i].given());
                    }
                    out.take(&io, first);
                    // Before the moment it can still begin a note.
                    let over = node.leaves && before.is_none() && notes.is_silent();
                    if over && !node.told {
                        node.told = self.line.over.push(node.serial).is_ok();
                    }
                    continue;
                }
                // None that plays is like this.
                Does::GoesOn(_) => continue,
            };
            let mut trigger = [Stereo::SILENCE; BLOCK];
            if !node.triggers.is_empty() {
                add_up(&mut trigger, &node.triggers, given, gates);
                io.trigger = Some(&trigger);
            }
            let set = node.settings.iter().map(|setting| setting.given());
            // A mistake that stops a node's code reserves memory while it does, once. That beats stopping the music.
            let played = self.spare.with(set, &node.list, |set, rows| {
                catch_unwind(AssertUnwindSafe(|| runner.play(set, rows, &mut io)))
            });
            let why = match played {
                Err(_) => Some(Why::Stopped),
                Ok(()) if !is_sound(&io, out, Which::ALL) => Some(Why::NotSound),
                Ok(()) => None,
            };
            if let Some(why) = why {
                node.on = false;
                node.round.fade_from(out.last());
                node.round.go(&mut io);
                a_delay_failed |= node.time.is_some();
                let failed = Failed { node: node.id, why };
                let _ = self.line.failed.push((node.serial, failed));
            } else if let Some(reading) = wanted(readings, node.reads) {
                reading.hear(&io.shown, Which::ALL);
                reading.sees(Which::ALL, |i| node.settings[i].given());
            }
            out.take(&io, first);
        }
        lap.ends();
        if a_delay_failed {
            shut_failed(nodes);
        }
        self.sound = [Stereo::SILENCE; BLOCK];
        add_up(&mut self.sound, heard, outs, gates);
        self.quiet = match is_quiet(&self.sound) {
            true => self.quiet + BLOCK as i64,
            false => 0,
        };
        levels.iter().for_each(|level| level.hear(outs));
        for fade in fades.iter_mut().filter(|fade| !fade.told) {
            fade.told = fade.gate.is_there() && self.line.over.push(fade.serial).is_ok();
        }
        for shift in shifts.iter_mut().filter(|shift| !shift.told) {
            shift.told = shift.is_there() && self.line.over.push(shift.serial).is_ok();
        }
        self.played += BLOCK as i64;
        self.let_go();
    }
}

/// The most the final mix can have for nobody to hear it: -60 dB.
const QUIET: f32 = 0.001;

/// What isn't a number isn't quiet. In a loud block it's mostly the first sample that says so.
fn is_quiet(sound: &Sound<1>) -> bool {
    let mut all = sound.iter().flat_map(|sample| sides(*sample));
    all.all(|side| side.abs() < QUIET)
}

/// What comes round to a Delay in this block.
struct ComesRound<'a> {
    came: &'a Came<1>,
    /// All that came a block late.
    late: Sound<1>,
    /// What came by cables that have just opened a way round, and are read at once.
    opened: Sound<1>,
}

/// Apart from what every node does, because hardly any has this.
#[inline(never)]
fn comes_round<'a>(
    behind: &'a mut Behind,
    back: &[Comes],
    outs: &[Out],
    gates: Gates,
) -> ComesRound<'a> {
    let (mut late, mut opened) = ([Stereo::SILENCE; BLOCK], [Stereo::SILENCE; BLOCK]);
    for (i, comes) in back.iter().enumerate() {
        let (is_late, at_once) = behind.reads(i);
        if is_late {
            let mut sound = [Stereo::SILENCE; BLOCK];
            add_up(&mut sound, std::slice::from_ref(comes), outs, gates);
            behind.hear(i, &sound);
            add(&mut late, &sound);
        }
        if at_once {
            let now = Comes { extra: 0, ..*comes };
            add_up(&mut opened, &[now], outs, gates);
        }
    }
    ComesRound {
        came: behind.next(),
        late,
        opened,
    }
}

/// A Delay that has failed lets everything through, so nothing may lead from it back to it. Several can fail at once.
fn shut_failed(nodes: &mut [Playing]) {
    for i in 0..nodes.len() {
        if !nodes[i].on && nodes[i].time.is_some() {
            shut_round(nodes, nodes[i].out);
        }
    }
}

/// The Delay that gives this has failed and lets everything through, so nothing may lead from it back to it.
fn shut_round(nodes: &mut [Playing], out: usize) {
    let leads_back = |comes: &Comes| comes.leads_back && comes.from == out;
    for node in nodes {
        let all = [&mut node.sounds, &mut node.triggers, &mut node.back];
        let all = all.into_iter().flatten();
        all.for_each(|comes| comes.shut |= leads_back(comes));
        node.settings.iter_mut().for_each(|s| s.shut_round(out));
    }
}

pub(crate) fn add<const V: usize>(sound: &mut Sound<V>, more: &Sound<V>) {
    for (to, from) in sound.iter_mut().zip(more) {
        *to = *to + *from;
    }
}

pub(crate) fn add_up(sound: &mut Sound<1>, from: &[Comes], outs: &[Out], gates: Gates) {
    let add = |comes: &Comes, sound: &mut Sound<1>| match comes.shift {
        Some(shift) => gates.shifts[shift].add(&outs[comes.from], sound, comes.extra),
        None => outs[comes.from].add_to(sound, comes.wait + comes.extra),
    };
    for comes in from.iter().filter(|comes| !comes.shut) {
        let fade = comes.fade.map(|fade| &gates.fades[fade]);
        let gate = comes.gate.map(|gate| &gates.cables[gate].1);
        let ways = [gate, fade.map(|fade| &fade.gate)];
        let ways = ways.iter().flatten();
        if ways.clone().any(|gate| gate.is_shut()) {
            continue;
        }
        let tail = fade.and_then(|fade| fade.tail);
        if tail.is_none() && ways.clone().all(|gate| gate.is_open()) {
            add(comes, sound);
            continue;
        }
        let mut fading = [tail.unwrap_or(Stereo::SILENCE); BLOCK];
        if tail.is_none() {
            add(comes, &mut fading);
        }
        ways.for_each(|gate| gate.fade(&mut fading));
        for (sample, fading) in sound.iter_mut().zip(fading) {
            *sample = *sample + fading;
        }
    }
}

/// What a node is given, apart from its sound.
fn io<'a>(place: &Place, seed: u32, rate: SampleRate) -> Io<'a, 1> {
    let mut io = Io::quiet();
    io.jumped = place.jumped;
    let each = place.song_each();
    io.beats = (each * BLOCK as f64) as f32;
    io.song = Clock {
        beat: [place.beat],
        each,
    };
    io.age = io.song;
    io.pace = place.each;
    let sample = place.sample as u64;
    let here = mix(mix(seed, sample as u32), (sample >> 32) as u32);
    io.seed([seed], [here], rate);
    io
}

#[cfg(test)]
mod tests {
    use super::*;
    use kit::Wide;

    #[test]
    fn a_block_is_quiet_if_every_sample_is_under_60_db_on_both_sides() {
        let with = |left: f32, right: f32| {
            let mut sound: Sound<1> = [Stereo::SILENCE; BLOCK];
            sound[BLOCK - 1] = Stereo {
                left: Wide::all(left),
                right: Wide::all(right),
            };
            is_quiet(&sound)
        };
        assert!(with(0.0, 0.0) && with(0.000_9, -0.000_9));
        for loud in [0.001, -0.001, 1.0, f32::NAN, f32::INFINITY] {
            assert!(!with(loud, 0.0) && !with(0.0, loud), "{loud}");
        }
    }
}

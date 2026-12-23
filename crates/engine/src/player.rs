//! Plays what's ready, a block at a time. Nothing in here reserves or frees memory, or waits.
use crate::gate::Gates;
use crate::notes_box::{Around, V};
use crate::out::{Out, sides};
use crate::place::{Ahead, Both, Course, Place, Start, Way};
use crate::ready::{Does, Ready};
use crate::remote::{Ask, Failed, Line, Remote, Swap, WAITING, Why, connect};
use crate::round::is_sound;
use crate::score::Scores;
use crate::settings::blocks_ahead;
use crate::spare::Spare;
use crate::wiring::Comes;
use kit::engine::mix;
use kit::{BLOCK, Clock, Io, SampleRate, Sound, Stereo, Which};
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering;
use time::TimeMap;

mod changes;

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
    /// How many samples have been played.
    played: i64,
    /// For each lateness, where it is in the next block and in those after it, as far ahead as settings look.
    places: Vec<Ahead>,
    /// The last block, and how much of it has been handed over.
    sound: Sound<1>,
    handed: usize,
    /// How many samples have been played when the song stops.
    stops: i64,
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
    pub fn new(mut ready: Ready, start: Start) -> Result<(Player, Remote), String> {
        let course = Course::new(start, &ready.time, ready.rate as f64)?;
        let (line, remote) = connect(&mut ready, start);
        // As they are before the first block, which moves them all up by one.
        let many = blocks_ahead(SampleRate(ready.rate as f32));
        let places = ready.latenesses.iter().map(|late| {
            let mut ahead = Ahead::new(many);
            for (place, i) in ahead.iter_mut().zip(-1..) {
                let at = i * BLOCK as i64 - *late as i64;
                *place = course.block(at, &ready.time).all_new();
            }
            ahead
        });
        let places = places.collect();
        let player = Player {
            number: 0,
            before: None,
            waiting: VecDeque::with_capacity(WAITING),
            way: Way::new(course),
            played: 0,
            places,
            sound: [Stereo::SILENCE; BLOCK],
            handed: BLOCK,
            stops: i64::MAX,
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
        let time = times(&self.ready, &self.before);
        let next = self.way.tick(self.played - waiting as i64, time);
        self.line.at.store(next.0, Ordering::Relaxed);
    }

    /// Takes in everything that has been asked for.
    fn hear(&mut self) {
        let first = self.played == 0;
        while let Ok(ask) = self.line.asks.pop() {
            match ask {
                Ask::Shut(cable, shut) => {
                    let waiting = self.waiting.iter_mut().map(|swap| &mut swap.ready);
                    for ready in waiting.chain([&mut self.ready]) {
                        if let Ok(i) = ready.gates.binary_search_by_key(&cable, |(id, _)| *id) {
                            ready.gates[i].1.shut(shut);
                        }
                    }
                }
                Ask::Stop => {
                    // What settings already slide to is still played.
                    let ahead = self.places.first().map_or(1, |places| places.len());
                    let last = (ahead - 1) * BLOCK;
                    self.stops = self.stops.min(self.played + last as i64);
                }
                Ask::Turn(knob) => self.turn(&knob),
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
        match self.next_plan() {
            Some(swap) => self.take_over(swap),
            None => self.go_on(),
        }
        self.set_by_plan();
        let Ready {
            time,
            rate,
            nodes,
            scores,
            played,
            outs,
            gates,
            fades,
            chokes,
            heard,
            ..
        } = &mut self.ready;
        let before = self.before.as_ref().map(|before| &before.swap);
        let time = Both {
            was: before.map_or(&*time, |swap| &swap.ready.time),
            now: &*time,
        };
        gates.iter_mut().for_each(|(_, gate)| gate.next());
        fades.iter_mut().for_each(|fade| fade.gate.next());
        let gates = Gates {
            cables: gates,
            fades,
        };
        let rate = SampleRate(*rate as f32);
        for chokes in chokes.iter_mut() {
            chokes.next(&self.places[chokes.place], time, rate, outs);
        }
        for node in nodes.iter_mut() {
            // Whatever it needs has run already, so that's all before it.
            let (given, rest) = outs.split_at_mut(node.out);
            let (out, leaving) = rest.split_at_mut(1);
            let out = &mut out[0];
            let places = &self.places[node.place];
            let first = Which([std::mem::take(&mut node.first)]);
            // Only a box and what hears notes needs them.
            let (was, track) = (node.was, node.track);
            let scores = || Scores {
                was: before.zip(was).map(|(swap, was)| {
                    let ready = &swap.ready;
                    &ready.scores[ready.nodes[was].track]
                }),
                before: before.and_then(|swap| {
                    let track = played.get(track).copied().flatten()?;
                    Some(&swap.ready.scores[track])
                }),
                now: &scores[track],
                afresh: before.is_some_and(|swap| swap.afresh.contains(&track)),
            };
            let mut io = io(&places[0], node.seed, rate);
            if let Some(newest) = &mut node.newest {
                newest.next(scores(), &places[0], time, rate.0 as f64);
                newest.tell(&mut io, node.seed);
            }
            add_up(&mut io.sound, &node.sounds, given, gates);
            node.round.keep(&io.sound, first);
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
                        scores: scores(),
                        chokes,
                    };
                    let (sound, eight) = (&mut io.sound, &mut self.eight);
                    let settings = &node.settings;
                    // There's room for every node to say it once.
                    let failed = |failed| {
                        let _ = self.line.failed.push(failed);
                    };
                    notes.block(settings, &around, sound, leaving, eight, failed);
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
                let _ = self.line.failed.push(Failed { node: node.id, why });
            }
            out.take(&io, first);
        }
        self.sound = [Stereo::SILENCE; BLOCK];
        add_up(&mut self.sound, heard, outs, gates);
        for fade in fades.iter_mut().filter(|fade| !fade.told) {
            fade.told = fade.gate.is_there() && self.line.over.push(fade.serial).is_ok();
        }
        self.played += BLOCK as i64;
        self.let_go();
    }
}

/// The tempo maps of the plan before, if it still counts somewhere, and of the one that plays.
fn times<'a>(ready: &'a Ready, before: &'a Option<Before>) -> Both<&'a TimeMap> {
    let was = before.as_ref().map(|before| &before.swap.ready.time);
    Both {
        was: was.unwrap_or(&ready.time),
        now: &ready.time,
    }
}

pub(crate) fn add_up(sound: &mut Sound<1>, from: &[Comes], outs: &[Out], gates: Gates) {
    for comes in from {
        // Most cables have nothing that can shut them.
        if comes.gate.is_none() && comes.fade.is_none() {
            outs[comes.from].add_to(sound, comes.wait);
            continue;
        }
        let fade = comes.fade.map(|fade| &gates.fades[fade]);
        let gate = comes.gate.map(|gate| &gates.cables[gate].1);
        let ways = [gate, fade.map(|fade| &fade.gate)];
        let ways = ways.iter().flatten();
        if ways.clone().any(|gate| gate.is_shut()) {
            continue;
        }
        let tail = fade.and_then(|fade| fade.tail);
        if tail.is_none() && ways.clone().all(|gate| gate.is_open()) {
            outs[comes.from].add_to(sound, comes.wait);
            continue;
        }
        let mut fading = [tail.unwrap_or(Stereo::SILENCE); BLOCK];
        if tail.is_none() {
            outs[comes.from].add_to(&mut fading, comes.wait);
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
    let sample = place.sample as u64;
    let seed = mix(mix(seed, sample as u32), (sample >> 32) as u32);
    io.seed([seed], rate);
    io
}

/// Plays it from the start without waiting for a sound device, and hands over the sound in pieces. What nodes delay is
/// left off, so the first sample is where the song starts. It says which nodes failed on the way.
pub fn render(
    ready: Ready,
    start: Start,
    samples: usize,
    mut take: impl FnMut(&[[f32; 2]]),
) -> Result<Vec<Failed>, String> {
    let (mut player, mut remote) = Player::new(ready, start)?;
    let mut piece = [[0.0; 2]; 512];
    let mut early = player.late();
    while early > 0 {
        let much = early.min(piece.len());
        player.fill(&mut piece[..much]);
        early -= much;
    }
    let mut left = samples;
    while left > 0 {
        let much = left.min(piece.len());
        player.fill(&mut piece[..much]);
        take(&piece[..much]);
        left -= much;
    }
    Ok(std::iter::from_fn(|| remote.failed()).collect())
}

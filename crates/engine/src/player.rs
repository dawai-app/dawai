//! Plays what's ready, a block at a time. Nothing in here reserves or frees memory, or waits.
use crate::gate::Gates;
use crate::notes_box::{Around, V};
use crate::out::{Out, sides};
use crate::place::{Course, Place, Start};
use crate::ready::{Does, Ready};
use crate::remote::{Ask, Failed, Line, Remote, Why, connect};
use crate::round::is_sound;
use crate::settings::blocks_ahead;
use crate::spare::Spare;
use crate::wiring::Comes;
use kit::engine::mix;
use kit::{BLOCK, Clock, Io, SampleRate, Sound, Stereo, Which};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering;

/// Plays a plan from one place.
pub struct Player {
    ready: Ready,
    course: Course,
    /// How many samples have been played.
    played: i64,
    /// For each lateness, where it is in the next block and in those after it, as far ahead as settings look.
    places: Vec<Box<[Place]>>,
    /// How much of the last block has been handed over.
    handed: usize,
    /// How many samples have been played when the song stops.
    stops: i64,
    /// Room for what a node is given, outside a box and in one.
    spare: Spare<1>,
    eight: Spare<V>,
    line: Line,
}

impl Player {
    /// Reserves what it needs, so make it away from the audio thread. The [`Remote`] is for speaking to it from there.
    pub fn new(ready: Ready, start: Start) -> Result<(Player, Remote), String> {
        let cables = ready.gates.iter().map(|(id, _)| *id).collect();
        let (line, remote) = connect(cables, ready.count, start);
        let course = Course::new(start, &ready.time, ready.rate as f64)?;
        // As they are before the first block, which moves them all up by one.
        let ahead = blocks_ahead(SampleRate(ready.rate as f32)) as i64;
        let places = ready.latenesses.iter().map(|late| {
            let blocks = (-1..ahead - 1).map(|i| i * BLOCK as i64 - *late as i64);
            blocks.map(|at| course.block(at, &ready.time)).collect()
        });
        let places = places.collect();
        let player = Player {
            course,
            played: 0,
            places,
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
            if let Out::Sound { now: heard, .. } = &self.ready.outs[self.ready.heard] {
                for (to, from) in now.iter_mut().zip(&heard[self.handed..]) {
                    *to = sides(*from);
                }
            }
            self.handed += much;
            sound = later;
        }
        let waiting = BLOCK - self.handed + self.ready.late;
        let next = self
            .course
            .tick(self.played - waiting as i64, &self.ready.time);
        self.line.at.store(next.0, Ordering::Relaxed);
    }

    fn block(&mut self) {
        let Ready {
            time,
            rate,
            nodes,
            outs,
            latenesses,
            gates,
            fades,
            chokes,
            ..
        } = &mut self.ready;
        while let Ok(ask) = self.line.asks.pop() {
            match ask {
                Ask::Shut(cable, shut) => gates[cable].1.shut(shut),
                Ask::Stop => {
                    // What settings already slide to is still played.
                    let ahead = self.places.first().map_or(1, |places| places.len());
                    let last = (ahead - 1) * BLOCK;
                    self.stops = self.stops.min(self.played + last as i64);
                }
            }
        }
        for (_, gate) in gates.iter_mut() {
            if self.played == 0 {
                gate.begin();
            }
            gate.next();
        }
        fades.iter_mut().for_each(|fade| fade.gate.next());
        let gates = Gates {
            cables: gates,
            fades,
        };
        for (late, places) in latenesses.iter().zip(&mut self.places) {
            // Only the last is new. The others move up.
            let last = places.len() - 1;
            let before = places[last];
            places.rotate_left(1);
            let ahead = self.played - *late as i64 + (last * BLOCK) as i64;
            places[last] = if ahead >= self.stops {
                before.standing()
            } else {
                self.course.block(ahead, time)
            };
        }
        let (first, rate) = (Which([self.played == 0]), SampleRate(*rate as f32));
        for chokes in chokes.iter_mut() {
            chokes.next(&self.places[chokes.place], time, rate, outs);
        }
        for node in nodes.iter_mut() {
            // Whatever it needs has run already, so that's all before it.
            let (before, rest) = outs.split_at_mut(node.out);
            let (out, leaving) = rest.split_at_mut(1);
            let out = &mut out[0];
            let places = &self.places[node.place];
            let mut io = io(&places[0], node.seed, rate);
            if let Some(newest) = &mut node.newest {
                newest.next(&places[0], time, rate.0 as f64);
                newest.tell(&mut io, node.seed);
            }
            add_up(&mut io.sound, &node.sounds, before, gates);
            node.round.keep(&io.sound, first);
            if !node.on {
                node.round.go(&mut io);
                out.take(&io, first);
                continue;
            }
            for setting in &mut node.settings {
                setting.next(places, time, rate.0 as f64, before);
            }
            let runner = match &mut node.does {
                Does::Runs(runner) => runner,
                Does::Holds(notes) => {
                    let around = Around {
                        places: &self.places,
                        time,
                        rate,
                        gates,
                        before,
                        chokes,
                    };
                    let (sound, eight) = (&mut io.sound, &mut self.eight);
                    // There's room for every node to say it once.
                    notes.block(&node.settings, &around, sound, leaving, eight, |failed| {
                        let _ = self.line.failed.push(failed);
                    });
                    out.take(&io, first);
                    continue;
                }
            };
            let mut trigger = [Stereo::SILENCE; BLOCK];
            if !node.triggers.is_empty() {
                add_up(&mut trigger, &node.triggers, before, gates);
                io.trigger = Some(&trigger);
            }
            let given = node.settings.iter().map(|setting| setting.given());
            // A mistake that stops a node's code reserves memory while it does, once. That beats stopping the music.
            let played = self.spare.with(given, &node.list, |given, rows| {
                catch_unwind(AssertUnwindSafe(|| runner.play(given, rows, &mut io)))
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
        self.played += BLOCK as i64;
    }
}

pub(crate) fn add_up(sound: &mut Sound<1>, from: &[Comes], outs: &[Out], gates: Gates) {
    for comes in from {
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

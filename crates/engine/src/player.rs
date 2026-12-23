//! Plays what's ready, a block at a time. Nothing in here reserves or frees memory, or waits.
use crate::gate::Gate;
use crate::out::{Out, sides, stereo};
use crate::place::{Course, Place, Start};
use crate::plan::{CableId, EntryValue};
use crate::ready::{Comes, Ready, Round};
use crate::remote::{Ask, Failed, Line, Remote, Why, connect};
use crate::settings::blocks_ahead;
use kit::engine::{Cell, Given, Row, mix};
use kit::{BLOCK, Clock, Io, SampleRate, Sound, Stereo, Wide};
use std::array::from_fn;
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
    given: Vec<Given<'static, 1>>,
    cells: Vec<Cell<'static>>,
    rows: Vec<Row<'static>>,
    line: Line,
}

impl Player {
    /// Reserves what it needs, so make it away from the audio thread. The [`Remote`] is for speaking to it from there.
    pub fn new(ready: Ready, start: Start) -> Result<(Player, Remote), String> {
        let cables = ready.gates.iter().map(|(id, _)| *id).collect();
        let (line, remote) = connect(cables, ready.nodes.len(), start);
        let course = Course::new(start, &ready.time, ready.rate as f64)?;
        let [settings, cells, rows] = ready.most;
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
            given: Vec::with_capacity(settings),
            cells: Vec::with_capacity(cells),
            rows: Vec::with_capacity(rows),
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
            ..
        } = &mut self.ready;
        while let Ok(Ask { cable, shut }) = self.line.asks.pop() {
            gates[cable].1.shut(shut);
        }
        for (_, gate) in gates.iter_mut() {
            if self.played == 0 {
                gate.begin();
            }
            gate.next();
        }
        for (late, places) in latenesses.iter().zip(&mut self.places) {
            // Only the last is new. The others move up.
            places.rotate_left(1);
            let last = places.len() - 1;
            let ahead = self.played - *late as i64 + (last * BLOCK) as i64;
            places[last] = self.course.block(ahead, time);
        }
        for (at, node) in nodes.iter_mut().enumerate() {
            // Whatever it needs has run already, so that's all before it.
            let (before, rest) = outs.split_at_mut(at);
            let places = &self.places[node.place];
            let place = &places[0];
            let mut io = io(place, node.seed, SampleRate(*rate as f32));
            add_up(&mut io.sound, &node.sounds, before, gates);
            node.round.keep(&io.sound);
            if !node.on {
                node.round.go(&mut io);
                rest[0].take(&io, self.played == 0);
                continue;
            }
            let mut trigger = [Stereo::SILENCE; BLOCK];
            if !node.triggers.is_empty() {
                add_up(&mut trigger, &node.triggers, before, gates);
                io.trigger = Some(&trigger);
            }
            for setting in &mut node.settings {
                setting.next(places, time, *rate as f64, before);
            }

            let mut given = empty(std::mem::take(&mut self.given));
            let mut cells = empty(std::mem::take(&mut self.cells));
            let mut rows = empty(std::mem::take(&mut self.rows));
            given.extend(node.settings.iter().map(|setting| setting.given()));
            cells.extend(node.list.iter().flat_map(|e| &e.values).map(cell));
            let mut left = &cells[..];
            for entry in &node.list {
                let (values, more) = left.split_at(entry.values.len());
                rows.push(Row {
                    id: entry.id,
                    values,
                });
                left = more;
            }
            // A mistake that stops a node's code reserves memory while it does, once. That beats stopping the music.
            let played = catch_unwind(AssertUnwindSafe(|| {
                node.runner.play(&given, &rows, &mut io)
            }));
            if played.is_err() || !is_sound(&io, &rest[0]) {
                node.on = false;
                node.round.fade_from(rest[0].last());
                node.round.go(&mut io);
                let why = if played.is_err() {
                    Why::Stopped
                } else {
                    Why::NotSound
                };
                // There's room for every node to say it once.
                let _ = self.line.failed.push(Failed { node: node.id, why });
            }
            rest[0].take(&io, self.played == 0);
            self.rows = empty(rows);
            self.cells = empty(cells);
            self.given = empty(given);
        }
        self.played += BLOCK as i64;
    }
}

impl Round {
    /// Before every block, on or off, so that what's late is there when it's needed.
    fn keep(&mut self, sound: &Sound<1>) {
        if let Some((kept, _)) = &mut self.through {
            kept.push(&sound.map(sides));
        }
    }

    /// Fades out from the last sample the node gave.
    fn fade_from(&mut self, last: [f32; 2]) {
        // What would have gone round it at that same moment.
        let round = match &self.through {
            Some((kept, late)) => kept.ago(*late + 1, 0),
            None => [0.0; 2],
        };
        // If it was already far too loud, that isn't worth fading from.
        self.fading.from = from_fn(|side| (last[side] - round[side]).clamp(-1.0, 1.0));
        self.fading.left = self.fading.long;
    }

    /// What goes out instead of what the node would give.
    fn go(&mut self, io: &mut Io<1>) {
        (io.control, io.controls) = (Wide::ZERO, [Wide::ZERO; BLOCK]);
        for (i, sample) in io.sound.iter_mut().enumerate() {
            let mut sound = match &self.through {
                Some((kept, late)) => kept.ago(*late, i),
                None => [0.0; 2],
            };
            let fading = &mut self.fading;
            if fading.left > 0 {
                let part = fading.left as f32 / fading.long as f32;
                sound = from_fn(|side| sound[side] + fading.from[side] * part);
                fading.left -= 1;
            }
            *sample = stereo(sound);
        }
    }
}

/// Every number it gives is one, and none is over 120 dB: nothing means to be that loud, and added up it would soon be
/// endless.
fn is_sound(io: &Io<1>, out: &Out) -> bool {
    let fine = |x: f32| x.abs() <= 1e6; // no for what isn't a number, too
    match out {
        // Every sample is looked at whatever the first ones say, because that's quicker.
        Out::Sound { .. } => {
            (io.sound.iter()).fold(true, |all, x| all & fine(x.left.0[0]) & fine(x.right.0[0]))
        }
        Out::Control(_) => fine(io.control.0[0]),
        Out::FastControl { .. } => io.controls.iter().fold(true, |all, x| all & fine(x.0[0])),
    }
}

fn add_up(sound: &mut Sound<1>, from: &[Comes], outs: &[Out], gates: &[(CableId, Gate)]) {
    for &Comes { from, wait, gate } in from {
        match gate.map(|gate| &gates[gate].1) {
            Some(gate) if gate.is_shut() => {}
            Some(gate) if !gate.is_open() => {
                let mut fading = [Stereo::SILENCE; BLOCK];
                outs[from].add_to(&mut fading, wait);
                gate.fade(&mut fading);
                for (sample, fading) in sound.iter_mut().zip(fading) {
                    *sample = *sample + fading;
                }
            }
            _ => outs[from].add_to(sound, wait),
        }
    }
}

/// What a node is given, apart from its sound.
fn io<'a>(place: &Place, seed: u32, rate: SampleRate) -> Io<'a, 1> {
    let mut io = Io::quiet();
    io.jumped = place.jumped;
    io.beats = (place.each * BLOCK as f64) as f32;
    io.song = Clock {
        beat: [place.beat],
        each: place.each,
    };
    io.age = io.song;
    let sample = place.sample as u64;
    let seed = mix(mix(seed, sample as u32), (sample >> 32) as u32);
    io.seed([seed], rate);
    io
}

fn cell(value: &EntryValue) -> Cell<'_> {
    match value {
        EntryValue::Number(x) => Cell::Number(*x),
        EntryValue::Sample(sample) => Cell::Sample(sample.as_deref()),
        EntryValue::Text(text) => Cell::Text(text),
    }
}

/// The same memory, empty, to hold things that last for another time. Collecting what's empty into the same kind of
/// thing keeps its memory. The compiler doesn't promise that, so a test counts what's reserved while playing.
fn empty<A, B>(mut used: Vec<A>) -> Vec<B> {
    used.clear();
    used.into_iter().filter_map(|_| None).collect()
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

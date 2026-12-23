//! Plays what's ready, a block at a time. Nothing in here reserves or frees memory, or waits.
use crate::out::{Out, sides, stereo};
use crate::place::{Course, Place, Start};
use crate::plan::EntryValue;
use crate::ready::{Off, Ready};
use kit::engine::{Cell, Given, Row, mix};
use kit::{BLOCK, Clock, Io, SampleRate, Sound, Stereo};

/// Plays a plan from one place.
pub struct Player {
    ready: Ready,
    course: Course,
    /// How many samples have been played.
    played: i64,
    /// Where each lateness is in this block.
    places: Vec<Place>,
    /// How much of the last block has been handed over.
    handed: usize,
    given: Vec<Given<'static, 1>>,
    cells: Vec<Cell<'static>>,
    rows: Vec<Row<'static>>,
}

impl Player {
    /// Reserves what it needs, so make it away from the audio thread.
    pub fn new(ready: Ready, start: Start) -> Result<Player, String> {
        let course = Course::new(start, &ready.time, ready.rate as f64)?;
        let [settings, cells, rows] = ready.most;
        Ok(Player {
            course,
            played: 0,
            places: Vec::with_capacity(ready.latenesses.len()),
            handed: BLOCK,
            given: Vec::with_capacity(settings),
            cells: Vec::with_capacity(cells),
            rows: Vec::with_capacity(rows),
            ready,
        })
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
    }

    fn block(&mut self) {
        let Ready {
            time,
            rate,
            nodes,
            outs,
            latenesses,
            ..
        } = &mut self.ready;
        self.places.clear();
        for late in latenesses.iter() {
            let place = self.course.block(self.played - *late as i64, time);
            self.places.push(place);
        }
        for (at, node) in nodes.iter_mut().enumerate() {
            // Whatever it needs has run already, so that's all before it.
            let (before, rest) = outs.split_at_mut(at);
            let place = &self.places[node.place];
            let mut io = io(place, node.seed, SampleRate(*rate as f32));
            add_up(&mut io.sound, &node.sounds, before);
            if let Some(off) = &mut node.off {
                off.run(&mut io);
                rest[0].take(&io, self.played == 0);
                continue;
            }
            let mut trigger = [Stereo::SILENCE; BLOCK];
            if !node.triggers.is_empty() {
                add_up(&mut trigger, &node.triggers, before);
                io.trigger = Some(&trigger);
            }
            for setting in &mut node.settings {
                setting.next(place, time, *rate as f64, before);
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
            node.runner.play(&given, &rows, &mut io);
            rest[0].take(&io, self.played == 0);
            self.rows = empty(rows);
            self.cells = empty(cells);
            self.given = empty(given);
        }
        self.played += BLOCK as i64;
    }
}

impl Off {
    fn run(&mut self, io: &mut Io<1>) {
        if let Off::Through(kept, late) = self {
            kept.push(&io.sound.map(sides));
            for (i, sample) in io.sound.iter_mut().enumerate() {
                *sample = stereo(kept.ago(*late, i));
            }
        }
    }
}

fn add_up(sound: &mut Sound<1>, from: &[(usize, usize)], outs: &[Out]) {
    for &(from, wait) in from {
        outs[from].add_to(sound, wait);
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
/// left off, so the first sample is where the song starts.
pub fn render(
    ready: Ready,
    start: Start,
    samples: usize,
    mut take: impl FnMut(&[[f32; 2]]),
) -> Result<(), String> {
    let mut player = Player::new(ready, start)?;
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
    Ok(())
}

//! Eight voices of a Notes box, run together.
use super::each::Each;
use super::told::{Told, tell};
use super::{Around, Inside, V};
use crate::behind::Behind;
use crate::loudness::{Loudness, Shape};
use crate::newest::luck;
use crate::out::Out;
use crate::place::Place;
use crate::player::{add, add_up};
use crate::readings::wanted;
use crate::ready::behind;
use crate::remote::Why;
use crate::round::{Round, is_sound};
use crate::spare::Spare;
use crate::voices::Voice;
use crate::wiring::Comes;
use kit::engine::{Runner, mix};
use kit::{BLOCK, Came, Clock, Io, SampleRate, Sound, Stereo, Value, Which, Wide};
use std::array::from_fn;
use std::panic::{AssertUnwindSafe, catch_unwind};

pub(super) struct Group {
    nodes: Vec<Running>,
    pub outs: Vec<Out<V>>,
    pub loudness: Loudness<V>,
    /// What the notes were in the last few blocks, the newest first.
    told: Vec<Told>,
    /// The voices that end when they're let go, because something in them would never finish by itself.
    pub stays: Which<V>,
    /// How many of the nodes that decide it have finished, in each voice, out of how many.
    done: [usize; V],
    sources: usize,
}

/// A node as one group of voices runs it.
struct Running {
    runner: Box<dyn Runner<V>>,
    on: bool,
    round: Round<V>,
    behind: Option<Box<Behind<V>>>,
    /// For each setting, where it is in every voice, if something in the box moves it.
    each: Vec<Option<Each>>,
    /// The voices it has said it has finished.
    done: Which<V>,
}

/// How the voices leave the box.
pub(super) struct Leave<'a> {
    pub exits: &'a [Comes],
    /// How many blocks late.
    pub late: usize,
    pub shape: Shape,
    pub rate: SampleRate,
    /// How many samples a voice that's taken takes to fade.
    pub fade: i64,
}

/// What a group is told about its voices.
pub(super) struct Eight {
    voices: [Voice; V],
    on: Which<V>,
    /// Those that start with this block.
    new: Which<V>,
    /// How far into the engine's block each one's own begins, from 0 to 1.
    into: Wide<V>,
    /// How old each one's note is, in beats, and how many beats a sample lasts.
    age: [f64; V],
    each: f64,
    luck: Wide<V>,
}

impl Eight {
    /// `seed` is the box's.
    pub fn new(voices: &[Voice], seed: u32, place: &Place) -> Self {
        let voices: [Voice; V] = from_fn(|v| voices[v]);
        let beat = |v: &Voice| place.beat + place.each * v.offset() as f64;
        Eight {
            on: Which(voices.map(|v| v.on)),
            new: Which(voices.map(|v| v.on && v.blocks == 0)),
            into: Wide(voices.map(|v| v.offset() as f32 / BLOCK as f32)),
            age: voices.map(|v| beat(&v) - v.began),
            each: place.each,
            luck: Wide(voices.map(|v| luck(seed, v.seed))),
            voices,
        }
    }

    /// The voices whose note begins with this block, for a node that's this many blocks late.
    fn starts(&self, late: usize) -> Which<V> {
        Which(self.voices.map(|v| v.on && v.blocks == late as i64))
    }

    fn held(&self, late: usize) -> Which<V> {
        Which(self.voices.map(|v| v.on && v.held(late)))
    }

    /// What a node is told, apart from its sound.
    fn io(&self, told: &Told, node: &Inside, place: &Place, rate: SampleRate) -> Io<'static, V> {
        let mut io = Io::quiet();
        io.note.number = told.number;
        io.note.pitch = Value::sliding(told.pitch.0, told.pitch.1);
        io.note.velocity = told.velocity;
        io.note.held = self.held(node.late);
        io.note.luck = self.luck;
        io.note.since = self.voices.map(|v| v.since);
        io.started = self.starts(node.late);
        io.beats = (self.each * BLOCK as f64) as f32;
        let late = self.each * (node.late * BLOCK) as f64;
        io.age = Clock {
            beat: self.age.map(|age| (age - late).max(0.0)),
            each: self.each,
        };
        let each = place.song_each();
        io.song = Clock {
            beat: self.voices.map(|v| place.beat + each * v.offset() as f64),
            each,
        };
        io.pace = place.each;
        let own = self.voices.map(|v| mix(node.seed, v.seed));
        // By how old the voice is, so that it's the same wherever in a block the note begins.
        let here = from_fn(|v| mix(own[v], (self.voices[v].blocks - node.late as i64) as u32));
        io.seed(own, here, rate);
        io
    }
}

impl Group {
    /// `late` is how many blocks late the box's own sound is.
    pub fn new(inside: &[Inside], late: usize, rate: SampleRate) -> Result<Self, String> {
        let node = |node: &Inside| {
            let (name, id) = (node.is.name, node.id.0);
            let eight = (node.is.eight)
                .ok_or_else(|| format!("{name} (node {id}) can't go inside a Notes box"))?;
            Ok::<_, String>(Running {
                runner: eight(rate),
                on: node.on,
                round: Round::new(node.is, rate),
                behind: behind(&node.back, node.reach, rate),
                each: node.settings.iter().map(|s| s.each(rate)).collect(),
                done: Which::NONE,
            })
        };
        let out = |node: &Inside| Out::new(node.is.gives, node.longest_wait);
        let latest = inside.iter().map(|n| n.late).fold(late, usize::max);
        Ok(Group {
            nodes: inside.iter().map(node).collect::<Result<_, _>>()?,
            outs: inside.iter().map(out).collect(),
            loudness: Loudness::new(),
            told: vec![Told::NOTHING; latest + 1],
            stays: Which::NONE,
            done: [0; V],
            sources: inside.iter().filter(|n| n.source).count(),
        })
    }

    /// Before the nodes of a block run.
    pub fn begin(&mut self, eight: &Eight) {
        tell(&mut self.told, Told::new(&eight.voices), eight.new);
        // With nothing that finishes, every note ends when it's let go.
        self.stays = Which([self.sources == 0; V]);
        self.done = [0; V];
    }

    /// Whether everything that decides it has finished in this voice.
    pub fn is_done(&self, v: usize) -> bool {
        self.sources > 0 && self.done[v] == self.sources
    }

    /// Takes in what a node said of when it finishes. One that's off, or has failed, has nothing left to play.
    fn hear_the_end(
        &mut self,
        at: usize,
        node: &Inside,
        eight: &Eight,
        [finished, will]: [Which<V>; 2],
    ) {
        if !node.source {
            return;
        }
        let running = &mut self.nodes[at];
        for v in 0..V {
            let done = (running.done.0[v] && !eight.new.0[v]) || finished.0[v] || !running.on;
            // Before its first block it hasn't said anything yet.
            let begun = eight.voices[v].blocks >= node.late as i64;
            running.done.0[v] = done && begun;
            self.done[v] += running.done.0[v] as usize;
            self.stays.0[v] |= begun && !done && !will.0[v];
        }
    }

    /// Runs one node for one block. It says why if the node went wrong.
    pub fn run(
        &mut self,
        at: usize,
        node: &Inside,
        eight: &Eight,
        around: &Around,
        spare: &mut Spare<V>,
    ) -> Option<Why> {
        let running = &mut self.nodes[at];
        let (new, starts) = (eight.new, eight.starts(node.late));
        let behind = running.behind.as_mut();
        let came = behind.map(|behind| comes_round(behind, &node.back, &self.outs, new));
        let (before, rest) = self.outs.split_at_mut(at);
        let out = &mut rest[0];
        // What it fades from if it fails. A voice that begins now has given nothing yet.
        let last = out.last().each(|_, side| new.pick(0.0, side));
        let mut io = eight.io(
            &self.told[node.late],
            node,
            &around.places[node.place][0],
            around.rate,
        );
        hear(&mut io.sound, &node.sounds, before, around);
        // What it lets through while it's off or has failed.
        match &came {
            None => running.round.keep(&io.sound, new),
            Some((_, late)) => {
                let mut through = io.sound;
                add(&mut through, late);
                running.round.keep(&through, new);
            }
        }
        if !node.on {
            if running.on {
                // It failed in another group.
                running.on = false;
                running.round.fade_from(last);
            }
            running.round.go(&mut io);
            out.take(&io, new);
            let said = [io.finished, io.will_finish];
            self.hear_the_end(at, node, eight, said);
            return None;
        }
        io.came = came.as_ref().map(|(came, _)| *came);
        let mut trigger = [Stereo::SILENCE; BLOCK];
        if node.triggers.iter().any(|from| !from.is_empty()) {
            hear(&mut trigger, &node.triggers, before, around);
            io.trigger = Some(&trigger);
        }
        for (each, shared) in running.each.iter_mut().zip(&node.settings) {
            if let Some(each) = each {
                each.next(shared, starts, eight.into, before);
            }
        }
        let each = &running.each;
        let given = |i: usize| match &each[i] {
            Some(each) => each.given(),
            None => node.settings[i].given(starts, eight.into),
        };
        let runner = &mut running.runner;
        // A mistake that stops a node's code reserves memory while it does, once. That beats stopping the music.
        let set = (0..node.settings.len()).map(given);
        let played = spare.with(set, &node.list, |given, rows| {
            catch_unwind(AssertUnwindSafe(|| {
                if new.any() {
                    runner.clear_voices(new);
                }
                runner.play(given, rows, &mut io);
            }))
        });
        let why = match played {
            Err(_) => Some(Why::Stopped),
            Ok(()) if !is_sound(&io, out, eight.on) => Some(Why::NotSound),
            Ok(()) => None,
        };
        if why.is_some() {
            running.on = false;
            running.round.fade_from(last);
            running.round.go(&mut io);
        } else if let Some(reading) = wanted(around.readings, node.reads) {
            let sounds = |v: usize| eight.on.0[v] && eight.voices[v].blocks >= node.late as i64;
            let sounds = Which(from_fn(sounds));
            reading.hear(&io.shown, sounds, f32::from(sounds.any()));
            reading.sees(sounds, given);
        }
        out.take(&io, new);
        let said = [io.finished, io.will_finish];
        self.hear_the_end(at, node, eight, said);
        why
    }

    /// Adds what leaves the voices to what's heard, each as loud as it is and in its own place.
    pub fn leave(&mut self, eight: &Eight, leave: &Leave, heard: &mut [[f32; 2]; 2 * BLOCK]) {
        self.loudness.forget(eight.new);
        let (starts, held) = (eight.starts(leave.late), eight.held(leave.late));
        let begins = (starts, eight.voices.map(|v| v.since));
        let mut loud = (self.loudness).block(begins, held, leave.shape, leave.rate);
        let (from, to) = self.told[leave.late].loud;
        let fades = eight.voices.iter().any(|v| v.on && v.is_taken());
        for (i, loud) in loud.iter_mut().enumerate() {
            let part = (i + 1) as f32 / BLOCK as f32;
            *loud = *loud * (from + (to - from) * part);
            if fades {
                // What leaves now began this much earlier, as its new note's sound will.
                let late = (leave.late * BLOCK) as i64;
                let left = |v: Voice| v.left(v.next() - late + i as i64, leave.fade);
                *loud = *loud * Wide(eight.voices.map(left));
            }
        }
        let mut sound = [Stereo::SILENCE; BLOCK];
        for exit in leave.exits {
            self.outs[exit.from].add_to(&mut sound, exit.wait);
        }
        for (sample, loud) in sound.iter_mut().zip(&loud) {
            *sample = *sample * *loud;
        }
        for (v, voice) in eight.voices.iter().enumerate().filter(|(_, v)| v.on) {
            for (heard, x) in heard[voice.offset()..].iter_mut().zip(&sound) {
                heard[0] += x.left.0[v];
                heard[1] += x.right.0[v];
            }
        }
    }
}

/// Adds up what comes from outside, the same for every voice, and from the box's own nodes.
fn hear(sound: &mut Sound<V>, from: &[Vec<Comes>; 2], inside: &[Out<V>], around: &Around) {
    let [outside, own] = from;
    if !outside.is_empty() {
        let mut one = [Stereo::SILENCE; BLOCK];
        add_up(&mut one, outside, around.before, around.gates);
        for (sample, one) in sound.iter_mut().zip(one) {
            *sample = Stereo {
                left: Wide::all(one.left.0[0]),
                right: Wide::all(one.right.0[0]),
            };
        }
    }
    for comes in own.iter().filter(|comes| !comes.shut) {
        inside[comes.from].add_to(sound, comes.wait);
    }
}

/// What comes round to a Delay, and all of it added up. It's a block late: what gives it runs after the Delay, and still has
/// what it gave in the last one. Apart from what every node does, because hardly any has this.
#[inline(never)]
fn comes_round<'a>(
    behind: &'a mut Behind<V>,
    back: &[Comes],
    inside: &[Out<V>],
    new: Which<V>,
) -> (&'a Came<V>, Sound<V>) {
    let mut late = [Stereo::SILENCE; BLOCK];
    if new.any() {
        behind.begin(new);
    }
    for (i, comes) in back.iter().enumerate() {
        let mut sound = [Stereo::SILENCE; BLOCK];
        if !comes.shut {
            inside[comes.from].add_to(&mut sound, comes.wait);
        }
        if new.any() {
            let begins = |x: Stereo<V>| x.each(|_, side| new.pick(0.0, side));
            sound.iter_mut().for_each(|x| *x = begins(*x));
        }
        behind.hear(i, &sound);
        add(&mut late, &sound);
    }
    (behind.next(), late)
}

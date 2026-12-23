//! Gives a node just what the engine would, block by block.
use super::{Heard, RATE, Tempo, Try, Wave};
use crate::describe::{Gives, Setting, Unit};
use crate::engine::{Cell, Given, Row, Runner, SHOWS, Slide, mix};
use crate::{
    Audio, BLOCK, Clock, CountMemory, Io, Note, SampleRate, Sound, Stereo, TAU, Value, Which, Wide,
};
use std::array::from_fn;
use std::sync::OnceLock;

/// What every `Sample` is set to: one second of a 220 Hz tone that fades out, called an A3. It has 48,000 samples when
/// the node runs at that rate, and 32,000 at any other, so that neither rate can be mistaken for the other.
fn test_recording(rate: f64) -> &'static Audio {
    static USUAL: OnceLock<Audio> = OnceLock::new();
    static OTHER: OnceLock<Audio> = OnceLock::new();
    let (made, samples) = if rate == RATE {
        (&USUAL, 48_000)
    } else {
        (&OTHER, 32_000)
    };
    made.get_or_init(|| {
        let sample = |i: usize| {
            let t = i as f32 / samples as f32;
            (t * 220.0 * TAU).sin() * (1.0 - t)
        };
        Audio {
            rate: samples as f32,
            root: 57.0,
            beats: None,
            loops: None,
            sound: (0..samples).map(|i| [sample(i); 2]).collect(),
        }
    })
}

/// A [`Try`] being played.
pub(super) struct Playing<'t> {
    of: &'t Try,
    tempo: Tempo,
    /// The block in which the other seven notes start, if there are any. Below 0 when they start before the one that's
    /// heard, which always starts at 0.
    others: Option<i64>,
}

/// One block: where it is, and which voices start in it.
struct Block<const V: usize> {
    /// Its first sample. Below 0 before the note that's heard.
    first: i64,
    /// The song's beat there, and how many beats each sample of the block lasts: the average, as in the engine.
    song: f64,
    each: f64,
    starts: Which<V>,
}

/// Every setting, from one block to the next.
struct Settings<const V: usize> {
    now: Vec<f32>,
    slides: Vec<Slide<V>>,
}

/// What a node gets for a setting in one block.
struct Moved<const V: usize> {
    from: Wide<V>,
    to: Wide<V>,
    step: usize,
    fade: Option<(Wide<V>, Wide<V>)>,
    every: Option<Box<[Wide<V>; BLOCK]>>,
}

impl<'t> Playing<'t> {
    pub fn new(of: &'t Try) -> Self {
        let tempo = Tempo::new(of.from, of.bpm, of.rate, &of.glides);
        let block = |beat: f64| (tempo.sample(of.from + beat) / BLOCK as f64).floor() as i64;
        Playing {
            of,
            others: of.others.map(block),
            tempo,
        }
    }

    /// `mine` for the voice that's heard, and `theirs` for the others once they've started. The one that's heard is the
    /// last, so it notices when the others use something up. Until they start, the others have the same as it has: if
    /// they always differed, a node that looks only at the first voice would be no different once they're there.
    fn split<const V: usize>(
        &self,
        sample: i64,
        mine: f32,
        theirs: impl Fn(usize) -> f32,
    ) -> Wide<V> {
        let starts = self.starts::<V>();
        Wide(from_fn(|v| {
            if v != V - 1 && self.others.is_some() && starts[v] * BLOCK as i64 <= sample {
                theirs(v)
            } else {
                mine
            }
        }))
    }

    /// The block in which each voice starts.
    fn starts<const V: usize>(&self) -> [i64; V] {
        from_fn(|v| self.others.filter(|_| v != V - 1).unwrap_or(0))
    }

    /// Plays from the start, and hears the last voice.
    pub fn blocks<const V: usize>(&self, runner: &mut dyn Runner<V>, beats: f64) -> Heard {
        let of = self.of;
        let values: Vec<_> = of.entries.iter().map(|entry| self.cells(entry)).collect();
        let list: Vec<_> = (1..)
            .zip(&values)
            .map(|(id, values)| Row { id, values })
            .collect();
        let mut settings = Settings {
            now: of.set.clone(),
            slides: (of.def.settings.iter())
                .map(|s| Slide::new(s, SampleRate(of.rate as f32)))
                .collect(),
        };
        let mut heard = Heard {
            sound: vec![],
            right: vec![],
            control: vec![],
            shown: [0.0; SHOWS],
            all_shown: vec![],
            finished: None,
            will_finish: true,
            tempo: self.tempo.clone(),
            rate: of.rate,
        };
        let end = (self.tempo.sample(of.from + beats) / BLOCK as f64).ceil() as i64;
        for b in self.others.unwrap_or(0).min(0)..end {
            let first = b * BLOCK as i64;
            let starts = Which(self.starts().map(|start| start == b));
            let block = Block {
                first,
                song: self.tempo.beat(first),
                each: self.tempo.beats(first, first + BLOCK as i64) / BLOCK as f64,
                starts,
            };
            let moved = self.settings(&block, &mut settings);
            let given: Vec<_> = moved
                .iter()
                .enumerate()
                .map(|(place, moved)| self.given(place, moved))
                .collect();
            let trigger = of.trigger.as_ref().map(|wave| self.sound(&block, wave));
            let mut io = self.io(&block);
            io.trigger = trigger.as_ref();
            self.run(runner, &given, &list, &mut io, starts);
            if b >= 0 {
                heard.add(first as usize, &io, of.def.gives);
            }
        }
        heard
    }

    /// Runs one block, and stops the test if the node does what it may not.
    fn run<const V: usize>(
        &self,
        runner: &mut dyn Runner<V>,
        given: &[Given<V>],
        list: &[Row],
        io: &mut Io<V>,
        starts: Which<V>,
    ) {
        let id = self.of.def.id;
        let (came_in, uses) = (io.sound, CountMemory::uses());
        // The engine clears every voice before its note. A new voice isn't here, so that `clear` is compared with `new`.
        if self.of.in_box() && self.others.is_some() && starts.any() {
            runner.clear_voices(starts);
        }
        runner.play(given, list, io);
        if CountMemory::uses() != uses {
            panic!(
                "{id} reserves or frees memory while it runs, which can stop the sound. Reserve it all in `new`"
            );
        }
        // Each way out is looked at only for the nodes that give it, so setting another is a mistake.
        let slow = io.control != Wide::ZERO;
        let fast = io.controls != [Wide::ZERO; BLOCK];
        match self.of.def.gives {
            Gives::Sound if slow || fast => {
                panic!("{id} gives Sound, so it can't set `io.control` or `io.controls`")
            }
            Gives::Control if fast => {
                panic!(
                    "{id} gives Control, so it sets `io.control`. `io.controls` is for `Control(fast)`"
                )
            }
            Gives::FastControl if slow => {
                panic!("{id} gives Control(fast), so it sets `io.controls`, not `io.control`")
            }
            Gives::Control | Gives::FastControl if io.sound != came_in => {
                panic!("{id} gives a control, so it can't change `io.sound`")
            }
            _ => {}
        }
    }

    /// One setting at one sample.
    fn value<const V: usize>(&self, place: usize, set: f32, sample: i64) -> Wide<V> {
        let setting = &self.of.def.settings[place];
        let moves = self.of.moves.iter().filter(|m| m.0 == place);
        let by = moves
            .map(|(_, amount, f)| amount * f(sample as f64 / self.of.rate))
            .sum();
        let mine = setting.moved(set, Wide([by])).0[0];
        let far = if mine > setting.lowest {
            setting.lowest
        } else {
            setting.highest
        };
        self.split(sample, mine, |_| setting.between(mine, far, 0.5))
    }

    /// A setting that a sound moves, at every sample of a block, as if its steps came at once. It gives how far short of
    /// that each sample still is, while the setting slides to a step. What moves it changes how far that is too, so one
    /// number for the whole slide would make it jump.
    fn every<const V: usize>(
        &self,
        place: usize,
        block: &Block<V>,
        every: &mut [Wide<V>; BLOCK],
    ) -> [Wide<V>; BLOCK] {
        let setting = &self.of.def.settings[place];
        let long = Slide::<V>::long(SampleRate(self.of.rate as f32)) as i64;
        let starts = self.starts::<V>().map(|start| start * BLOCK as i64);
        let mut short = [Wide::ZERO; BLOCK];
        for i in 0..BLOCK {
            let sample = block.first + i as i64;
            let mut now = self.of.set[place];
            for (_, beat, to) in self.of.steps.iter().filter(|step| step.0 == place) {
                let on = self.tempo.lands(*beat);
                if on > sample {
                    break;
                }
                if sample - on < long {
                    let [was, is] =
                        [now, *to].map(|x| setting.gets(self.value::<V>(place, x, sample)));
                    let left = 1.0 - (sample - on + 1) as f32 / long as f32;
                    // A voice that starts right on the step, or after it, has the new value already.
                    let slides = Which(starts.map(|start| on > start));
                    short[i] += slides.pick((was - is) * left, 0.0);
                }
                now = *to;
            }
            every[i] = self.value(place, now, sample);
        }
        short
    }

    fn settings<const V: usize>(
        &self,
        block: &Block<V>,
        settings: &mut Settings<V>,
    ) -> Vec<Moved<V>> {
        let Settings { now, slides } = settings;
        let before = now.clone();
        let mut step = vec![0; now.len()];
        for (place, beat, x) in &self.of.steps {
            let on = self.tempo.lands(*beat) - block.first;
            if on < BLOCK as i64 {
                now[*place] = *x;
                step[*place] = on.max(0) as usize;
            }
        }
        let place = |(place, setting): (usize, &Setting)| {
            let (now, step) = (now[place], step[place]);
            let to = self.value(place, now, block.first + BLOCK as i64 - 1);
            // A new voice begins from the value at its own start, not from where the last block ended.
            let slide = &mut slides[place];
            let [was, is] = [before[place], now].map(|x| self.value(place, x, block.first));
            // Inside a Notes box a switch has changed by then, wherever in the block it does.
            let changed = step == 0 || (setting.fades() && self.of.in_box());
            slide.begin(block.starts, if changed { is } else { was });
            if setting.fast && self.of.moves.iter().any(|m| m.0 == place) {
                let mut every = Box::new([Wide::ZERO; BLOCK]);
                let far = self.every(place, block, &mut every);
                slide.next_every(&mut every, |i| far[i]);
                return Moved {
                    from: slide.from(),
                    to: slide.to(),
                    step: 0,
                    fade: None,
                    every: Some(every),
                };
            }
            if was != is {
                // A voice that starts right on the step has the new value already.
                let new = if changed { block.starts } else { Which::NONE };
                slide.step(step, new.pick(is, was), is);
            }
            slide.next(to, Wide::ZERO);
            let slid = (slide.from(), slide.to());
            // A switch itself is what it was and what it is, and only its fade slides.
            let (from, to) = if setting.fades() { (was, is) } else { slid };
            Moved {
                from,
                to,
                step: if self.of.in_box() { 0 } else { step },
                fade: setting.fades().then_some(slid),
                every: None,
            }
        };
        self.of.def.settings.iter().enumerate().map(place).collect()
    }

    fn given<'m, const V: usize>(&self, place: usize, moved: &'m Moved<V>) -> Given<'m, V>
    where
        't: 'm,
    {
        let Moved {
            from,
            to,
            step,
            fade,
            every,
        } = moved;
        let sample = self.recording(&self.of.def.settings[place]);
        Given {
            from: *from,
            to: *to,
            step: *step,
            fade: *fade,
            every: every.as_deref(),
            sample,
        }
    }

    fn cells(&self, entry: &[f32]) -> Vec<Cell<'t>> {
        let each = self.of.def.list.as_ref().map_or(&[][..], |list| list.each);
        let cell = |(s, x): (&Setting, &f32)| match s.unit {
            Unit::Sample => Cell::Sample(self.recording(s)),
            Unit::Text => Cell::Text("Test"),
            _ => Cell::Number(*x),
        };
        each.iter().zip(entry).map(cell).collect()
    }

    fn recording(&self, setting: &Setting) -> Option<&'t Audio> {
        let there =
            setting.unit == Unit::Sample && !self.of.without.iter().any(|id| id == setting.id);
        let of: &'t Try = self.of;
        there.then(|| (of.recording.as_deref()).unwrap_or_else(|| test_recording(of.rate)))
    }

    /// Once they've started, the others are quieter, and each is somewhere else in the sound. With the same rhythm, none
    /// would ever be loud while the one that's heard is quiet, and one gate shared by all would pass.
    fn sound<const V: usize>(&self, block: &Block<V>, wave: &Wave) -> Sound<V> {
        let loud = self.split(block.first, 1.0, |_| 0.3);
        let ahead: [_; V] = self.split(block.first, 0.0, |v| 0.07 * (v + 1) as f32).0;
        from_fn(|i| {
            let time = (block.first + i as i64) as f64 / self.of.rate;
            let mine = wave(time);
            let each: [_; V] = from_fn(|v| {
                if ahead[v] == 0.0 {
                    mine
                } else {
                    wave(time + ahead[v] as f64)
                }
            });
            Stereo {
                left: loud * Wide(each.map(|sides| sides[0])),
                right: loud * Wide(each.map(|sides| sides[1])),
            }
        })
    }

    fn io<const V: usize>(&self, block: &Block<V>) -> Io<'static, V> {
        let mut io = Io::quiet();
        if let Some(wave) = &self.of.sound {
            io.sound = self.sound(block, wave);
        }
        io.beats = (block.each * BLOCK as f64) as f32;
        io.song = Clock {
            beat: [block.song; V],
            each: block.each,
        };
        io.age = io.song;
        io.pace = block.each;
        io.jumped = block.first == 0 && !self.of.in_box();
        // By note, as the engine does, and not by which of the eight voices plays it.
        let note = self.split::<V>(block.first, 0.0, |v| v as f32 + 1.0).0;
        let other = self.of.random * 1000;
        let place = (block.first / BLOCK as i64) as u32;
        // Stirred once, because the usual note's 0 would make its first `random_at` exactly -1.
        let own = note.map(|note| mix(note as u32 + other, 1));
        io.seed(
            own,
            note.map(|note| mix(note as u32 + other, place)),
            SampleRate(self.of.rate as f32),
        );
        // The first sample of the block in which a note that isn't there from the start begins.
        let block_long = BLOCK as i64;
        let begins =
            (self.of.begins).map(|beat| self.tempo.lands(beat).div_euclid(block_long) * block_long);
        if begins.is_some_and(|begins| block.first < begins) {
            return io;
        }
        if let Some((key, long)) = self.of.note {
            // Only the one that's heard begins partway.
            let mine = self.split::<V>(block.first, 1.0, |_| 0.0).0;
            let gone = mine.map(|mine| self.of.partway * mine as f64);
            let starts = self.starts::<V>();
            let age: [f64; V] = from_fn(|v| {
                let start = begins.unwrap_or(starts[v] * block_long);
                self.tempo.beats(start, block.first) + gone[v]
            });
            if self.of.in_box() {
                io.age.beat = age;
            }
            let number = self.split(block.first, key, |v| key + 7.0 - v as f32);
            // How far the pitch still is from the key, at this block's start and at its end.
            let left = |blocks: i64| {
                let since = block.first - begins.unwrap_or(0) + blocks * block_long;
                let gone = since as f64 / self.of.rate / 0.1;
                let from = self.of.glides_from.unwrap_or(key) - key;
                number + from * (1.0 - gone).clamp(0.0, 1.0) as f32
            };
            io.started = match begins {
                Some(begins) if begins == block.first => Which::ALL,
                Some(_) => Which::NONE,
                None => block.starts,
            };
            io.note = Note {
                number,
                pitch: Value::sliding(left(0), left(1)),
                velocity: self.split(block.first, 0.8, |_| 0.4),
                held: Which(age.map(|age| (0.0..long).contains(&age))),
                luck: self.split(block.first, 0.5, |v| v as f32 / 9.0),
                since: gone.map(|beats| beats * 60.0 / self.of.bpm),
            };
        }
        io
    }
}

impl Heard {
    fn add<const V: usize>(&mut self, first: usize, io: &Io<V>, gives: Gives) {
        let me = V - 1;
        self.shown = io.shown.map(|x| x.0[me]);
        self.all_shown.push(self.shown);
        self.will_finish &= io.will_finish.0[me] || io.finished.0[me];
        if io.finished.0[me] {
            self.finished.get_or_insert(first);
        }
        for i in 0..BLOCK {
            self.sound.push(io.sound[i].left.0[me]);
            self.right.push(io.sound[i].right.0[me]);
            self.control.push(if gives == Gives::FastControl {
                io.controls[i].0[me]
            } else {
                io.control.0[me]
            });
        }
    }
}

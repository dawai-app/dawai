//! Runs the nodes in a Notes box, eight voices at a time, and adds the voices together.
use crate::gate::Gates;
use crate::loudness::Shape;
use crate::out::Out;
use crate::place::{Coming, Place, Times};
use crate::plan::{Entry, NodeId};
use crate::readings::{Reading, wanted};
use crate::remote::Failed;
use crate::score::cut::Cutting;
use crate::score::{Event, Scores};
use crate::settings::{Mover, Moving};
use crate::spare::Spare;
use crate::voices::tried::{self, Tried};
use crate::voices::{Rules, SPARE, Voices};
use crate::wiring::Comes;
use chokes::{Chokes, Groups};
use eight::{Eight, Group, Leave};
use kit::describe::{Choices, Def};
use kit::notes::{Play, Until};
use kit::{BLOCK, SampleRate, Sound, Stereo, Which, Wide};
use leaving::Leaving;
use time::Ticks;

pub(crate) mod chokes;
mod each;
mod eight;
mod leaving;
mod told;

/// How many voices run together.
pub(crate) const V: usize = 8;

/// How long a voice that's taken for a new note takes to fade.
const FADE_MS: f32 = 5.0;

/// How many of a block's ticks can choke with all of their notes together.
pub(crate) const TICKS: usize = 1_024;

pub(crate) struct NotesBox {
    /// Where the luck of its notes comes from.
    seed: u32,
    /// Which of the places it runs in.
    place: usize,
    /// Where its own settings are among those of its description.
    own: Own,
    /// In the order they run.
    inside: Vec<Inside>,
    /// The sounds that leave the voices, and how many blocks late they do.
    exits: Vec<Comes>,
    late: usize,
    groups: Vec<Group>,
    voices: Voices,
    /// What the voices have given that belongs in the next block.
    rest: [[f32; 2]; BLOCK],
    /// The song's beat at the end of the last block.
    beat: f64,
    leaving: Vec<Leaving>,
    /// The same by the newest note that's tried. While the song stands still, that's what is followed from then on. The song's
    /// own go on beside it, so once it plays it's as if there had been none.
    leaving_tried: Vec<Leaving>,
    follows_tried: bool,
    /// The notes that are tried from the next block on, each with whether it has been let go already.
    tried: [Option<(Tried, bool)>; tried::MOST],
    /// The choke group of each of its keys, and which of the boxes with such groups are on its track.
    keys: Groups,
    beside: Vec<usize>,
    /// It isn't in the plan any more, or has another patch there. New notes only end the ones it has.
    leaves: bool,
    /// It had left already in the plan before.
    left: bool,
    /// The ticks of the block's notes that choke others, in order, and which groups they choke.
    ticks: Vec<(Ticks, u32)>,
}

/// What a box is made from.
pub(crate) struct Parts {
    pub is: &'static Def,
    pub seed: u32,
    pub place: usize,
    /// In the order they run.
    pub inside: Vec<Inside>,
    pub exits: Vec<Comes>,
    pub late: usize,
    /// The controls in it that something outside follows.
    pub leaves: Vec<usize>,
    /// How many notes it can ever be set to play at once.
    pub most: usize,
    pub keys: Groups,
    pub beside: Vec<usize>,
    pub ticks: Vec<(Ticks, u32)>,
    /// It isn't in the plan any more.
    pub rings: bool,
}

/// The place of each setting in the box's description.
pub(crate) struct Own {
    pub voices: usize,
    play: usize,
    glide: usize,
    until: usize,
    lowest: usize,
    highest: usize,
    velocity: usize,
    attack: usize,
    decay: usize,
    sustain: usize,
    release: usize,
}

/// A node in the box, and what all of its voices share.
pub(crate) struct Inside {
    pub is: &'static Def,
    pub id: NodeId,
    pub on: bool,
    pub seed: u32,
    /// Which of the places it runs in, and how many blocks later than the box.
    pub place: usize,
    pub late: usize,
    /// It makes sound that leaves the box, and takes none in: it decides when a note is at its end.
    pub source: bool,
    /// Sound from outside, and from the other nodes in the box.
    pub sounds: [Vec<Comes>; 2],
    /// What comes round from after it, and how far back that can belong. Only a Delay has any.
    pub back: Vec<Comes>,
    pub reach: usize,
    pub triggers: [Vec<Comes>; 2],
    pub settings: Vec<Shared>,
    pub list: Vec<Entry>,
    /// Where the numbers it shows go, and those that cables move, if it has any.
    pub reads: Option<usize>,
    /// How long the others wait for what it gives, at the longest.
    pub longest_wait: usize,
}

/// One setting. What moves it from outside is the same for every voice.
pub(crate) struct Shared {
    pub moving: Moving,
    /// The cables from nodes in the box.
    pub movers: Vec<Mover>,
    /// One of those moves it by another amount than in the last block.
    jumps: bool,
    every: Option<Box<[Wide<V>; BLOCK]>>,
}

/// What everything in a block needs.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    pub places: &'a [Box<[Place]>],
    pub time: &'a Times<'a>,
    pub rate: SampleRate,
    pub gates: Gates<'a>,
    /// What the nodes before the box gave.
    pub before: &'a [Out],
    /// The notes of the box's track.
    pub scores: Scores<'a>,
    /// Every box with choke groups.
    pub chokes: &'a [Chokes],
    /// Where the numbers that nodes show go.
    pub readings: &'a [Reading],
}

/// This Delay has failed and lets everything through, so nothing may lead from it back to it.
fn shut_round(inside: &mut [Inside], delay: usize) {
    for node in inside {
        let leads_back = |comes: &Comes| comes.leads_back && comes.from == delay;
        let all = [&mut node.sounds[1], &mut node.triggers[1], &mut node.back];
        let all = all.into_iter().flatten();
        all.for_each(|comes| comes.shut |= leads_back(comes));
        let movers = node.settings.iter_mut().flat_map(|s| &mut s.movers);
        let movers = movers.filter(|mover| mover.leads_back && mover.from == delay);
        movers.for_each(|mover| mover.amount = 0.0);
    }
}

impl NotesBox {
    pub fn new(parts: Parts, rate: SampleRate) -> Result<Self, String> {
        let mut voices = Voices::new(parts.most, rate.samples(FADE_MS));
        voices.late = (parts.late * BLOCK) as i64;
        let groups = (0..voices.all.len() / V).map(|_| Group::new(&parts.inside, parts.late, rate));
        Ok(NotesBox {
            seed: parts.seed,
            place: parts.place,
            own: Own::new(parts.is)?,
            groups: groups.collect::<Result<_, _>>()?,
            exits: parts.exits,
            late: parts.late,
            voices,
            rest: [[0.0; 2]; BLOCK],
            beat: 0.0,
            leaving: parts.leaves.iter().copied().map(Leaving::new).collect(),
            leaving_tried: parts.leaves.into_iter().map(Leaving::new).collect(),
            follows_tried: false,
            tried: [None; tried::MOST],
            inside: parts.inside,
            keys: parts.keys,
            ticks: parts.ticks,
            leaves: parts.rings,
            left: false,
            beside: parts.beside,
        })
    }

    /// Plays the next block into `sound`. `outs` is for the controls that leave it.
    pub fn block(
        &mut self,
        settings: &[Moving],
        around: &Around,
        sound: &mut Sound<1>,
        outs: &mut [Out],
        spare: &mut Spare<V>,
        mut failed: impl FnMut(Failed),
    ) {
        let place = &around.places[self.place][0];
        self.find_notes(settings, place, around);
        let is_empty = !self.voices.all.iter().any(|v| v.on);
        for node in &mut self.inside {
            let places = &around.places[node.place];
            for setting in &mut node.settings {
                setting.next(places, around);
            }
            if is_empty && node.on {
                // Where a new note would begin.
                if let Some(reading) = wanted(around.readings, node.reads) {
                    reading.sees(Which::ALL, |i| node.settings[i].moving.given());
                }
            }
        }

        let leave = Leave {
            exits: &self.exits,
            late: self.late,
            shape: self.own.shape(settings),
            rate: around.rate,
            fade: self.voices.fade,
        };
        let mut heard = [[0.0; 2]; 2 * BLOCK];
        heard[..BLOCK].copy_from_slice(&self.rest);
        for (group, voices) in self.groups.iter_mut().zip(self.voices.all.chunks(V)) {
            if !voices.iter().any(|v| v.on) {
                continue;
            }
            let eight = Eight::new(voices, self.seed, place);
            group.begin(&eight);
            for at in 0..self.inside.len() {
                let node = &mut self.inside[at];
                if let Some(why) = group.run(at, node, &eight, around, spare) {
                    node.on = false;
                    failed(Failed { node: node.id, why });
                    if node.is.late_on_purpose {
                        shut_round(&mut self.inside, at);
                    }
                }
            }
            group.leave(&eight, &leave, &mut heard);
        }
        for (sample, [left, right]) in sound.iter_mut().zip(heard) {
            *sample = Stereo {
                left: Wide([left]),
                right: Wide([right]),
            };
        }
        self.rest.copy_from_slice(&heard[BLOCK..]);

        if !self.leaving.is_empty() {
            let (groups, all) = (&self.groups, &self.voices.all);
            let next = |leaving: &mut Leaving, newest: usize| {
                leaving.next(&groups[newest / V].outs, newest % V, &all[newest])
            };
            let newest = self.voices.newest();
            let tried = self.voices.newest_tried().filter(|_| self.follows_tried);
            let each = self.leaving.iter_mut().zip(&mut self.leaving_tried);
            for ((leaving, leaving_tried), out) in each.zip(outs) {
                let songs = newest.map(|newest| next(leaving, newest));
                let tried = tried.map(|newest| next(leaving_tried, newest));
                if let Some(gives) = tried.or(songs) {
                    gives.give(out);
                }
            }
        }
        for setting in self.inside.iter_mut().flat_map(|node| &mut node.settings) {
            setting.jumps = false;
        }
        self.finish(self.own.rules(settings, around.rate).to_the_end);
    }

    /// Another plan takes over, in which it has the same patch and all else is as in `parts`. Those get what isn't needed any
    /// more. What sets its settings changes later, with [`NotesBox::turn`].
    pub fn go_on_as(&mut self, parts: &mut Parts, tempo: bool) {
        self.place = parts.place;
        self.left = std::mem::replace(&mut self.leaves, parts.rings);
        if self.leaves {
            // Nobody would hear a key that's still down in the patch that's there now.
            self.voices.let_go_of_tried(None, false);
        }
        self.keys = parts.keys;
        std::mem::swap(&mut self.beside, &mut parts.beside);
        std::mem::swap(&mut self.ticks, &mut parts.ticks);
        for (node, next) in self.inside.iter_mut().zip(&mut parts.inside) {
            (node.place, node.reads) = (next.place, next.reads);
            // Only what comes from outside. The rest is the patch, which is the same.
            std::mem::swap(&mut node.sounds[0], &mut next.sounds[0]);
            std::mem::swap(&mut node.triggers[0], &mut next.triggers[0]);
            for (setting, next) in node.settings.iter_mut().zip(&mut next.settings) {
                setting.go_on_as(next);
                if tempo {
                    setting.moving.look_again();
                }
            }
        }
        // One that had failed stays off, and the new plan doesn't know that.
        for at in 0..self.inside.len() {
            let node = &self.inside[at];
            if !node.on && node.is.late_on_purpose {
                shut_round(&mut self.inside, at);
            }
        }
    }

    /// The song gets to what's ahead at another time than before.
    pub fn look_again(&mut self) {
        let settings = self.inside.iter_mut().flat_map(|node| &mut node.settings);
        settings.for_each(|setting| setting.moving.look_again());
    }

    /// The settings of the nodes in it will be as in `parts`, from a moment that's still to come.
    pub fn sees(&mut self, parts: &Parts, coming: &Coming) {
        for (node, next) in self.inside.iter_mut().zip(&parts.inside) {
            let Some(at) = coming.at(node.place) else {
                continue;
            };
            for (setting, next) in node.settings.iter_mut().zip(&next.settings) {
                setting.moving.sees(&next.moving, at, coming);
            }
        }
    }

    /// The settings and lists of the nodes in it are as in `parts` from the next block on, for those that `turns` picks by
    /// which of the places they run in. So many samples have been `played` before it. `skips` is as in [`Moving::turn`].
    pub fn turn(
        &mut self,
        parts: &mut Parts,
        turns: impl Fn(usize) -> bool,
        played: i64,
        skips: bool,
    ) {
        for (node, next) in self.inside.iter_mut().zip(&mut parts.inside) {
            if !turns(node.place) {
                continue;
            }
            for (setting, next) in node.settings.iter_mut().zip(&mut next.settings) {
                setting.moving.turn(&mut next.moving, played, skips);
            }
            std::mem::swap(&mut node.list, &mut next.list);
        }
    }

    /// The nodes in it begin in a song that's playing already.
    pub fn begin_afresh(&mut self) {
        let settings = self.inside.iter_mut().flat_map(|node| &mut node.settings);
        settings.for_each(|setting| setting.moving.begin_afresh());
    }

    /// One setting of one of the nodes in it.
    pub fn setting(&mut self, node: usize, setting: usize) -> Option<&mut Moving> {
        let setting = self.inside.get_mut(node)?.settings.get_mut(setting)?;
        Some(&mut setting.moving)
    }

    /// How many controls leave it.
    pub fn leaving(&self) -> usize {
        self.leaving.len()
    }

    /// No voice plays any more.
    pub fn is_silent(&self) -> bool {
        !self.voices.all.iter().any(|v| v.on) && self.rest.iter().all(|x| *x == [0.0; 2])
    }

    fn find_notes(&mut self, settings: &[Moving], place: &Place, around: &Around) {
        let scores = around.scores;
        // A note's age never jumps, so what it's counted from moves with the song.
        if place.stands || place.stretches().iter().any(|s| s.jumped_from.is_some()) {
            let by = place.beat - self.beat;
            self.voices.all.iter_mut().for_each(|v| v.began += by);
        }
        self.beat = place.beat + place.each * BLOCK as f64;
        let mut rules = self.own.rules(settings, around.rate);
        // A knob can ask for more than there's room for, until the plan with more room comes.
        rules.voices = rules.voices.min(self.voices.all.len() - SPARE);
        let (leaves, left) = (self.leaves, self.left);
        let (voices, song) = (&mut self.voices, (place.beat, place.each));
        let (keys, beside) = (&self.keys, &self.beside);
        let rate = around.rate.0 as f64;
        let by = |key: u8| {
            let each = beside.iter().map(|&i| around.chokes[i].by(key));
            each.fold(0, |all, one| all | one)
        };
        let is_mono = rules.play == Play::Mono;
        let cutting = Cutting {
            keys,
            chokes: &by,
            mono: is_mono.then_some(rules.lowest..=rules.highest),
            boxes: beside.len(),
        };
        let cutting = Some(&cutting).filter(|_| is_mono || !beside.is_empty());
        // All that a tick's notes choke goes first, so that their order makes no difference. Where the song starts or
        // goes back, a block has every note that's held there, so they're gone through once for all of the ticks.
        let ticks = &mut self.ticks;
        ticks.clear();
        if !beside.is_empty() {
            scores.block(place, around.time, rate, None, |event| {
                if let Event::Begins(begins) = &event {
                    chokes::add(ticks, begins.written.at, by(begins.note.key));
                }
            });
        }
        let full = !beside.is_empty() && ticks.len() == ticks.capacity();
        let mut ticks = ticks.iter().peekable();
        scores.block(place, around.time, rate, cutting, |event| {
            if let Event::Begins(begins) = &event {
                if let Some((_, groups)) = ticks.next_if(|(tick, _)| *tick == begins.written.at) {
                    voices.choke(begins, *groups, keys);
                } else if full && ticks.peek().is_none() {
                    // More ticks than there's room for: these notes each choke for themselves.
                    voices.choke(begins, by(begins.note.key), keys);
                }
            }
            if let Event::Turns(turned) = &event {
                voices.end_by(turned.sample, |note| {
                    turned.ends(&scores, note, around.time, rate)
                });
            }
            match &event {
                // It has still ended those in its groups, above.
                Event::Begins(begins) if begins.cut_off => {}
                // Another box plays it. In Mono and Legato it ends what sounds here.
                Event::Begins(begins) if left || leaves && begins.new => {
                    voices.make_way(begins, &rules)
                }
                _ => voices.take(event, &rules, song),
            }
        });
        self.voices.slide(&rules);
        self.find_tried(&rules, place, rate);
    }

    /// The notes that are tried and begin with this block.
    fn find_tried(&mut self, rules: &Rules, place: &Place, rate: f64) {
        self.voices.end_long_tried(rate);
        self.follows_tried &= place.stands;
        for tried in &mut self.tried {
            let Some((tried, is_let_go)) = tried.take() else {
                continue;
            };
            if self.voices.begin_tried(&tried, rules, place.beat) {
                self.follows_tried |= place.stands;
            }
            if is_let_go {
                self.voices.let_go_of_tried(Some(tried.number), false);
            }
        }
    }

    /// Somebody tries this note, from the next block on. It's in no plan, and plays beside what is. If more come for one block
    /// than it plays at once, the last ones aren't heard.
    pub fn tries(&mut self, note: Tried) {
        if let Some(room) = self.tried.iter_mut().find(|room| room.is_none()) {
            *room = Some((note, false));
        }
    }

    /// The one with this number is let go, or all of them. `cut`: it also ends if it plays to the end of its sound.
    pub fn lets_go_of_tried(&mut self, number: Option<u64>, cut: bool) {
        for (tried, is_let_go) in self.tried.iter_mut().flatten() {
            *is_let_go |= number.is_none_or(|number| tried.number == number);
        }
        self.voices.let_go_of_tried(number, cut);
    }

    /// Moves every voice on, and frees those that are over.
    fn finish(&mut self, to_the_end: bool) {
        let (late, samples, fade) = (self.late as i64, self.voices.late, self.voices.fade);
        for (group, voices) in self.groups.iter().zip(self.voices.all.chunks_mut(V)) {
            let (over, now) = (group.loudness.over(), group.loudness.now());
            for (v, voice) in voices.iter_mut().enumerate().filter(|(_, v)| v.on) {
                let over = voice.blocks >= late && over.0[v];
                voice.blocks += 1;
                voice.now = now.0[v] * voice.loud.to;
                // One that has been let go stays let go, whatever `until` is turned to.
                let held = voice.rings || voice.ends > voice.next();
                voice.rings = held && to_the_end && !voice.cut && !group.stays.0[v];
                if to_the_end && !voice.is_taken() && group.is_done(v) {
                    // Everything it has to play has been played. What a filter still gives fades with it.
                    voice.fade_from(voice.next());
                }
                voice.on = !over && voice.left(voice.next() - 1 - samples, fade) > 0.0;
            }
        }
        self.voices.now += BLOCK as i64;
    }
}

impl Own {
    pub fn new(is: &Def) -> Result<Own, String> {
        let at = |id: &str| {
            let found = is.settings.iter().position(|s| s.id == id);
            found.ok_or_else(|| format!("{} has no setting \"{id}\"", is.name))
        };
        Ok(Own {
            voices: at("voices")?,
            play: at("play")?,
            glide: at("glide")?,
            until: at("until")?,
            lowest: at("lowest")?,
            highest: at("highest")?,
            velocity: at("velocity")?,
            attack: at("attack")?,
            decay: at("decay")?,
            sustain: at("sustain")?,
            release: at("release")?,
        })
    }

    fn rules(&self, settings: &[Moving], rate: SampleRate) -> Rules {
        let at = |i: usize| settings[i].end();
        Rules {
            voices: at(self.voices).round().max(1.0) as usize,
            lowest: at(self.lowest),
            highest: at(self.highest),
            velocity: at(self.velocity) / 100.0,
            play: Play::at(at(self.play)),
            // Its shortest means none.
            glide: match at(self.glide) {
                ms if ms > 0.1 => ms as f64 * rate.0 as f64 / 1000.0,
                _ => 0.0,
            },
            to_the_end: Until::at(at(self.until)) == Until::TheEnd,
        }
    }

    fn shape(&self, settings: &[Moving]) -> Shape {
        let at = |i: usize| settings[i].end();
        Shape {
            attack: at(self.attack),
            decay: at(self.decay),
            sustain: (
                settings[self.sustain].start() / 100.0,
                at(self.sustain) / 100.0,
            ),
            release: at(self.release),
        }
    }
}

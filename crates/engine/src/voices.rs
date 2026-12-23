//! The voices of a Notes box: which one plays each note, and when it's over.
//!
//! A voice runs in blocks of its own, counted from the exact sample its note starts on. So its nodes never see a note
//! begin partway through a block. What it gives is put in the right place when the voices are added together.
use crate::score::{Begins, Ends, Event, Written};
use kit::BLOCK;
use kit::notes::Play;
use legato::{Held, Legato};
use line::Line;

mod legato;
pub(crate) mod line;

#[cfg(test)]
mod tests;

/// How many voices there are beyond those the box is set to. A new note takes one of these while an old one still fades.
pub(crate) const SPARE: usize = 8;

const NEVER: i64 = i64::MAX;

/// TRIAL (never into main): one note as a box really played it, in samples since the box began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrialSound {
    /// How many voices the box is set to, which says which box it is.
    pub voices: usize,
    pub key: u8,
    pub velocity: u8,
    pub starts: i64,
    /// When it's let go or begins to fade, whichever comes first.
    pub ends: i64,
}

thread_local! {
    static TRIAL: std::cell::RefCell<Option<Vec<TrialSound>>> = const { std::cell::RefCell::new(None) };
}

/// TRIAL: from now on, notes that are played on this thread are written down.
pub fn trial_listen() {
    TRIAL.set(Some(vec![]));
}

/// TRIAL: what was written down, and no more from here on.
pub fn trial_heard() -> Vec<TrialSound> {
    TRIAL.take().unwrap_or_default()
}

fn trial_begins(begins: &Begins, rules: &Rules, (starts, ends): (i64, i64)) -> usize {
    TRIAL.with_borrow_mut(|all| {
        let Some(all) = all else { return usize::MAX };
        all.push(TrialSound {
            voices: rules.voices,
            key: begins.note.key,
            velocity: begins.note.velocity,
            starts,
            ends,
        });
        all.len() - 1
    })
}

fn trial_ends(voice: &Voice) {
    TRIAL.with_borrow_mut(|all| {
        if let Some(sound) = all.as_mut().and_then(|all| all.get_mut(voice.trial)) {
            sound.ends = voice.ends.min(voice.taken);
        }
    });
}

/// One voice. Its times are in samples, on the box's own clock.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Voice {
    /// Something still sounds. If not, the rest is what the last note left.
    pub on: bool,
    pub starts: i64,
    /// When it's let go.
    pub ends: i64,
    /// When another note took its place, so that it fades. Never, if none has.
    taken: i64,
    /// How many blocks it has played.
    pub blocks: i64,
    /// Which note it is, counted from the first. The newest has the highest.
    pub order: u64,
    /// Which note it plays, or played last.
    pub written: Written,
    /// The beat of the song that its age is counted from.
    pub began: f64,
    /// How many seconds of the note had gone by when it began to sound.
    pub since: f64,
    pub key: f32,
    /// Its key, and the way there if it glides. It changes at the start of a block, and only in Legato.
    pub pitch: Line,
    /// From 0 to 1.
    pub velocity: f32,
    /// How loud that makes it.
    pub loud: Line,
    /// It plays to the end of its sound, so letting it go changes nothing.
    pub rings: bool,
    /// The song jumped or stopped, so it's let go whatever it does.
    pub cut: bool,
    /// Its track has begun afresh since, so it rings out whatever plan comes.
    apart: bool,
    /// Only while another plan takes over: the note it plays isn't there any more.
    gone: bool,
    /// How loud it was at the end of its last block.
    pub now: f32,
    /// Where its random numbers come from.
    pub seed: u32,
    /// TRIAL: which of the notes that are written down it is.
    trial: usize,
}

/// The box's settings that decide which notes play, and how loud.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rules {
    pub voices: usize,
    pub lowest: f32,
    pub highest: f32,
    /// How much a soft note is softer, from 0 to 1.
    pub velocity: f32,
    pub play: Play,
    /// How many samples the pitch takes from one note to the next. 0 means it doesn't glide.
    pub glide: f64,
    /// Notes play to the end of their sound.
    pub to_the_end: bool,
}

impl Rules {
    /// How loud a note played this hard is.
    fn loudness(&self, velocity: f32) -> f32 {
        1.0 - self.velocity * (1.0 - velocity * velocity)
    }
}

/// The last note that began, for the next one to glide from.
#[derive(Clone, Copy)]
struct Last {
    pitch: Line,
    starts: i64,
    /// Where it glided from itself. The other notes of its chord do too.
    from: Option<f32>,
}

pub(crate) struct Voices {
    pub all: Box<[Voice]>,
    /// The sample at the start of this block.
    pub now: i64,
    /// How many samples a voice that's taken takes to fade.
    pub fade: i64,
    /// How many samples late what they give leaves the box.
    pub late: i64,
    notes: u64,
    /// None once the song has jumped: the first note after that doesn't glide.
    last: Option<Last>,
    legato: Legato,
}

impl Voice {
    const FREE: Voice = Voice {
        on: false,
        starts: 0,
        ends: 0,
        taken: NEVER,
        blocks: 0,
        order: 0,
        written: Written::NOWHERE,
        began: 0.0,
        since: 0.0,
        key: 60.0,
        pitch: Line::still(60.0),
        velocity: 0.0,
        loud: Line::still(0.0),
        rings: false,
        cut: false,
        apart: false,
        gone: false,
        now: 0.0,
        seed: 0,
        trial: usize::MAX,
    };

    /// The first sample of its next block.
    pub fn next(&self) -> i64 {
        self.starts + self.blocks * BLOCK as i64
    }

    /// The sample of the engine's block that its own blocks begin on.
    pub fn offset(&self) -> usize {
        self.starts.rem_euclid(BLOCK as i64) as usize
    }

    /// Whether the key is down in its next block, for a node that's this many blocks late. It always is in the first.
    pub fn held(&self, late: usize) -> bool {
        let block = self.blocks - late as i64;
        block == 0
            || (block > 0 && (self.rings || self.starts + block * (BLOCK as i64) < self.ends))
    }

    /// Fades from this sample on.
    pub fn fade_from(&mut self, at: i64) {
        // What it has given already can't be faded, and one that hasn't begun needn't be heard at all.
        self.taken = at.max(self.next());
        self.on = self.starts < at;
    }

    pub fn is_taken(&self) -> bool {
        self.taken != NEVER
    }

    /// How much is left of it at one of its samples, if it has been taken.
    pub fn left(&self, sample: i64, fade: i64) -> f32 {
        if !self.is_taken() {
            return 1.0;
        }
        (1.0 - (sample + 1 - self.taken) as f32 / fade as f32).clamp(0.0, 1.0)
    }
}

/// How many notes at once there's room for when there has to be room for this many.
pub(crate) fn room_for(most: usize) -> usize {
    (most + SPARE).next_multiple_of(8) - SPARE
}

impl Voices {
    /// Enough of them for this many notes at once, in whole groups of eight.
    pub fn new(most: usize, fade: usize) -> Self {
        let count = room_for(most) + SPARE;
        Voices {
            all: vec![Voice::FREE; count].into(),
            now: 0,
            fade: fade.max(1) as i64,
            late: 0,
            notes: 0,
            last: None,
            legato: Legato::new(),
        }
    }

    /// Another plan takes over at this sample of the block, and says when each note ends that still sounds then. One that's
    /// let go already stays so. One that isn't there any more fades, also if only its tail is left, unless its track has begun afresh since.
    pub fn end_by(&mut self, sample: usize, ends: impl Fn(&Written) -> Ends) {
        let (now, at) = (self.now, self.now + sample as i64);
        let ends = |note: &Written| match ends(note) {
            Ends::At(ends) => Some((now + ends).max(at).max(note.least)),
            Ends::Gone => None,
        };
        // Which note a voice plays is told by those that are still held, so first the voices.
        for voice in self.all.iter_mut().filter(|v| v.on) {
            let ends = ends(&self.legato.plays(voice, at));
            voice.gone = ends.is_none() && !voice.apart;
            if voice.ends > at {
                voice.ends = ends.unwrap_or(at);
            }
        }
        self.legato.end_by(at, ends);
        for voice in self.all.iter_mut().filter(|v| v.on) {
            if let Some(ends) = self.legato.ends(voice) {
                voice.ends = ends;
                // In Legato, an older one may still be held.
                voice.gone &= ends <= at;
            }
            if std::mem::take(&mut voice.gone) && !voice.is_taken() {
                // Only that: letting it go as well would begin its release at the edge of a block, before the plan takes over.
                voice.fade_from(at);
            }
        }
    }

    /// Does what happens in this block. `beat` is the song's beat at its first sample, and `each` how many beats a sample
    /// lasts.
    pub fn take(&mut self, event: Event, rules: &Rules, (beat, each): (f64, f64)) {
        match event {
            Event::Back(at) | Event::Afresh(at) => {
                let afresh = matches!(event, Event::Afresh(_));
                let at = self.now + at as i64;
                for voice in self.all.iter_mut() {
                    voice.ends = voice.ends.min(at);
                    (voice.cut, voice.rings) = (true, false);
                    voice.apart |= afresh;
                }
                self.legato.let_go(at);
                self.last = None;
            }
            // The box does this one with `end_by`, because it knows the plan.
            Event::Turns(_) => {}
            Event::Begins(begins) => {
                let key = begins.note.key as f32;
                if key >= rules.lowest && key <= rules.highest {
                    self.begin(&begins, rules, beat + each * begins.sample as f64);
                }
            }
        }
    }

    /// A note begins in the box that has taken this one's place. If only one can sound at once, it ends all of these.
    pub fn make_way(&mut self, begins: &Begins, rules: &Rules) {
        let key = begins.note.key as f32;
        if rules.play == Play::Poly || key < rules.lowest || key > rules.highest {
            return;
        }
        let at = self.now + begins.sample as i64;
        for voice in self.all.iter_mut().filter(|v| v.on && !v.is_taken()) {
            voice.fade_from(at);
        }
    }

    fn begin(&mut self, begins: &Begins, rules: &Rules, beat: f64) {
        let starts = self.now + begins.sample as i64;
        let key = begins.note.key as f32;
        let velocity = begins.note.velocity as f32 / 127.0;
        let held = Held {
            begins: starts,
            ends: self.now + begins.ends,
            written: begins.written.counted_from(self.now),
            key,
            velocity,
        };
        let legato = &mut self.legato;
        if rules.play == Play::Legato
            && let Some(voice) = self.all.iter_mut().find(|v| legato.slides(v, starts))
        {
            voice.ends = voice.ends.max(held.ends);
            legato.add(held);
            return;
        }
        let playing = self.all.iter().filter(|v| v.on && !v.is_taken()).count();
        let most = if rules.play == Play::Poly {
            rules.voices
        } else {
            1
        };
        for _ in most..playing + 1 {
            self.make_room(starts);
        }
        self.notes += 1;
        self.legato.begin(self.notes, held);
        // The rest of a note that began earlier is past its glide.
        let from = match self.last {
            Some(last) if last.starts == starts => last.from,
            Some(last) if begins.since == 0.0 => Some(last.pitch.at(starts)),
            _ => None,
        };
        let pitch = match from {
            Some(from) if rules.play != Play::Legato => Line::new(from, key, starts, rules.glide),
            _ => Line::still(key),
        };
        self.last = Some(Last {
            pitch,
            starts,
            from,
        });
        let voice = Voice {
            on: true,
            starts,
            ends: held.ends,
            order: self.notes,
            written: held.written,
            began: beat - begins.gone,
            since: begins.since,
            key,
            pitch,
            velocity,
            loud: Line::still(rules.loudness(velocity)),
            rings: rules.to_the_end,
            seed: begins.seed,
            trial: trial_begins(begins, rules, (starts, held.ends)),
            ..Voice::FREE
        };
        let free = self.all.iter().position(|v| !v.on);
        if let Some(free) = free.or_else(|| self.nearest_to_silent()) {
            trial_ends(&self.all[free]);
            self.all[free] = voice;
        }
    }

    /// Fades the voices whose key is in one of these choke groups, each a bit of `chokes`. `groups` has the group of every
    /// key. The notes that are written on the same tick play together, so call it before any of those begins.
    pub fn choke(&mut self, begins: &Begins, chokes: u32, groups: &[u8; 128]) {
        let at = self.now + begins.sample as i64;
        for voice in self.all.iter_mut().filter(|v| v.on && !v.is_taken()) {
            let note = self.legato.plays(voice, at);
            let group = groups[note.key as usize & 127];
            if group > 0 && chokes >> group & 1 == 1 && note.at != begins.written.at {
                voice.fade_from(at);
            }
        }
    }

    /// Before every block, once its notes are known: in Legato, the voice goes to the note that's held now.
    pub fn slide(&mut self, rules: &Rules) {
        self.all.iter().for_each(trial_ends);
        for voice in self.all.iter_mut().filter(|v| v.on && !v.is_taken()) {
            self.legato.slide(voice, rules, self.fade);
            // The next note glides from where this one has got to, whatever `play` is by then.
            if let Some(last) = self.last.as_mut().filter(|_| voice.order == self.notes) {
                last.pitch = voice.pitch;
            }
        }
    }

    /// Fades the voice that will be missed least: one that was let go, the quietest first, or else the oldest.
    fn make_room(&mut self, at: i64) {
        // How loud it is only counts once it's let go.
        let rank = |v: &Voice| (v.ends > at, if v.ends > at { 0.0 } else { v.now });
        let playing = self.all.iter_mut().filter(|v| v.on && !v.is_taken());
        let least = playing.min_by(|a, b| {
            let ((a_held, a_loud), (b_held, b_loud)) = (rank(a), rank(b));
            let first = a_held.cmp(&b_held).then(a_loud.total_cmp(&b_loud));
            first.then(a.order.cmp(&b.order))
        });
        if let Some(voice) = least {
            voice.fade_from(at);
        }
    }

    /// When all of the spare ones are still fading, one of them has to be cut off.
    fn nearest_to_silent(&self) -> Option<usize> {
        let loud = |v: &Voice| v.now * v.left(v.next() - self.late, self.fade);
        let taken = (self.all.iter().enumerate()).filter(|(_, v)| v.is_taken());
        let least = taken.min_by(|(_, a), (_, b)| {
            let first = loud(a).total_cmp(&loud(b));
            first.then(a.order.cmp(&b.order))
        });
        least.map(|(i, _)| i)
    }

    /// Which voice plays the newest note, or played it last.
    pub fn newest(&self) -> Option<usize> {
        let newest = (0..self.all.len()).max_by_key(|&i| self.all[i].order)?;
        (self.all[newest].order > 0).then_some(newest)
    }
}

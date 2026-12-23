//! The notes that one voice slides between while Legato plays, for as long as each is held.
use super::{Rules, Voice, line::Line};
use kit::BLOCK;
use time::Ticks;

/// How many can be held at once. One more, and the oldest is forgotten.
const MOST: usize = 128;

/// One held note.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Held {
    pub begins: i64,
    pub ends: i64,
    pub written: Ticks,
    pub key: f32,
    pub velocity: f32,
}

pub(crate) struct Legato {
    /// In the order they began.
    notes: Vec<Held>,
    /// The voice that plays them, by its `order`.
    voice: u64,
}

impl Legato {
    pub fn new() -> Self {
        Legato {
            notes: Vec::with_capacity(MOST),
            voice: 0,
        }
    }

    /// A new voice plays this note, and nothing else is held.
    pub fn begin(&mut self, voice: u64, note: Held) {
        self.notes.clear();
        self.notes.push(note);
        self.voice = voice;
    }

    /// Every note is let go.
    pub fn let_go(&mut self, at: i64) {
        self.notes.iter_mut().for_each(|n| n.ends = n.ends.min(at));
    }

    /// Another plan says when each of them ends. `None` for one that isn't there any more: it's let go.
    pub fn end_by(&mut self, at: i64, ends: impl Fn(f32, Ticks) -> Option<i64>) {
        for note in self.notes.iter_mut().filter(|n| n.ends > at) {
            note.ends = ends(note.key, note.written).map_or(at, |ends| ends.max(at));
        }
    }

    /// When the last of them ends, if this voice plays them.
    pub fn ends(&self, voice: &Voice) -> Option<i64> {
        let plays = voice.order == self.voice;
        self.notes.iter().map(|n| n.ends).max().filter(|_| plays)
    }

    /// Whether this voice plays a note that's still held as another begins. One that ends right there isn't.
    pub fn slides(&self, voice: &Voice, begins: i64) -> bool {
        let plays = voice.on && !voice.is_taken() && voice.order == self.voice;
        plays && self.notes.iter().any(|n| n.ends > begins)
    }

    pub fn add(&mut self, note: Held) {
        if self.notes.len() == MOST {
            self.notes.remove(0);
        }
        self.notes.push(note);
    }

    /// The key a voice plays from this sample on, and the running tick that's written on. Every note that begins before it
    /// has to be known. The voice itself is told only when its next block begins.
    pub fn plays(&self, voice: &Voice, at: i64) -> (f32, Ticks) {
        let held = (self.notes.iter()).rfind(|n| n.ends > at);
        match held.filter(|_| voice.order == self.voice) {
            Some(note) => (note.key, note.written),
            None => (voice.key, voice.written),
        }
    }

    /// Before the voice's next block: it goes to the newest note that's held then, which may be an older one than before.
    pub fn slide(&mut self, voice: &mut Voice, rules: &Rules, fade: i64) {
        if voice.order != self.voice {
            return;
        }
        let at = voice.next();
        self.notes.retain(|n| n.ends > at);
        let Some(now) = self.notes.iter().rfind(|n| n.begins <= at) else {
            return;
        };
        if (now.key, now.written) == (voice.key, voice.written) {
            return;
        }
        let loud = rules.loudness(now.velocity);
        (voice.key, voice.written, voice.velocity) = (now.key, now.written, now.velocity);
        if voice.blocks == 0 {
            // It began on the same sample as the one before it, so nobody has heard that one.
            (voice.pitch, voice.loud) = (Line::still(now.key), Line::still(loud));
            return;
        }
        voice.pitch = Line::new(voice.pitch.at(at), now.key, at, rules.glide);
        voice.loud = Line::new(voice.loud.at(at), loud, at, (fade as f64).max(BLOCK as f64));
    }
}

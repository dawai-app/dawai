//! What a note is as each block of a voice begins. A node that's late hears it as late, so the last few are kept.
use super::V;
use crate::voices::Voice;
use kit::{BLOCK, Which, Wide};

#[derive(Clone, Copy)]
pub(crate) struct Told {
    pub number: Wide<V>,
    pub velocity: Wide<V>,
    /// Both from the start of the block to its end.
    pub pitch: (Wide<V>, Wide<V>),
    pub loud: (Wide<V>, Wide<V>),
}

impl Told {
    pub const NOTHING: Told = Told {
        number: Wide::ZERO,
        velocity: Wide::ZERO,
        pitch: (Wide::ZERO, Wide::ZERO),
        loud: (Wide::ZERO, Wide::ZERO),
    };

    pub fn new(voices: &[Voice; V]) -> Self {
        let end = |v: &Voice| v.next() + BLOCK as i64;
        Told {
            number: Wide(voices.map(|v| v.key)),
            velocity: Wide(voices.map(|v| v.velocity)),
            pitch: (
                Wide(voices.map(|v| v.pitch.at(v.next()))),
                Wide(voices.map(|v| v.pitch.at(end(&v)))),
            ),
            loud: (
                Wide(voices.map(|v| v.loud.at(v.next()))),
                Wide(voices.map(|v| v.loud.at(end(&v)))),
            ),
        }
    }

    /// The same, but these voices are as another says.
    fn with(&self, which: Which<V>, other: &Told) -> Told {
        let both = |(a, b): (Wide<V>, Wide<V>), (c, d)| (which.pick(c, a), which.pick(d, b));
        Told {
            number: which.pick(other.number, self.number),
            velocity: which.pick(other.velocity, self.velocity),
            pitch: both(self.pitch, other.pitch),
            loud: both(self.loud, other.loud),
        }
    }
}

/// The newest first. A voice that begins has never been told anything else.
pub(super) fn tell(all: &mut [Told], now: Told, new: Which<V>) {
    all.rotate_right(1);
    all[0] = now;
    if new.any() {
        for told in &mut all[1..] {
            *told = told.with(new, &now);
        }
    }
}

//! The newest note, for a node outside a Notes box.
use crate::place::{Both, Place};
use crate::score::{Begins, Ends, Event, Scores};
use kit::engine::mix;
use kit::{BLOCK, Io, Value, Which, Wide};
use time::TimeMap;

#[derive(Default)]
pub(crate) struct Newest {
    /// How many samples have been played.
    now: i64,
    note: Option<Begins>,
    /// When it's let go.
    ends: i64,
    started: bool,
}

impl Newest {
    /// Finds what begins in the next block.
    pub fn next(&mut self, scores: Scores, place: &Place, time: Both<&TimeMap>, rate: f64) {
        let Newest {
            now,
            note,
            ends,
            started,
        } = self;
        *now += BLOCK as i64;
        *started = false;
        scores.block(place, time, rate, |event| match event {
            Event::Back(at) => *ends = (*ends).min(*now + at as i64),
            Event::Turns(turned) => {
                // What was let go already stays so.
                let sounds = note.filter(|_| *ends > *now + turned.sample as i64);
                let Some(Begins { note, written, .. }) = sounds else {
                    return;
                };
                let by = turned.ends(scores.now, note.key, written, time.now, rate);
                *ends = match by {
                    Ends::At(at) => *now + at.max(turned.sample as i64),
                    Ends::Gone => *now + turned.sample as i64,
                };
            }
            Event::Begins(begins) => {
                (*note, *started) = (Some(begins), true);
                *ends = *now + begins.ends;
            }
        });
    }

    /// What the node is told of it. `node` is where that node's random numbers come from.
    pub fn tell(&self, io: &mut Io<1>, node: u32) {
        let Some(Begins {
            note, seed, since, ..
        }) = self.note
        else {
            return;
        };
        let key = Wide([note.key as f32]);
        io.note.number = key;
        io.note.pitch = Value::sliding(key, key);
        io.note.velocity = Wide([note.velocity as f32 / 127.0]);
        io.note.held = Which([self.now < self.ends]);
        io.note.luck = Wide([luck(node, seed)]);
        io.note.since = [since];
        io.started = Which([self.started]);
    }
}

/// A random number from 0 to 1 that stays the same for a whole note.
pub(crate) fn luck(owner: u32, note: u32) -> f32 {
    mix(owner, note) as f32 / u32::MAX as f32
}

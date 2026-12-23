//! The newest note, for a node outside a Notes box.
use crate::place::Place;
use crate::score::{Begins, Event, Score};
use kit::engine::mix;
use kit::{BLOCK, Io, Value, Which, Wide};
use std::sync::Arc;
use time::TimeMap;

pub(crate) struct Newest {
    score: Arc<Score>,
    /// How many samples have been played.
    now: i64,
    note: Option<Begins>,
    /// When it's let go.
    ends: i64,
    started: bool,
}

impl Newest {
    pub fn new(score: Arc<Score>) -> Self {
        Newest {
            score,
            now: 0,
            note: None,
            ends: 0,
            started: false,
        }
    }

    /// Finds what begins in the next block.
    pub fn next(&mut self, place: &Place, time: &TimeMap, rate: f64) {
        let Newest {
            score,
            now,
            note,
            ends,
            started,
        } = self;
        *now += BLOCK as i64;
        *started = false;
        score.block(place, time, rate, |event| match event {
            Event::Back(at) => *ends = (*ends).min(*now + at as i64),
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

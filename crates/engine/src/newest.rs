//! The newest note, for a node outside a Notes box.
use crate::place::{Place, Times};
use crate::score::{Begins, Ends, Event, Scores};
use crate::voices::tried::{LONGEST, Tried};
use kit::engine::mix;
use kit::{BLOCK, Io, Value, Which, Wide};

#[derive(Default)]
pub(crate) struct Newest {
    /// How many samples have been played.
    now: i64,
    note: Option<Begins>,
    /// When it's let go.
    ends: i64,
    started: bool,
    /// How many samples of the song that come next it has had already, because its node runs later than it did.
    had: i64,
    /// One began in what its node has left out, because it runs earlier than it did.
    missed: bool,
    /// While the song stands still, it's told of the newest note that somebody tries, and not of the song's.
    tried: Option<Hears>,
}

/// A note that somebody tries.
struct Hears {
    note: Tried,
    /// Its first sample. Nothing before the first block.
    starts: Option<i64>,
    started: bool,
    let_go: bool,
}

impl Newest {
    /// Finds what begins in the next block.
    pub fn next(&mut self, scores: Scores, place: &Place, time: &Times, rate: f64) {
        self.now += BLOCK as i64;
        self.tried.take_if(|_| !place.stands);
        if let Some(tried) = &mut self.tried {
            tried.started = tried.starts.is_none();
            let starts = *tried.starts.get_or_insert(self.now);
            tried.let_go |= self.now - starts >= (LONGEST * rate) as i64;
        }
        self.started = std::mem::take(&mut self.missed);
        let (now, had) = (self.now, self.had);
        self.had = (had - BLOCK as i64).max(0);
        scores.block(place, time, rate, None, |event| {
            if event.sample() as i64 >= had {
                self.take(event, now, &scores, time, rate);
            }
        });
    }

    /// Its node runs this many samples later than it did, or earlier. `block` gives the song's place in a block that starts
    /// so many samples before the next one. What began in samples that are left out begins now.
    pub fn moves(
        &mut self,
        by: i64,
        scores: Scores,
        block: impl Fn(i64) -> Option<Place>,
        time: &Times,
        rate: f64,
    ) {
        self.ends += by;
        self.note = (self.note.take()).map(|note| Begins {
            written: note.written.counted_from(by),
            ..note
        });
        let had = self.had + by;
        self.had = had.max(0);
        let next = self.now + BLOCK as i64;
        let mut left = -had;
        while left > 0 {
            if let Some(place) = block(left) {
                scores.block(&place, time, rate, None, |event| {
                    if (event.sample() as i64) < left {
                        self.missed |= matches!(event, Event::Begins(_));
                        self.take(event, next - left, &scores, time, rate);
                    }
                });
            }
            left -= BLOCK as i64;
        }
    }

    /// What happens in the block that starts at `now`.
    fn take(&mut self, event: Event, now: i64, scores: &Scores, time: &Times, rate: f64) {
        let Newest {
            note,
            ends,
            started,
            ..
        } = self;
        match event {
            Event::Back(at) | Event::Afresh(at) => *ends = (*ends).min(now + at as i64),
            Event::Turns(turned) => {
                // What was let go already stays so.
                let sounds = note.as_ref().filter(|_| *ends > now + turned.sample as i64);
                let Some(Begins { written, .. }) = sounds else {
                    return;
                };
                let turns = now + turned.sample as i64;
                *ends = match turned.ends(scores, written, time, rate) {
                    Ends::At(at) => (now + at).max(turns).max(written.least),
                    Ends::Gone => turns,
                };
            }
            Event::Begins(begins) => {
                let written = begins.written.counted_from(now);
                (*note, *started) = (Some(Begins { written, ..begins }), true);
                *ends = now + begins.ends;
            }
        }
    }

    /// Somebody tries this note, from the next block on. It counts for as long as the song stands still.
    pub fn tries(&mut self, note: Tried) {
        self.tried = Some(Hears {
            note,
            starts: None,
            started: false,
            let_go: false,
        });
    }

    /// The one with this number is let go, or whichever there is.
    pub fn lets_go_of_tried(&mut self, number: Option<u64>) {
        if let Some(tried) = &mut self.tried {
            tried.let_go |= number.is_none_or(|number| tried.note.number == number);
        }
    }

    /// What the node is told of it. `node` is where that node's random numbers come from.
    pub fn tell(&self, io: &mut Io<1>, node: u32) {
        if let Some(tried) = &self.tried {
            let key = Wide([tried.note.key as f32]);
            io.note.number = key;
            io.note.pitch = Value::sliding(key, key);
            io.note.velocity = Wide([tried.note.velocity as f32 / 127.0]);
            io.note.held = Which([tried.started || !tried.let_go]);
            io.note.luck = Wide([luck(node, tried.note.seed())]);
            io.note.since = [0.0];
            io.started = Which([tried.started]);
            return;
        }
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

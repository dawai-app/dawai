//! Volume: how loud a person wants to hear dawai here. It's only for what goes to the device, and never in the song.
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// It never gets louder faster than this, in dB a second. It's a limit and not a ramp, so nobody gets past it by asking
/// again and again.
const RISES: f32 = 30.0;
/// How long it takes to get quieter: at once, but for a click.
const FALLS: f32 = 0.005; // seconds
/// Below this it's off, in dB. From off it gets up to here as fast as it falls.
pub(crate) const LOWEST: f32 = -60.0;

/// What's wanted, in dB from the song's own level. Whoever has this can set it, from any thread.
#[derive(Clone)]
pub(crate) struct Wanted(Arc<AtomicU32>);

impl Wanted {
    pub fn new(db: f32) -> Wanted {
        Wanted(Arc::new(AtomicU32::new(within(db).to_bits())))
    }

    pub fn set(&self, db: f32) {
        self.0.store(within(db).to_bits(), Relaxed);
    }

    /// From [`LOWEST`] to 0, or endlessly below that when it's off.
    pub fn db(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
}

/// Never above the song's own level. What isn't a number is silent.
fn within(db: f32) -> f32 {
    match db {
        db if db >= LOWEST => db.min(0.0),
        _ => f32::NEG_INFINITY,
    }
}

fn times(db: f32) -> f32 {
    10_f32.powf(db / 20.0)
}

/// What's heard of it. It's with the voice, so it lives as long as dawai does: another device, another player or a rest
/// never makes it begin elsewhere.
pub(crate) struct Volume {
    wanted: Wanted,
    /// What the sound is multiplied by now.
    now: f32,
    /// Where it was going when it was last asked.
    to: f32,
    /// How much it falls with each sample, and for how many more.
    falls: f32,
    left: u32,
}

/// Where it goes during the samples a device asks for at once.
pub(crate) struct Goes {
    to: f32,
    lowest: f32,
    /// What it's multiplied by with each sample while it rises, and what's added until it's at the lowest.
    up: f32,
    begins: f32,
}

impl Volume {
    pub fn new(wanted: Wanted) -> Volume {
        let now = times(wanted.db());
        Volume {
            wanted,
            now,
            to: now,
            falls: 0.0,
            left: 0,
        }
    }

    pub fn goes(&mut self, rate: u32) -> Goes {
        let (to, lowest) = (times(self.wanted.db()), times(LOWEST));
        let falls = (FALLS * rate as f32).max(1.0);
        if to != self.to {
            self.to = to;
            self.falls = (self.now - to) / falls;
            self.left = falls as u32;
        }
        Goes {
            to,
            lowest,
            up: times(RISES / rate as f32),
            begins: lowest / falls,
        }
    }

    /// What the next sample is multiplied by.
    pub fn next(&mut self, goes: &Goes) -> f32 {
        let Goes {
            to,
            lowest,
            up,
            begins,
        } = *goes;
        if self.now > to {
            self.left = self.left.saturating_sub(1);
            self.now = match self.left {
                0 => to,
                _ => (self.now - self.falls).max(to),
            };
        } else if self.now < to {
            let next = match self.now < lowest {
                true => (self.now + begins).min(lowest),
                false => self.now * up,
            };
            self.now = next.min(to);
        }
        self.now
    }
}

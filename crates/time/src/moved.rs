//! A tempo that someone moves while the song plays. It goes by the running clock, so it's the same wherever the song goes.
use crate::map::{TICKS_A_SECOND, Tempo};
use crate::*;

/// From one tempo to another in a line, and then it stays there. Its seconds count from where it begins, and its ticks are
/// running ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    /// Where it begins, and from where on it stays as it is. That's the same place if it never glides.
    glides: Tempo,
    stays: Tempo,
}

impl Moved {
    /// It begins between two ticks, as a rule. The tempos are in quarter notes a minute.
    pub(crate) fn new(at: f64, (from, to): (f64, f64), until: f64) -> Moved {
        let long = until - at;
        let glides = Tempo {
            at,
            seconds: 0.0,
            bpm: if long > 0.0 { from } else { to },
            slope: if long > 0.0 { (to - from) / long } else { 0.0 },
        };
        let long = long.max(0.0);
        let stays = Tempo {
            at: at + long,
            seconds: glides.seconds_after(long),
            bpm: to,
            slope: 0.0,
        };
        Moved { glides, stays }
    }

    /// The same from another place on, on its way to the same tempo by the same tick.
    pub(crate) fn from(&self, place: f64) -> Moved {
        Moved::new(place, (self.bpm(place), self.stays.bpm), self.stays.at)
    }

    pub(crate) fn counted_from(&self, running: Ticks) -> Moved {
        let less = |tempo: Tempo| Tempo {
            at: tempo.at - running.0 as f64,
            ..tempo
        };
        Moved {
            glides: less(self.glides),
            stays: less(self.stays),
        }
    }

    pub(crate) fn bpm(&self, place: f64) -> f64 {
        if place >= self.stays.at {
            return self.stays.bpm;
        }
        // Before it begins it's as it is there.
        self.glides.bpm + self.glides.slope * (place - self.glides.at).max(0.0)
    }

    pub(crate) fn seconds(&self, place: f64) -> f64 {
        let Moved { glides, stays } = self;
        let gone = place - glides.at;
        if gone < 0.0 {
            return gone / (glides.bpm * TICKS_A_SECOND);
        }
        if place >= stays.at {
            return stays.seconds + stays.seconds_after(place - stays.at);
        }
        // Rounding must never put a place after one that comes later.
        glides.seconds_after(gone).min(stays.seconds)
    }

    /// The running tick at a time, usually between two.
    pub(crate) fn place(&self, seconds: f64) -> f64 {
        let Moved { glides, stays } = self;
        if seconds < 0.0 {
            return glides.at + seconds * glides.bpm * TICKS_A_SECOND;
        }
        if seconds >= stays.seconds {
            return stays.at + stays.ticks_after(seconds - stays.seconds);
        }
        (glides.at + glides.ticks_after(seconds)).min(stays.at)
    }

    pub(crate) fn sample_of(&self, running: i64, samples_a_second: f64) -> i64 {
        TimeMap::sample_at(Seconds(self.seconds(running as f64)), samples_a_second, 0.0)
    }

    /// How long so many ticks last at least, at the fastest it gets.
    pub(crate) fn shortest(&self, ticks: i64) -> f64 {
        ticks as f64 / (self.glides.bpm.max(self.stays.bpm) * TICKS_A_SECOND)
    }

    /// Whether both are in the same place, to within this many seconds, and go on alike from there.
    pub(crate) fn agrees(&self, other: &Moved, [here, there]: [f64; 2], within: f64) -> bool {
        let same = |a: f64, b: f64| (a - b).abs() < 1e-6;
        let arrived = here >= self.stays.at && there >= other.stays.at;
        (self.seconds(here) - self.seconds(there)).abs() < within
            && same(self.stays.bpm, other.stays.bpm)
            && (arrived
                || same(self.stays.at, other.stays.at) && same(self.bpm(here), other.bpm(here)))
    }
}

/// What turns ticks of the song into seconds in one stretch that's played without going back: the song's own tempos, or a moved
/// one. From another start the seconds are others, so only compare those of one.
#[derive(Clone, Copy, Debug)]
pub enum Tempos<'a> {
    Song(&'a TimeMap),
    /// And what to add to a tick there to get the running one.
    Moved(&'a Moved, i64),
}

impl Tempos<'_> {
    pub fn seconds(&self, position: Ticks) -> Seconds {
        match self {
            Tempos::Song(map) => map.seconds(position),
            Tempos::Moved(moved, running) => {
                Seconds(moved.seconds(position.0.saturating_add(*running) as f64))
            }
        }
    }

    pub fn ticks_at_seconds(&self, time: Seconds) -> FineTicks {
        match self {
            Tempos::Song(map) => map.ticks_at_seconds(time),
            Tempos::Moved(moved, running) => FineTicks(moved.place(time.0) - *running as f64),
        }
    }

    /// As [`TimeMap::sample_of`].
    pub fn sample_of(&self, position: Ticks, samples_a_second: f64, part: f64) -> i64 {
        TimeMap::sample_at(self.seconds(position), samples_a_second, part)
    }

    /// As [`TimeMap::first_tick_from`].
    pub fn first_tick_from(&self, sample: i64, samples_a_second: f64, part: f64) -> Ticks {
        // The ticks that round to a sample start half a sample before it. The nearest tick to there
        // is either the first of them or the one before. Asking which sample it rounds to settles
        // that, so this and `sample_of` can't disagree.
        let edge = Seconds((sample as f64 - 0.5 + part) / samples_a_second);
        let tick = self.ticks_at_seconds(edge).nearest();
        if self.sample_of(tick, samples_a_second, part) >= sample {
            return tick;
        }
        Ticks(tick.0.saturating_add(1))
    }
}

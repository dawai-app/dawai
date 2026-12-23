//! Where in the music it is. Always worked out from the beat and never added up, so it's as exact after hours as at the
//! start.
use crate::{BLOCK, Io, Which, Wide};
use std::array::from_fn;

/// A place in the music, for each voice.
#[derive(Clone, Copy, Debug)]
pub struct Clock<const V: usize> {
    /// In beats, at the start of the block.
    pub beat: [f64; V],
    /// How many beats one sample lasts.
    pub each: f64,
}

impl<const V: usize> Clock<V> {
    /// How far through a cycle of this many beats it is at the end of the block, from 0 up to 1.
    pub fn turn(&self, cycle: Wide<V>) -> Wide<V> {
        self.turn_at(BLOCK - 1, cycle)
    }

    /// The same at one sample.
    pub fn turn_at(&self, i: usize, cycle: Wide<V>) -> Wide<V> {
        Wide(from_fn(|v| {
            part((self.beat[v] + self.each * (i + 1) as f64) / cycle.0[v] as f64)
        }))
    }
}

/// From 0 up to 1, and never 1, even after rounding.
fn part(turns: f64) -> f32 {
    let part = turns.rem_euclid(1.0) as f32;
    if part < 1.0 { part } else { 0.0 }
}

/// How far through a cycle something is, when the cycle's length may change. It carries on smoothly then, and never
/// drifts off the beat.
#[derive(Clone, Debug)]
pub struct Turning<const V: usize> {
    /// How far it is ahead of the beat, from the times the length changed.
    shift: [f64; V],
    /// How long the cycle was in the last block. 0 before the first.
    cycle: [f64; V],
}

impl<const V: usize> Default for Turning<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const V: usize> Turning<V> {
    pub fn new() -> Self {
        Turning {
            shift: [0.0; V],
            cycle: [0.0; V],
        }
    }

    /// These voices start again, as if new.
    pub fn clear(&mut self, which: Which<V>) {
        for v in 0..V {
            if which.0[v] {
                (self.shift[v], self.cycle[v]) = (0.0, 0.0);
            }
        }
    }

    /// From 0 up to 1, at the end of the block. `cycle` is in beats. Ask once in every block.
    ///
    /// It starts lined up with the beat, and lines up again when the place jumps. Inside a Notes box it goes by the
    /// note's own age, which never jumps.
    pub fn turn(&mut self, io: &Io<V>, cycle: Wide<V>) -> Wide<V> {
        Wide(from_fn(|v| {
            let (start, now, was) = (io.age.beat[v], cycle.0[v] as f64, self.cycle[v]);
            if was == 0.0 || io.jumped {
                self.shift[v] = 0.0;
            } else if now != was {
                self.shift[v] =
                    (self.shift[v] + (start / was).fract() - (start / now).fract()).rem_euclid(1.0);
            }
            self.cycle[v] = now;
            part((start + io.age.each * BLOCK as f64) / now + self.shift[v])
        }))
    }
}

//! The last stretch of a sound, for echoes and whatever else needs what came before.
use super::between::smooth;
use crate::{Ago, Stereo, Which, Wide};
use std::array::from_fn;

/// Remembers a sound for a while. All its memory is reserved when it's made, so make it in `new`.
#[derive(Clone, Debug)]
pub struct Line<const V: usize> {
    kept: Box<[Stereo<V>]>,
    /// Where the newest one is.
    at: usize,
    /// How many each voice has put in since it was cleared.
    since: [usize; V],
    /// The furthest back that can be asked for.
    longest: usize,
}

impl<const V: usize> Line<V> {
    /// It can go back this many samples, or 1 if that's more.
    pub fn new(longest: usize) -> Self {
        let longest = longest.max(1);
        Line {
            // `between` looks at two more.
            kept: vec![Stereo::SILENCE; longest + 3].into(),
            at: 0,
            since: [0; V],
            longest,
        }
    }

    /// Puts in the next sample.
    pub fn push(&mut self, x: Stereo<V>) {
        self.at += 1;
        if self.at == self.kept.len() {
            self.at = 0;
        }
        self.kept[self.at] = x;
        for since in &mut self.since {
            *since = since.saturating_add(1);
        }
    }

    /// What was put in this many samples ago, the same for every voice. 0 is the newest. Before the first one it's silent.
    pub fn ago(&self, samples: usize) -> Stereo<V> {
        let samples = samples.min(self.longest);
        let x = self.kept[self.place(samples)];
        if self.since.iter().all(|since| samples < *since) {
            return x;
        }
        x * Which(self.since.map(|since| samples < since)).pick(1.0, 0.0)
    }

    /// The same, but each voice has its own distance, and it's smooth between samples. 1 is the nearest it can be, and
    /// what it takes for a distance that isn't a number.
    pub fn between(&self, samples: Wide<V>) -> Stereo<V> {
        let samples = samples.map(|samples| samples.max(1.0).min(self.longest as f32));
        let whole = samples.0.map(|samples| samples as usize);
        self.back(&Ago {
            whole,
            part: Wide(from_fn(|v| samples.0[v] - whole[v] as f32)),
        })
    }

    /// The same for a distance that [`Passed`](crate::Passed) gives. It's as exact for an echo of many seconds as for a short
    /// one.
    pub fn back(&self, ago: &Ago<V>) -> Stereo<V> {
        let mut out = Stereo::SILENCE;
        for v in 0..V {
            let (whole, part) = match ago.whole[v] {
                0 => (1, 0.0),
                whole if whole >= self.longest => (self.longest, 0.0),
                whole => (whole, ago.part.0[v]),
            };
            let near: [_; 4] = from_fn(|k| {
                let ago = whole + k - 1;
                let x = &self.kept[self.place(ago)];
                if ago < self.since[v] {
                    [x.left.0[v], x.right.0[v]]
                } else {
                    [0.0; 2]
                }
            });
            out.left.0[v] = smooth(near.map(|x| x[0]), part);
            out.right.0[v] = smooth(near.map(|x| x[1]), part);
        }
        out
    }

    /// These voices forget it all. It takes no longer for a long line.
    pub fn clear(&mut self, which: Which<V>) {
        for v in 0..V {
            if which.0[v] {
                self.since[v] = 0;
            }
        }
    }

    fn place(&self, ago: usize) -> usize {
        if ago <= self.at {
            self.at - ago
        } else {
            self.at + self.kept.len() - ago
        }
    }
}

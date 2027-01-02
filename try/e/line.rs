//! The last stretch of a sound, for echoes and whatever else needs what came before.
use super::between::smooth;
use super::shares::{Fades, PLACES};
use crate::{Ago, BLOCK, Stereo, Which, Wide};
use std::array::from_fn;
use std::ops::Range;
use std::sync::OnceLock;

/// How many samples `finely` works each one out from: half before it and half after.
const POINTS: usize = 12;
const HALF: usize = POINTS / 2;
const STEEP: f64 = 9.0;

/// How much of each of those there is, from the newest to the oldest, for each place between two samples and one more.
type Shares = [[f32; POINTS]; PLACES + 1];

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
    fine: &'static Shares,
}

impl<const V: usize> Line<V> {
    /// It can go back this many samples, or 1 if that's more.
    pub fn new(longest: usize) -> Self {
        let longest = longest.max(1);
        Line {
            // `between` looks at two more, and `finely` at six, from at least six back.
            kept: vec![Stereo::SILENCE; longest.max(HALF) + HALF + 1].into(),
            at: 0,
            since: [0; V],
            longest,
            fine: fine(),
        }
    }

    /// Adds to what went in this many samples before the newest. With 0 that's the newest itself.
    pub fn add(&mut self, ago: usize, x: Stereo<V>) {
        if ago <= self.longest && self.since.iter().any(|since| ago < *since) {
            let place = self.place(ago);
            self.kept[place] = self.kept[place] + x;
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

    /// Puts away what's left of a sound that has died away: see [`Wide::unless_tiny`]. Where sound goes round through this
    /// line, call it once at the end of every block. It looks at what a block put in.
    pub fn settle(&mut self) {
        // Mostly it's all in one place. Then it's always as many, which is quicker.
        if let Some(newest) = self.kept[..=self.at].last_chunk_mut::<BLOCK>() {
            // 0 comes out as the largest there is, so only what's tiny and not 0 is below.
            let size = |x: f32| (x.to_bits() << 1).wrapping_sub(1);
            let mut least = [[u32::MAX; V]; 2];
            for x in newest.iter() {
                for (least, side) in least.iter_mut().zip([x.left, x.right]) {
                    for (least, x) in least.iter_mut().zip(side.0) {
                        *least = (*least).min(size(x));
                    }
                }
            }
            if least.as_flattened().iter().all(|x| *x >= size(1e-20)) {
                return;
            }
            for x in newest {
                *x = x.unless_tiny();
            }
            return;
        }
        for part in self.newest() {
            for x in &mut self.kept[part] {
                *x = x.unless_tiny();
            }
        }
    }

    /// Where the last block's worth is. The line goes round, so the older part of it may lie at its other end.
    fn newest(&self) -> [Range<usize>; 2] {
        let (all, end) = (self.kept.len(), self.at + 1);
        let many = BLOCK.min(all);
        let newer = many.min(end);
        [end - newer..end, all - (many - newer)..all]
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

    /// The same as `between`, but it keeps the highs, for a sound that goes round many times. `between` takes some away each
    /// time, more or less from one note to the next. This one never makes any pitch louder, so what goes round can't grow by
    /// itself. 6 is the nearest it can be, and what it takes for a distance that isn't a number. On a whole sample it's exactly
    /// that sample. It takes a few times as long.
    pub fn finely(&self, samples: Wide<V>) -> Stereo<V> {
        let mut out = Stereo::SILENCE;
        for v in 0..V {
            let samples = samples.0[v].max(HALF as f32).min(self.longest as f32);
            let samples = samples.max(HALF as f32);
            let newest = samples as usize + 1 - HALF;
            let mut near = [[0.0; 2]; POINTS];
            let mut at = self.place(newest);
            for near in near.iter_mut().take(self.since[v].saturating_sub(newest)) {
                let x = &self.kept[at];
                *near = [x.left.0[v], x.right.0[v]];
                at = at.checked_sub(1).unwrap_or(self.kept.len() - 1);
            }

            let place = samples.fract() * PLACES as f32;
            let row = (place as usize).min(PLACES - 1);
            let part = place - row as f32;
            let [here, next] =
                [&self.fine[row], &self.fine[row + 1]].map(|shares| shares.as_chunks::<4>().0);
            // Four sums for each side, because a processor can add to four at once.
            let mut sums = [[0.0; 4]; 2];
            for (four, near) in near.as_chunks::<4>().0.iter().enumerate() {
                for i in 0..4 {
                    let share = here[four][i] + (next[four][i] - here[four][i]) * part;
                    sums[0][i] += near[i][0] * share;
                    sums[1][i] += near[i][1] * share;
                }
            }
            [out.left.0[v], out.right.0[v]] = sums.map(|[a, b, c, d]| (a + b) + (c + d));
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

#[cfg(debug_assertions)]
impl<const V: usize> Drop for Line<V> {
    fn drop(&mut self) {
        let newest = self.newest().into_iter().flat_map(|part| &self.kept[part]);
        super::Left::done(newest.flat_map(|x| x.left.0.into_iter().chain(x.right.0)));
    }
}

/// Worked out by the first line that's made, and shared by all. That's never while the sound runs.
fn fine() -> &'static Shares {
    static FINE: OnceLock<Shares> = OnceLock::new();
    FINE.get_or_init(|| {
        let mut fine = [[0.0; POINTS]; PLACES + 1];
        fine.copy_from_slice(&Fades::new(STEEP).shares(1.0));
        fine
    })
}

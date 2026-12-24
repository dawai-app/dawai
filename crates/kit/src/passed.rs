//! Counting back in beats, for an echo and whatever else plays what was heard so many beats ago.
use crate::{BLOCK, Io, SampleRate, Wide};
use std::array::from_fn;

/// The slowest tempo there is, in beats a minute.
const SLOWEST: f64 = 20.0;
const USUAL: f64 = 120.0;

/// How many samples ago something was, for [`Line::back`](crate::Line::back): whole samples, and the part of one beyond
/// that. They're apart because one small number can't hold both exactly when it's seconds ago.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ago<const V: usize> {
    pub whole: [usize; V],
    /// From 0 to 1.
    pub part: Wide<V>,
}

/// Remembers how the beats went by, so it can say how long ago "0.75 beats ago" was.
///
/// It counts the beats that have really gone by, whatever the tempo did meanwhile. So a tempo that glides or steps makes no
/// click, and each repeat of an echo lands on its beat. It never looks at the song's place, so a jump or a loop going round
/// changes nothing. While the song stands still it goes on at the last tempo, and what rings goes on.
///
/// ```
/// # use kit::*;
/// # let (rate, mut io) = (SampleRate(48_000.0), Io::<1>::quiet());
/// let mut passed = Passed::new(rate, 4.0); // up to 4 beats
/// let mut line = Line::new(passed.longest());
///
/// passed.next(&io); // once in every block
/// for i in 0..BLOCK {
///     line.push(io.sound[i]);
///     io.sound[i] = line.back(&passed.ago(Wide::all(0.75), i));
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Passed<const V: usize> {
    /// How many beats had gone by at the start of each block, round and round.
    starts: Box<[f64]>,
    /// Where the newest is, and how many are known.
    newest: usize,
    known: usize,
    /// How many beats a sample lasts in the newest block.
    each: f64,
    longest: usize,
    /// How many blocks ago each voice last found its place. The next one is mostly in the same block or beside it.
    near: [usize; V],
}

impl<const V: usize> Passed<V> {
    /// Room to look back this many beats, even at the slowest tempo there is. All its memory is reserved here, so make it in
    /// `new`.
    pub fn new(rate: SampleRate, beats: f32) -> Self {
        let rate = f64::from(rate.0);
        let longest = (f64::from(beats) * 60.0 / SLOWEST * rate).ceil() as usize;
        Passed {
            starts: vec![0.0; longest / BLOCK + 3].into(),
            newest: 0,
            known: 0,
            each: USUAL / 60.0 / rate,
            longest,
            near: [0; V],
        }
    }

    /// How many samples that is at most: what a [`Line`](crate::Line) needs room for.
    pub fn longest(&self) -> usize {
        self.longest
    }

    /// Once in every block, before the first [`ago`](Self::ago).
    pub fn next(&mut self, io: &Io<V>) {
        let start = match self.known {
            0 => 0.0,
            _ => self.start(0) + self.each * BLOCK as f64,
        };
        self.newest += 1;
        if self.newest == self.starts.len() {
            self.newest = 0;
        }
        self.starts[self.newest] = start;
        self.known = (self.known + 1).min(self.starts.len());
        // Standing still, the song's place doesn't move. Then it's the tempo it would go on with.
        let each = [io.song.each, io.pace].into_iter().find(|each| *each > 0.0);
        self.each = each.unwrap_or(self.each);
    }

    /// How long before sample `i` of this block it was so many beats ago. Before the first block it's as if the tempo had
    /// always been as it was there. Further back than there's room for, it's only more than [`longest`](Self::longest).
    pub fn ago(&mut self, beats: Wide<V>, i: usize) -> Ago<V> {
        let now = self.start(0) + self.each * i as f64;
        let mut whole = [0; V];
        let part = from_fn(|v| {
            let then = now - f64::from(beats.0[v]);
            let blocks = self.block_of(then, self.near[v]);
            self.near[v] = blocks;
            let into = (then - self.start(blocks)) / self.each_in(blocks);
            let ago = (blocks * BLOCK + i) as f64 - into;
            whole[v] = ago as usize;
            (ago - whole[v] as f64) as f32
        });
        Ago {
            whole,
            part: Wide(part),
        }
    }

    /// The beats that had gone by when a block began. The newest is 0 blocks ago.
    fn start(&self, blocks: usize) -> f64 {
        let at = if blocks <= self.newest {
            self.newest - blocks
        } else {
            self.newest + self.starts.len() - blocks
        };
        self.starts[at]
    }

    fn each_in(&self, blocks: usize) -> f64 {
        match blocks {
            0 => self.each,
            _ => (self.start(blocks - 1) - self.start(blocks)) / BLOCK as f64,
        }
    }

    /// How many blocks ago that was. From before what's known, it's the oldest.
    fn block_of(&self, then: f64, near: usize) -> usize {
        let oldest = self.known.saturating_sub(1);
        let is = |blocks: usize| {
            (blocks == oldest || self.start(blocks) <= then)
                && (blocks == 0 || then < self.start(blocks - 1))
        };
        let beside = [near, near + 1, near.saturating_sub(1)];
        if let Some(found) = beside.into_iter().find(|n| *n <= oldest && is(*n)) {
            return found;
        }
        // The older, the lower. It's between these two, or one of them.
        let (mut from, mut to) = (0, oldest);
        while from < to {
            let middle = (from + to) / 2;
            if self.start(middle) <= then {
                to = middle;
            } else {
                from = middle + 1;
            }
        }
        from
    }
}

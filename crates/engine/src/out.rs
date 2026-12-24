//! What a node gave, for whatever its cables go to.
use crate::kept::Kept;
use kit::describe::Gives;
use kit::engine::smooth;
use kit::{BLOCK, Io, Sound, Stereo, Which, Wide};
use std::array::from_fn;

/// What one node gave in this block, and before if anything has to wait for it.
pub(crate) enum Out<const V: usize = 1> {
    Sound {
        now: Sound<V>,
        kept: Option<Kept<Stereo<V>>>,
    },
    /// At the end of each block, the newest first.
    Control(Box<[Wide<V>]>),
    FastControl {
        now: [Wide<V>; BLOCK],
        kept: Option<Kept<Wide<V>>>,
    },
}

impl<const V: usize> Out<V> {
    /// For a node that something waits this many samples for, at the longest.
    pub fn new(gives: Gives, longest_wait: usize) -> Self {
        let waits = longest_wait > 0;
        match gives {
            Gives::Sound => Out::Sound {
                now: [Stereo::SILENCE; BLOCK],
                kept: waits.then(|| Kept::new(longest_wait, Stereo::SILENCE)),
            },
            Gives::Control => {
                Out::Control(vec![Wide::ZERO; longest_wait.div_ceil(BLOCK) + 1].into())
            }
            Gives::FastControl => Out::FastControl {
                now: [Wide::ZERO; BLOCK],
                kept: waits.then(|| Kept::new(longest_wait, Wide::ZERO)),
            },
        }
    }

    /// Takes what the node gave in this block. `first` are the voices for which it's the first one: before it they were
    /// silent, and a control is taken to have been there already.
    pub fn take(&mut self, io: &Io<V>, first: Which<V>) {
        match self {
            Out::Sound { now, kept } => {
                *now = io.sound;
                if let Some(kept) = kept {
                    if first.any() {
                        kept.change(|x| x.each(|_, side| first.pick(0.0, side)));
                    }
                    kept.push(now);
                }
            }
            Out::Control(_) => self.take_control(io.control, first),
            Out::FastControl { .. } => self.take_fast(&io.controls, first),
        }
    }

    pub fn take_control(&mut self, now: Wide<V>, first: Which<V>) {
        if let Out::Control(ends) = self {
            if first.any() {
                ends.iter_mut().for_each(|x| *x = first.pick(now, *x));
            }
            ends.rotate_right(1);
            ends[0] = now;
        }
    }

    pub fn take_fast(&mut self, every: &[Wide<V>; BLOCK], first: Which<V>) {
        if let Out::FastControl { now, kept } = self {
            *now = *every;
            if let Some(kept) = kept {
                if first.any() {
                    kept.change(|x| first.pick(every[0], x));
                }
                kept.push(every);
            }
        }
    }

    /// The same node goes on in another plan, where something else may wait for it. What's before the longest wait there was
    /// is silent, or for a control the oldest there is.
    pub fn go_on_from(&mut self, was: &mut Out<V>) {
        match (self, was) {
            (Out::Sound { now, kept }, Out::Sound { now: b, kept: old }) => {
                *now = *b;
                go_on(kept, old, now);
            }
            (Out::FastControl { now, kept }, Out::FastControl { now: b, kept: old }) => {
                *now = *b;
                go_on(kept, old, now);
            }
            (Out::Control(ends), Out::Control(old)) => {
                for (i, end) in ends.iter_mut().enumerate() {
                    *end = old[i.min(old.len() - 1)];
                }
            }
            _ => {}
        }
    }

    /// The last sample it gave before this block, once the block is over.
    pub fn last(&self) -> Stereo<V> {
        match self {
            Out::Sound { now, .. } => now[BLOCK - 1],
            _ => Stereo::SILENCE,
        }
    }

    /// Adds the sound that came this many samples ago.
    pub fn add_to(&self, sound: &mut Sound<V>, wait: usize) {
        match self {
            Out::Sound {
                kept: Some(kept), ..
            } if wait > 0 => {
                for (i, sample) in sound.iter_mut().enumerate() {
                    *sample = *sample + kept.ago(wait, i);
                }
            }
            Out::Sound { now, .. } => {
                for (sample, now) in sound.iter_mut().zip(now) {
                    *sample = *sample + *now;
                }
            }
            _ => {}
        }
    }

    /// The same for a wait that isn't a whole number of samples: `at` says how long it is for each sample of the block, and
    /// how much of it is wanted. There has to be room for two samples more.
    pub fn add_between(&self, sound: &mut Sound<V>, at: impl Fn(usize) -> (f64, f32)) {
        let Out::Sound {
            kept: Some(kept), ..
        } = self
        else {
            return;
        };
        for (i, sample) in sound.iter_mut().enumerate() {
            let (wait, much) = at(i);
            let (whole, part) = (wait as usize, wait.fract() as f32);
            let [b, c] = [whole, whole + 1].map(|wait| kept.ago(wait, i));
            let between = if whole == 0 {
                // What comes after it isn't there yet.
                b + (c + b * -1.0) * part
            } else {
                let [a, d] = [whole - 1, whole + 2].map(|wait| kept.ago(wait, i));
                let side = |of: fn(Stereo<V>) -> Wide<V>| {
                    let [a, b, c, d] = [a, b, c, d].map(|x| of(x).0);
                    Wide(from_fn(|v| smooth([a[v], b[v], c[v], d[v]], part)))
                };
                Stereo {
                    left: side(|x| x.left),
                    right: side(|x| x.right),
                }
            };
            *sample = *sample + between * much;
        }
    }

    /// What it gives a setting at every sample of the block.
    pub fn every(&self, wait: usize) -> [Wide<V>; BLOCK] {
        from_fn(|i| self.at(wait, i))
    }

    /// The same at one sample. A sound gives the middle of its two sides.
    pub fn at(&self, wait: usize, i: usize) -> Wide<V> {
        match self {
            Out::Sound { now, kept } => {
                let Stereo { left, right } = match kept {
                    Some(kept) => kept.ago(wait, i),
                    None => now[i],
                };
                (left + right) / 2.0
            }
            Out::Control(_) => self.end(wait),
            Out::FastControl { now, kept } => match kept {
                Some(kept) => kept.ago(wait, i),
                None => now[i],
            },
        }
    }

    /// The same at the end of the block.
    pub fn end(&self, wait: usize) -> Wide<V> {
        match self {
            Out::Control(ends) => {
                // It goes in a line from the end of one block to the end of the next, as settings do.
                let (blocks, part) = (wait / BLOCK, (wait % BLOCK) as f32 / BLOCK as f32);
                if part == 0.0 {
                    return ends[blocks];
                }
                ends[blocks] + (ends[blocks + 1] - ends[blocks]) * part
            }
            _ => self.at(wait, BLOCK - 1),
        }
    }
}

fn go_on<T: Copy>(kept: &mut Option<Kept<T>>, was: &mut Option<Kept<T>>, now: &[T; BLOCK]) {
    match (kept, was) {
        (Some(kept), Some(was)) if kept.is_as_long(was) => std::mem::swap(kept, was),
        (Some(kept), Some(was)) => kept.copy(was),
        (Some(kept), None) => kept.push(now),
        (None, _) => {}
    }
}

pub(crate) fn sides(x: Stereo<1>) -> [f32; 2] {
    [x.left.0[0], x.right.0[0]]
}

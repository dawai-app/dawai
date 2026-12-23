//! What a node gave, for whatever its cables go to.
use crate::kept::Kept;
use kit::describe::Gives;
use kit::{BLOCK, Io, Sound, Stereo, Wide};
use std::array::from_fn;

/// What one node gave in this block, and before if anything has to wait for it.
pub(crate) enum Out {
    Sound {
        now: Sound<1>,
        kept: Option<Kept<[f32; 2]>>,
    },
    /// At the end of each block, the newest first.
    Control(Box<[f32]>),
    FastControl {
        now: [f32; BLOCK],
        kept: Option<Kept<f32>>,
    },
}

impl Out {
    /// For a node that something waits this many samples for, at the longest.
    pub fn new(gives: Gives, longest_wait: usize) -> Self {
        let waits = longest_wait > 0;
        match gives {
            Gives::Sound => Out::Sound {
                now: [Stereo::SILENCE; BLOCK],
                kept: waits.then(|| Kept::new(longest_wait, [0.0; 2])),
            },
            Gives::Control => Out::Control(vec![0.0; longest_wait.div_ceil(BLOCK) + 1].into()),
            Gives::FastControl => Out::FastControl {
                now: [0.0; BLOCK],
                kept: waits.then(|| Kept::new(longest_wait, 0.0)),
            },
        }
    }

    /// Takes what the node gave in this block. In the first block, a control is taken to have been there before.
    pub fn take(&mut self, io: &Io<1>, first: bool) {
        match self {
            Out::Sound { now, kept } => {
                *now = io.sound;
                if let Some(kept) = kept {
                    kept.push(&now.map(sides));
                }
            }
            Out::Control(ends) => {
                let now = io.control.0[0];
                if first {
                    ends.fill(now);
                }
                ends.rotate_right(1);
                ends[0] = now;
            }
            Out::FastControl { now, kept } => {
                *now = io.controls.map(|x| x.0[0]);
                if let Some(kept) = kept {
                    if first {
                        kept.fill(now[0]);
                    }
                    kept.push(now);
                }
            }
        }
    }

    /// The last sample it gave before this block, once the block is over.
    pub fn last(&self) -> [f32; 2] {
        match self {
            Out::Sound { now, .. } => sides(now[BLOCK - 1]),
            _ => [0.0; 2],
        }
    }

    /// Adds the sound that came this many samples ago.
    pub fn add_to(&self, sound: &mut Sound<1>, wait: usize) {
        match self {
            Out::Sound {
                kept: Some(kept), ..
            } if wait > 0 => {
                for (i, sample) in sound.iter_mut().enumerate() {
                    *sample = *sample + stereo(kept.ago(wait, i));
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

    /// What it gives a setting at every sample of the block. A sound gives the middle of its two sides.
    pub fn every(&self, wait: usize) -> [f32; BLOCK] {
        from_fn(|i| match self {
            Out::Sound { now, kept } => {
                let [left, right] = match kept {
                    Some(kept) => kept.ago(wait, i),
                    None => sides(now[i]),
                };
                (left + right) / 2.0
            }
            Out::Control(_) => self.end(wait),
            Out::FastControl { now, kept } => match kept {
                Some(kept) => kept.ago(wait, i),
                None => now[i],
            },
        })
    }

    /// The same at the end of the block.
    pub fn end(&self, wait: usize) -> f32 {
        match self {
            Out::Control(ends) => {
                // It goes in a line from the end of one block to the end of the next, as settings do.
                let (blocks, part) = (wait / BLOCK, (wait % BLOCK) as f32 / BLOCK as f32);
                if part == 0.0 {
                    return ends[blocks];
                }
                ends[blocks] + (ends[blocks + 1] - ends[blocks]) * part
            }
            _ => self.every(wait)[BLOCK - 1],
        }
    }
}

pub(crate) fn sides(x: Stereo<1>) -> [f32; 2] {
    [x.left.0[0], x.right.0[0]]
}

pub(crate) fn stereo([left, right]: [f32; 2]) -> Stereo<1> {
    Stereo {
        left: Wide([left]),
        right: Wide([right]),
    }
}

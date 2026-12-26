//! A control in a Notes box that something outside follows. It gives what the newest note's voice does.
use super::V;
use crate::out::Out;
use crate::voices::Voice;
use kit::{BLOCK, Which, Wide};

pub(super) struct Leaving {
    /// Which node in the box.
    from: usize,
    /// The note it followed in the last block.
    order: u64,
    /// What it gave last.
    last: f32,
    /// For a fast one, what belongs in the next block. For a slow one, the first is what the voice gave last.
    rest: [f32; BLOCK],
}

/// What it gives in a block.
pub(super) enum Gives {
    Control(f32),
    FastControl([Wide<1>; BLOCK]),
    Nothing,
}

impl Gives {
    pub fn give(&self, out: &mut Out) {
        match self {
            Gives::Control(x) => out.take_control(Wide([*x]), Which::NONE),
            Gives::FastControl(every) => out.take_fast(every, Which::NONE),
            Gives::Nothing => {}
        }
    }
}

impl Leaving {
    pub fn new(from: usize) -> Self {
        Leaving {
            from,
            order: 0,
            last: 0.0,
            rest: [0.0; BLOCK],
        }
    }

    /// The next block. Once the voice is over, it stays where it was.
    pub fn next(&mut self, voices: &[Out<V>], v: usize, voice: &Voice) -> Gives {
        let (s, plays) = (voice.offset(), voice.on);
        let new = voice.order != self.order;
        self.order = voice.order;
        match &voices[self.from] {
            Out::Control(ends) => {
                if plays {
                    let now = ends[0].0[v];
                    let was = if new { now } else { self.rest[0] };
                    // The voice's block ends this much later than the engine's.
                    self.last = now - (now - was) * (s as f32 / BLOCK as f32);
                    self.rest[0] = now;
                }
                Gives::Control(self.last)
            }
            Out::FastControl { now, .. } => {
                let mut every = self.rest.map(|x| Wide([x]));
                if plays {
                    for (x, now) in every[s..].iter_mut().zip(now) {
                        *x = Wide([now.0[v]]);
                    }
                    self.last = now[BLOCK - 1].0[v];
                }
                self.rest = [self.last; BLOCK];
                if plays {
                    for (rest, now) in self.rest.iter_mut().zip(&now[BLOCK - s..]) {
                        *rest = now.0[v];
                    }
                }
                Gives::FastControl(every)
            }
            Out::Sound { .. } => Gives::Nothing,
        }
    }
}

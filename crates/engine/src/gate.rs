//! Shuts and opens a sound cable between two tracks while it plays.
use kit::{BLOCK, SampleRate, Sound};

/// How long it takes to shut or open, so that it doesn't click.
const FADE_MS: f32 = 5.0;

/// How open a cable is: 1 lets everything through, 0 nothing.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gate {
    /// At the end of the last block and of this one. It goes in a line between them.
    from: f32,
    to: f32,
    goal: f32,
    /// How far it goes in one block.
    each: f32,
}

impl Gate {
    pub fn open(rate: SampleRate) -> Self {
        // Whole blocks, and never longer than it says.
        let blocks = (rate.samples(FADE_MS) / BLOCK).max(1);
        Gate {
            from: 1.0,
            to: 1.0,
            goal: 1.0,
            each: 1.0 / blocks as f32,
        }
    }

    pub fn shut(&mut self, shut: bool) {
        self.goal = if shut { 0.0 } else { 1.0 };
    }

    /// As it's asked to be, with no fade: for before anything has played.
    pub fn begin(&mut self) {
        self.to = self.goal;
    }

    /// Once before every block.
    pub fn next(&mut self) {
        self.from = self.to;
        let left = self.goal - self.to;
        // A little more than one step counts as one, or rounding would leave a sliver for another block.
        self.to = if left.abs() < self.each * 1.01 {
            self.goal
        } else {
            self.to + self.each.copysign(left)
        };
    }

    /// Nothing gets through, or everything does, just as it is.
    pub fn is_shut(&self) -> bool {
        self.from == 0.0 && self.to == 0.0
    }

    pub fn is_open(&self) -> bool {
        self.from == 1.0 && self.to == 1.0
    }

    pub fn fade(&self, sound: &mut Sound<1>) {
        let each = (self.to - self.from) / BLOCK as f32;
        for (i, sample) in sound.iter_mut().enumerate() {
            *sample = *sample * (self.from + each * (i + 1) as f32);
        }
    }
}

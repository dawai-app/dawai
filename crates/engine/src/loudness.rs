//! How loud each voice is: the Notes box's own envelope.
use kit::{BLOCK, SampleRate, Which, Wide};

/// How far below its end a fall aims, as a share of its height. So it falls quickly and then ever more gently, as a
/// struck string does, but gets there when it says. The `envelope` node falls in the same way.
const BEYOND: f32 = 0.05;
/// How many times `glide`'s time that takes: ln((1 + BEYOND) / BEYOND).
const FALLS_IN: f32 = 3.044_522_5;

/// The box's settings for it, at the end of a block.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Shape {
    /// In ms.
    pub attack: f32,
    pub decay: f32,
    /// From 0 to 1.
    pub sustain: f32,
    pub release: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Loudness<const V: usize> {
    rise: Wide<V>,
    rising: Which<V>,
    /// How much is left of the fall it's in, from 1 to 0.
    left: Wide<V>,
    let_go: Which<V>,
    /// How loud it was when it was let go.
    from: Wide<V>,
    now: Wide<V>,
    /// Where it was meant to rest at the end of the last block.
    sustain: f32,
}

impl<const V: usize> Loudness<V> {
    pub fn new() -> Self {
        Loudness {
            rise: Wide::ZERO,
            rising: Which::NONE,
            left: Wide::ZERO,
            let_go: Which::ALL,
            from: Wide::ZERO,
            now: Wide::ZERO,
            sustain: 1.0,
        }
    }

    /// These voices are silent until they begin, whatever they played before.
    pub fn forget(&mut self, which: Which<V>) {
        self.now.clear(which);
        self.left.clear(which);
        self.let_go = self.let_go.or(which);
        self.rising = Which(std::array::from_fn(|v| self.rising.0[v] && !which.0[v]));
    }

    /// One block. A voice that begins rises from silence.
    pub fn block(
        &mut self,
        begins: Which<V>,
        held: Which<V>,
        shape: Shape,
        rate: SampleRate,
    ) -> [Wide<V>; BLOCK] {
        self.rise.clear(begins);
        self.now.clear(begins);
        self.rising = self.rising.or(begins).and(held);
        self.let_go = Which(std::array::from_fn(|v| self.let_go.0[v] && !begins.0[v]));
        let goes = Which(std::array::from_fn(|v| !held.0[v] && !self.let_go.0[v]));
        self.from = goes.pick(self.now, self.from);
        self.left = begins.or(goes).pick(1.0, self.left);
        self.let_go = self.let_go.or(goes);

        let rise = 1000.0 / (shape.attack * rate.0);
        let falls = self.let_go.pick(shape.release, shape.decay);
        let fall = rate.glide(falls / FALLS_IN);
        let sustain = (shape.sustain - self.sustain) / BLOCK as f32;
        std::array::from_fn(|_| {
            self.sustain += sustain;
            let rising = self.rising;
            self.rise = rising.pick((self.rise + rise).min(1.0), self.rise);
            self.rising = rising.and(self.rise.below(1.0));
            let left = (self.left - (self.left + BEYOND) * fall).max(0.0);
            self.left = rising.pick(1.0, left);
            let rests = self.left * (1.0 - self.sustain) + self.sustain;
            let held = rising.pick(self.rise, rests);
            self.now = self.let_go.pick(self.from * self.left, held);
            self.now
        })
    }

    /// Where each voice is at the end of the last block.
    pub fn now(&self) -> Wide<V> {
        self.now
    }

    /// The voices that have faded to nothing since they were let go.
    pub fn over(&self) -> Which<V> {
        Which(std::array::from_fn(|v| {
            self.let_go.0[v] && self.left.0[v] == 0.0
        }))
    }
}

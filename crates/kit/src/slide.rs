//! What a node gets for a setting, from one block to the next. A step in what sets it would click, so it slides there.
use crate::describe::{Moves, Setting, Unit};
use crate::engine::multiplier;
use crate::{BLOCK, SampleRate, Which, Wide};
use std::array::from_fn;

/// How long a step takes. Any quicker, and a loud low note clicks.
const SLIDE_MS: f32 = 5.0;

/// One setting, as the node gets it: a `Level` is what to multiply by, and everything else is in its own unit.
///
/// - **A step that nobody saw coming,** such as a knob or an edit, is a [`step`](Self::step). The difference is kept, and
///   taken down to nothing over 5 ms. So it begins where it should, and whatever follows it isn't late.
/// - **A step that can be seen coming,** such as a point in a curve, is [`coming`](Self::coming) in the blocks before it.
///   It's there by the block the step falls in, so a drum that starts right on it is whole.
///
/// Switches, choices, `Count` and `Pitch` change at once.
#[derive(Clone, Debug)]
pub struct Slide<const V: usize> {
    setting: &'static Setting,
    /// How many samples a step takes.
    long: f32,
    /// What the node got at the end of the last block, and gets at the end of this one.
    from: Wide<V>,
    to: Wide<V>,
    /// How far that is from what it's set to, because of steps.
    left: Wide<V>,
    /// How far it has gone towards a step that's coming.
    was_coming: Wide<V>,
    coming: Wide<V>,
    /// How far `left` goes in one sample.
    each: Wide<V>,
}

impl<const V: usize> Slide<V> {
    /// How many samples a step takes.
    pub fn long(rate: SampleRate) -> usize {
        rate.samples(SLIDE_MS)
    }

    pub fn new(setting: &'static Setting, rate: SampleRate) -> Self {
        let start = setting.gets(Wide::all(setting.start));
        Slide {
            setting,
            long: Self::long(rate) as f32,
            from: start,
            to: start,
            left: Wide::ZERO,
            was_coming: Wide::ZERO,
            coming: Wide::ZERO,
            each: Wide::ZERO,
        }
    }

    /// These voices begin here: the song starts from stopped, or a note begins. Call it before the block's `step`s.
    pub fn begin(&mut self, which: Which<V>, x: Wide<V>) {
        self.to = which.pick(self.setting.gets(x), self.to);
        self.left.clear(which);
        self.was_coming.clear(which);
        self.coming.clear(which);
        self.each.clear(which);
    }

    /// What sets it goes from one value to another at once, at this sample of the block that comes next. Both with
    /// everything that moves it in. A second one during a slide goes on from where that has got to.
    pub fn step(&mut self, sample: usize, from: Wide<V>, to: Wide<V>) {
        if !self.setting.slides() {
            return;
        }
        let jump = self.setting.gets(from) - self.setting.gets(to);
        let moved = jump.map(|x| (x != 0.0) as u8 as f32).above(0.0);
        let sample = sample as f32;
        let left = towards_0(self.left, self.each * sample) + jump;
        let each = left * (-1.0 / self.long);
        self.each = moved.pick(each, self.each);
        // As if the slide had begun with the block, so that the end of the block is right.
        self.left = moved.pick(left - each * sample, self.left);
    }

    /// A step is on its way, between these two values. At the end of the next block it's this part of the way there, from
    /// 0 to 1.
    pub fn coming(&mut self, part: f32, from: Wide<V>, to: Wide<V>) {
        if self.setting.slides() {
            self.coming = (self.setting.gets(to) - self.setting.gets(from)) * part;
        }
    }

    /// The step that was coming is in the next block, which has its value from the first sample.
    pub fn arrived(&mut self) {
        (self.was_coming, self.coming) = (Wide::ZERO, Wide::ZERO);
    }

    /// The next block. `to` is where it would be at the end of it if nothing slid.
    pub fn next(&mut self, to: Wide<V>) {
        self.from = self.to;
        self.left = towards_0(self.left, self.each * BLOCK as f32);
        self.to = self.add(self.setting.gets(to), self.left + self.coming);
    }

    /// The same for a `fast` setting, given where it would be at every sample. It turns them into what the node gets.
    pub fn next_every(&mut self, every: &mut [Wide<V>; BLOCK]) {
        let was = self.left + self.was_coming;
        self.next(every[BLOCK - 1]);
        let each = (self.left + self.coming - was) * (1.0 / BLOCK as f32);
        for (i, x) in every.iter_mut().enumerate() {
            let left = was + each * (i + 1) as f32;
            *x = self.add(self.setting.gets(*x), left);
        }
        every[BLOCK - 1] = self.to;
        self.was_coming = self.coming;
    }

    pub fn from(&self) -> Wide<V> {
        self.from
    }

    pub fn to(&self) -> Wide<V> {
        self.to
    }

    /// Never out of the setting's range. With nothing left to add, it's exactly as it was.
    fn add(&self, x: Wide<V>, left: Wide<V>) -> Wide<V> {
        if left == Wide::ZERO {
            return x;
        }
        let [lowest, highest] = [self.setting.lowest, self.setting.highest];
        let [lowest, highest] = [lowest, highest].map(|x| self.setting.gets(Wide::all(x)));
        (x + left).max(lowest).min(highest)
    }
}

impl Setting {
    /// Whether a step in it slides. What's only ever whole, or can only be set, changes at once.
    pub fn slides(&self) -> bool {
        self.unit.moves() != Moves::Never && self.unit != Unit::Count
    }

    /// The number a node gets for a value: a `Level` as what to multiply by, and anything else as it is.
    pub fn gets<const V: usize>(&self, x: Wide<V>) -> Wide<V> {
        if self.unit == Unit::Level {
            multiplier(x, self.lowest)
        } else {
            x
        }
    }
}

/// Goes this much further, and stops at 0.
fn towards_0<const V: usize>(x: Wide<V>, by: Wide<V>) -> Wide<V> {
    Wide(from_fn(|v| {
        let to = x.0[v] + by.0[v];
        if to * x.0[v] > 0.0 { to } else { 0.0 }
    }))
}

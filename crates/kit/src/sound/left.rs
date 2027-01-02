//! Only in builds for tests: whether a [`Line`](crate::Line) or a [`Filter`](crate::Filter) still held what's left of a sound
//! when its node was done. Nobody can hear that, and a node can give exactly 0 and still be slow from it.
use crate::wide::TINY;
use std::cell::Cell;

/// How many this thread is done with, and how many of them still held something nearer to 0 than 1e-20, but for 0 itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Left {
    pub done: usize,
    pub held: usize,
}

thread_local!(static LEFT: Cell<Left> = const { Cell::new(Left { done: 0, held: 0 }) });

impl Left {
    /// Since the last time this thread asked, or a [`Try`](crate::Try) had played to its end. So right after that, it's what
    /// the node held then.
    pub fn take() -> Left {
        LEFT.take()
    }

    /// One is done with, and held these.
    pub(super) fn done(mut holds: impl Iterator<Item = f32>) {
        let mut left = LEFT.get();
        left.done += 1;
        left.held += holds.any(|x| x != 0.0 && x.abs() < TINY) as usize;
        LEFT.set(left);
    }
}

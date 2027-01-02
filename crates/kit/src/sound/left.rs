//! Only in builds for tests: whether a [`Line`](crate::Line) or a [`Filter`](crate::Filter) still held what's left of a sound
//! when its node was done. Nobody can hear that, and a node can give exactly 0 and still be slow from it.
use std::cell::Cell;

/// How many this thread is done with, and how many of them still held something that their `settle` puts away.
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

    /// One is done with. `held`: with something left in it.
    pub(super) fn done(held: bool) {
        let mut left = LEFT.get();
        left.done += 1;
        left.held += held as usize;
        LEFT.set(left);
    }
}

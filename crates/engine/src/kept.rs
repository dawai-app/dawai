//! What came out of a node in the last few blocks, so that something faster can wait for something later.
use kit::BLOCK;

/// The last samples of something. It's as long as the longest wait needs, and reserved once.
pub(crate) struct Kept<T> {
    ring: Box<[T]>,
    /// Where the next block goes.
    next: usize,
}

impl<T: Copy> Kept<T> {
    pub fn new(longest_wait: usize, quiet: T) -> Self {
        // A power of two, so that going round is one quick step, and whole blocks, so a block is never split.
        let long = (longest_wait + BLOCK).next_power_of_two();
        Kept {
            ring: vec![quiet; long].into(),
            next: 0,
        }
    }

    /// Changes everything that's kept, for a voice that begins: it can't hear what the one before it left.
    pub fn change(&mut self, f: impl Fn(T) -> T) {
        self.ring.iter_mut().for_each(|x| *x = f(*x));
    }

    pub fn push(&mut self, block: &[T; BLOCK]) {
        self.ring[self.next..self.next + BLOCK].copy_from_slice(block);
        self.next = (self.next + BLOCK) & (self.ring.len() - 1);
    }

    /// Sample `i` of the block pushed last, or what came this many samples before it.
    pub fn ago(&self, wait: usize, i: usize) -> T {
        let long = self.ring.len();
        self.ring[(self.next + long - BLOCK + i + long - wait) & (long - 1)]
    }
}

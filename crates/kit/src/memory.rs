//! Notices when memory is reserved or freed, which `run` may never do: it can stop the sound.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local!(static USES: Cell<u64> = const { Cell::new(0) });

/// The usual memory, counting how often each thread reserves or frees some. With this in a test program, [`Try`] fails
/// a node that does either while it runs:
///
/// ```
/// #[global_allocator]
/// static MEMORY: kit::CountMemory = kit::CountMemory;
/// ```
///
/// [`Try`]: crate::Try
pub struct CountMemory;

impl CountMemory {
    /// How often this thread has reserved or freed memory. Always 0 when the program doesn't count.
    pub fn uses() -> u64 {
        USES.get()
    }
}

// SAFETY: it all goes straight to the system's own. Counting reserves nothing.
unsafe impl GlobalAlloc for CountMemory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        USES.set(USES.get() + 1);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        USES.set(USES.get() + 1);
        unsafe { System.dealloc(memory, layout) }
    }
}

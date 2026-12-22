//! The engine reads a map on the audio thread, where reserving or freeing memory can stop the sound.
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use time::*;

thread_local!(static USES: Cell<u32> = const { Cell::new(0) });

/// The usual memory, counting how often this thread reserves or frees some.
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        USES.set(USES.get() + 1);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        USES.set(USES.get() + 1);
        unsafe { System.dealloc(memory, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

#[test]
fn reading_a_map_never_reserves_or_frees_memory() {
    let signatures: Vec<_> = (0..500)
        .map(|i| SignatureChange {
            at: Ticks(i * 5000),
            top: 1 + i as u32 % 32,
            bottom: 8,
        })
        .collect();
    let tempos: Vec<_> = (0..500)
        .map(|i| TempoChange {
            at: Ticks(i * 7000),
            bpm: 60.0 + i as f64 / 2.0,
            glides: i % 2 == 0,
        })
        .collect();
    let before = USES.get();
    let map = TimeMap::new(&signatures, &tempos).unwrap();
    assert!(
        USES.get() > before,
        "building a map reserves memory, so the counting is broken"
    );

    let before = USES.get();
    let mut right = true;
    for tick in (0..4_000_000).step_by(997) {
        let now = map.ticks_at_seconds(map.seconds(Ticks(tick)));
        right &= now.nearest() == Ticks(tick);
        right &= map.ticks_at_bar_beat(map.bar_beat(Ticks(tick))) == Ok(Ticks(tick));
        right &= map.next(Line::Bar, Ticks(tick)) >= Ticks(tick);
        right &= map.first_tick(tick, 48_000.0) >= Ticks(0);
    }
    assert_eq!(USES.get(), before);
    assert!(right);
}

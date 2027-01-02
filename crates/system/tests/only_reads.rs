//! Only the thread that asks for it is set to only read. This needs a real Mac.
#![cfg(target_os = "macos")]

use std::sync::mpsc::channel;
use std::thread;

unsafe extern "C" {
    fn getiopolicy_np(which: i32, whose: i32) -> i32;
}

/// Whether this thread fetches what's only online, and whether it changes the time a file was last read. 1 is no.
fn set() -> (i32, i32) {
    // SAFETY: it takes two numbers, and only reads what this thread has.
    unsafe { (getiopolicy_np(3, 1), getiopolicy_np(2, 1)) }
}

#[test]
fn only_the_thread_that_asks_only_reads() {
    let own = set();
    assert_ne!(own.0, 1, "it's so already, so this shows nothing");
    assert_ne!(own.1, 1, "it's so already, so this shows nothing");
    let (tell, told) = channel();
    let (go, wait) = channel::<()>();
    let reads = thread::spawn(move || {
        let took = system::only_reads().map(drop);
        tell.send((took, set())).expect("someone waits");
        // It's still there while the others are looked at.
        let _ = wait.recv();
    });
    assert_eq!(told.recv().expect("it says so"), (Ok(()), (1, 1)));
    assert_eq!(set(), own);
    assert_eq!(thread::spawn(set).join().expect("it only reads"), own);
    drop(go);
    reads.join().expect("it only waits");
}

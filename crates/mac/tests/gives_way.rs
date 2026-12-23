//! Only the thread that asks for it gives way. This needs a real Mac, and makes no sound.
#![cfg(target_os = "macos")]

use mac::gives_way;
use std::sync::mpsc::channel;
use std::thread;

const UTILITY: u32 = 0x11;

unsafe extern "C" {
    fn qos_class_self() -> u32;
}

/// How important the Mac thinks this thread is.
fn class() -> u32 {
    // SAFETY: it takes nothing, and only reads what this thread has.
    unsafe { qos_class_self() }
}

fn of_a_new_thread() -> u32 {
    thread::spawn(class).join().expect("it only reads")
}

/// The sound depends on this: only what renders may give way.
#[test]
fn only_the_thread_that_asks_gives_way() {
    let (own, new) = (class(), of_a_new_thread());

    let (tell, told) = channel();
    let (go, wait) = channel::<()>();
    let renders = thread::spawn(move || {
        let before = class();
        let went = gives_way();
        tell.send((before, went, class())).expect("someone waits");
        // It's still there while the others are looked at.
        let _ = wait.recv();
    });
    let (before, went, after) = told.recv().expect("it says so");
    println!("before {before:#x}, the call gave {went:?}, after {after:#x}");
    assert_eq!(went, Ok(()), "the Mac refused, with this number");
    assert_eq!(after, UTILITY, "it's {after:#x} after the call");
    assert_ne!(
        before, UTILITY,
        "it was {before:#x} already, so this shows nothing"
    );

    let (own_now, new_now) = (class(), of_a_new_thread());
    println!(
        "who started it: {own:#x}, then {own_now:#x}; a new thread: {new:#x}, then {new_now:#x}"
    );
    assert_eq!(
        own_now, own,
        "who started it was {own:#x} and is {own_now:#x}"
    );
    assert_eq!(
        new_now, new,
        "a new thread was {new:#x} and is {new_now:#x}"
    );
    drop(go);
    renders.join().expect("it only waits");
}

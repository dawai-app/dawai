//! Only the thread that asks for it gives way. This needs a real Mac or Linux, and makes no sound.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::sync::mpsc::channel;
use std::thread;
use system::gives_way;

#[cfg(target_os = "macos")]
type Class = u32;
#[cfg(target_os = "linux")]
type Class = i32;

/// `QOS_CLASS_UTILITY`.
#[cfg(target_os = "macos")]
const GAVE_WAY: Class = 0x11;
/// The nice value.
#[cfg(target_os = "linux")]
const GAVE_WAY: Class = 10;

/// How important the Mac thinks this thread is.
#[cfg(target_os = "macos")]
fn class() -> Class {
    unsafe extern "C" {
        fn qos_class_self() -> u32;
    }
    // SAFETY: it takes nothing, and only reads what this thread has.
    unsafe { qos_class_self() }
}

/// How nice Linux says this thread is.
#[cfg(target_os = "linux")]
fn class() -> Class {
    let about = std::fs::read_to_string("/proc/thread-self/stat").expect("Linux says so");
    // It's the 19th. The second is the thread's name in brackets, and that can have spaces.
    let (_, after) = about.rsplit_once(')').expect("it has a name");
    let nice = after.split_whitespace().nth(16);
    nice.expect("it's there").parse().expect("it's a number")
}

fn of_a_new_thread() -> Class {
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
    assert_eq!(went, Ok(()), "the system refused, with this number");
    assert_eq!(after, GAVE_WAY, "it's {after:#x} after the call");
    assert_ne!(
        before, GAVE_WAY,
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

/// So nothing that the sound or the song waits for may be started from there.
#[test]
#[cfg(target_os = "linux")]
fn on_linux_what_it_starts_from_then_on_gives_way_too() {
    let renders = thread::spawn(|| (gives_way(), gives_way(), of_a_new_thread()));
    let went = renders.join().expect("it only reads");
    assert_eq!(went, (Ok(()), Ok(()), GAVE_WAY));
}

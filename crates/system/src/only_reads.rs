//! A thread that looks through a person's own folders: it fetches nothing from iCloud, and leaves no trace of having read.
use std::fmt;
use std::marker::PhantomData;

/// Says that this thread was set to only read. Whoever reads in a person's folders asks for one, so nothing is read without
/// it. It can't go to another thread, because the setting is only this one's.
pub struct OnlyReads(PhantomData<*const ()>);

/// The Mac refused one of the settings, so nothing may be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused {
    /// Which setting.
    pub what: &'static str,
    /// The Mac's own number for why. None if it took the setting and then said it's another.
    pub number: Option<i32>,
}

impl fmt::Display for Refused {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "the Mac refused to {}", self.what)?;
        match self.number {
            Some(number) => write!(to, ", with number {number}"),
            None => write!(to, ", and gave no number"),
        }
    }
}

/// From now on nothing this thread does fetches a file or a folder that's only online: whatever would need that fails. And the
/// time a file was last read stays as it was. It's for the rest of the thread's life, and no other thread changes. Call it
/// before anything is read. Anywhere but on a Mac there's no such thing, and it does nothing.
pub fn only_reads() -> Result<OnlyReads, Refused> {
    #[cfg(target_os = "macos")]
    {
        // Fetching first: it's the one that matters most.
        set(FETCHES, OFF, "never fetch what's only online")?;
        set(TIMES, OFF, "leave the time of the last reading")?;
    }
    Ok(OnlyReads(PhantomData))
}

/// `IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES` in the Mac's own `sys/resource.h`.
#[cfg(target_os = "macos")]
const FETCHES: i32 = 3;
/// `IOPOL_TYPE_VFS_ATIME_UPDATES`.
#[cfg(target_os = "macos")]
const TIMES: i32 = 2;
/// The same number for both.
#[cfg(target_os = "macos")]
const OFF: i32 = 1;

#[cfg(target_os = "macos")]
fn set(which: i32, to: i32, what: &'static str) -> Result<(), Refused> {
    /// `IOPOL_SCOPE_THREAD`.
    const THIS_THREAD: i32 = 1;
    unsafe extern "C" {
        fn setiopolicy_np(which: i32, whose: i32, to: i32) -> i32;
        fn getiopolicy_np(which: i32, whose: i32) -> i32;
    }
    // SAFETY: it takes three numbers and touches only the thread that calls it.
    if unsafe { setiopolicy_np(which, THIS_THREAD, to) } != 0 {
        let number = std::io::Error::last_os_error().raw_os_error();
        return Err(Refused { what, number });
    }
    // SAFETY: it takes two numbers, and only reads what this thread has.
    match unsafe { getiopolicy_np(which, THIS_THREAD) } == to {
        true => Ok(()),
        false => Err(Refused { what, number: None }),
    }
}

/// `EINVAL`: the Mac says no to a setting it doesn't have, and that's passed on.
#[cfg(target_os = "macos")]
#[test]
fn what_the_mac_refuses_is_said() {
    let what = "do what there isn't";
    let number = Some(22);
    assert_eq!(set(FETCHES, 99, what), Err(Refused { what, number }));
    assert_eq!(set(99, OFF, what), Err(Refused { what, number }));
}

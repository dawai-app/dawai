//! How much memory the Mac has.

/// In bytes. Nothing if it can't be found out.
#[cfg(target_os = "macos")]
pub fn memory() -> Option<u64> {
    use std::ffi::{c_char, c_int, c_void};
    use std::ptr;

    // It's in the library that every program on a Mac has already.
    unsafe extern "C" {
        fn sysctlbyname(
            name: *const c_char,
            old: *mut c_void,
            old_size: *mut usize,
            new: *const c_void,
            new_size: usize,
        ) -> c_int;
    }

    let mut bytes = 0u64;
    let mut size = size_of::<u64>();
    // Safety: the name ends with a 0, and it writes at most `size` bytes, which is what `bytes` has. It's given nothing new,
    // so it changes nothing.
    let said = unsafe {
        sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut bytes).cast(),
            &raw mut size,
            ptr::null(),
            0,
        )
    };
    (said == 0 && size == size_of::<u64>() && bytes > 0).then_some(bytes)
}

/// The same for whatever else dawai is built on, to try it.
#[cfg(not(target_os = "macos"))]
pub fn memory() -> Option<u64> {
    let about = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = about
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))?;
    let kb: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kb.checked_mul(1024)
}

#[test]
fn it_is_between_what_a_computer_can_have() {
    let gb = memory().expect("it can be found out here") >> 30;
    assert!(gb < 4096, "{gb} GB");
}

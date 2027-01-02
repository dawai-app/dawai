//! What the person at this Mac is called.
use std::ffi::{CStr, c_char};
use std::mem::MaybeUninit;
use std::ptr;

/// The full name of their account, or its short one if it has no other. Nothing if it can't be found out.
pub fn account_name() -> Option<String> {
    let mut account = MaybeUninit::<libc::passwd>::uninit();
    let mut words: Vec<c_char> = vec![0; 16 << 10];
    let mut found = ptr::null_mut();
    // Safety: it writes to `account`, `found`, and at most as much as `words` has.
    let said = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            account.as_mut_ptr(),
            words.as_mut_ptr(),
            words.len(),
            &raw mut found,
        )
    };
    if said != 0 || found.is_null() {
        return None;
    }
    // Safety: it was found, so it's filled in, and its texts end with a 0 in `words`, which is still there.
    let (full, short) = unsafe {
        let account = account.assume_init();
        (text(account.pw_gecos), text(account.pw_name))
    };
    // Some systems have an office and a telephone number after it.
    let full = full.split(',').next().unwrap_or_default().trim();
    let name = if full.is_empty() { short.trim() } else { full };
    let name: String = name.chars().filter(|one| !one.is_control()).collect();
    (!name.is_empty()).then_some(name)
}

/// # Safety
/// It's nothing, or a text that ends with a 0.
unsafe fn text(at: *const c_char) -> String {
    match at.is_null() {
        true => String::new(),
        // Safety: whoever calls this says so.
        false => unsafe { CStr::from_ptr(at) }.to_string_lossy().into_owned(),
    }
}

//! Work that takes long and that nobody hears waits for work somebody does.

/// From now on whatever this thread does gives way to the rest of the Mac: to the sound and the window first of all. It's
/// for work somebody waits for, but that may take a while. No other thread changes. Anywhere but on a Mac it does nothing.
///
/// If the Mac refuses, the error is its number for why, and the thread goes on as it was. That's only less polite.
pub fn gives_way() -> Result<(), i32> {
    #[cfg(target_os = "macos")]
    {
        /// `QOS_CLASS_UTILITY` in the Mac's own `sys/qos.h`: for work that may take a while, such as an export.
        const UTILITY: u32 = 0x11;
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
        }
        // SAFETY: it takes two numbers and touches only the thread that calls it.
        match unsafe { pthread_set_qos_class_self_np(UTILITY, 0) } {
            0 => {}
            why => return Err(why),
        }
    }
    Ok(())
}

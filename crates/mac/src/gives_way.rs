//! Work that takes long and that nobody hears waits for work somebody does.

/// From now on whatever this thread does gives way to the rest of the Mac: to the sound and the window first of all. It's
/// for work somebody waits for, but that may take a while. Anywhere but on a Mac it does nothing.
pub fn gives_way() {
    #[cfg(target_os = "macos")]
    {
        /// `QOS_CLASS_UTILITY` in the Mac's own `sys/qos.h`: for work that may take a while, such as an export.
        const UTILITY: u32 = 0x11;
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
        }
        // SAFETY: it takes two numbers and touches only the thread that calls it. If it's refused, the thread goes on as it
        // was, which is only less polite.
        let _ = unsafe { pthread_set_qos_class_self_np(UTILITY, 0) };
    }
}

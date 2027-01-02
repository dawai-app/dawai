//! Work that takes long and that nobody hears waits for work somebody does.

/// From now on whatever this thread does gives way to the rest of the Mac: to the sound and the window first of all. It's
/// for work somebody waits for, but that may take a while. No other thread changes. On Linux it does the same with the thread's
/// nice value, and anywhere else it does nothing.
///
/// On Linux, whatever this thread starts from then on has that value too, threads and programs, and it can't be taken back. So
/// never start one from here that the sound or the song's thread waits for. Once a window has searched its folders, that goes for
/// four that its answers wait for: those that look into a song, rename one, put one in the Bin and show one. That's fine: when
/// there isn't enough for all, the music goes first.
///
/// If the system refuses, the error is its number for why, and the thread goes on as it was. That's only less polite.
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
    #[cfg(target_os = "linux")]
    {
        /// How nice it is then: 0 is usual, and 19 the most. At 10 it gets about a tenth of what a usual thread does, when there
        /// isn't enough for both.
        const NICE: i32 = 10;
        // SAFETY: both take only numbers. 0 is the thread that calls, because Linux keeps this for each thread.
        unsafe {
            // All of dawai can have been started nicer than that already. Less nice needs a permission.
            if libc::getpriority(libc::PRIO_PROCESS, 0) < NICE
                && libc::setpriority(libc::PRIO_PROCESS, 0, NICE) != 0
            {
                let why = std::io::Error::last_os_error();
                return Err(why.raw_os_error().unwrap_or_default());
            }
        }
    }
    Ok(())
}

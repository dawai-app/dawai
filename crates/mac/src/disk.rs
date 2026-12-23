//! How much room a disk has.
use std::ffi::CString;
use std::mem::MaybeUninit;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// How many bytes can still be written where this is. Nothing if it can't be found out, such as when it isn't there.
pub fn free_on_disk(path: &Path) -> Option<u64> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut about = MaybeUninit::<libc::statfs>::uninit();
    // Safety: the path ends with a 0, and it only writes in `about`, which has the size it wants.
    let said = unsafe { libc::statfs(path.as_ptr(), about.as_mut_ptr()) };
    if said != 0 {
        return None;
    }
    // Safety: it filled it in, because it said 0.
    let about = unsafe { about.assume_init() };
    // Not `statvfs`: on a Mac that counts in 32 bits, too few for a very large disk. The two systems have other types here.
    #[allow(clippy::unnecessary_cast)]
    (about.f_bavail as u64).checked_mul(about.f_bsize as u64)
}

#[test]
fn a_disk_has_some_room_and_what_isnt_there_has_none() {
    let here = free_on_disk(Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(here.is_some_and(|free| free > 0), "{here:?}");
    assert_eq!(free_on_disk(Path::new("/nowhere/at/all")), None);
}

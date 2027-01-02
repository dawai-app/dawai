//! A copy of a file that takes no room, on disks that can do that.
use std::io;
use std::path::Path;

/// Makes `to` of `from`, which is a plain file. Says no if the disk can't, or if they're on two. `to` is never replaced.
#[cfg(target_os = "macos")]
pub fn clones(from: &Path, to: &Path) -> io::Result<bool> {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let text = |path: &Path| CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other);
    let (from, to) = (text(from)?, text(to)?);
    // `CLONE_NOFOLLOW` in the system's sys/clonefile.h: it never goes through a link.
    const NO_FOLLOW: u32 = 1;
    // Safety: both are paths that end with a 0, and it writes in neither.
    match unsafe { libc::clonefile(from.as_ptr(), to.as_ptr(), NO_FOLLOW) } {
        0 => Ok(true),
        _ => match io::Error::last_os_error() {
            e if matches!(e.raw_os_error(), Some(libc::ENOTSUP | libc::EXDEV)) => Ok(false),
            e => Err(e),
        },
    }
}

/// Only a Mac's disks are asked.
#[cfg(not(target_os = "macos"))]
pub fn clones(_from: &Path, _to: &Path) -> io::Result<bool> {
    Ok(false)
}

#[test]
fn a_clone_is_the_same_and_replaces_nothing() {
    use std::fs;
    let place = std::env::temp_dir().join(format!("system-clones-{}", std::process::id()));
    fs::create_dir_all(&place).unwrap();
    let [rain, snow] = ["rain", "snow"].map(|name| place.join(name));
    fs::write(&rain, "rain").unwrap();
    if clones(&rain, &snow).unwrap() {
        assert_eq!(fs::read(&snow).unwrap(), b"rain");
        fs::write(&rain, "hail").unwrap();
        assert!(clones(&rain, &snow).is_err());
        assert_eq!(fs::read(&snow).unwrap(), b"rain");
    } else {
        assert!(!snow.exists());
    }
    fs::remove_dir_all(place).unwrap();
}

//! Where a file that's open is now, whoever moved it since.
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// Where the system says this open file is, with no link in it. **That alone isn't enough:** for a file that was deleted, or moved
/// to another disk, it's the old place, with no error, whatever is there by now (#2265). So look whether the file there is this one.
/// The Bin is a place like any other.
#[cfg(target_os = "macos")]
pub fn where_is(file: &File) -> io::Result<PathBuf> {
    let mut path = [0_u8; libc::PATH_MAX as usize];
    // Safety: it writes at most `PATH_MAX` bytes, with a 0 at the end, and `path` has room for those.
    let said = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETPATH, path.as_mut_ptr()) };
    if said == -1 {
        return Err(io::Error::last_os_error());
    }
    let end = path.iter().position(|byte| *byte == 0);
    Ok(OsStr::from_bytes(&path[..end.unwrap_or(path.len())]).into())
}

/// The same for tests on Linux, which would say that it's deleted.
#[cfg(target_os = "linux")]
pub fn where_is(file: &File) -> io::Result<PathBuf> {
    let said = std::fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd()))?;
    let said = said.as_os_str().as_bytes();
    Ok(OsStr::from_bytes(said.strip_suffix(b" (deleted)").unwrap_or(said)).into())
}

#[test]
fn a_file_is_found_where_it_is_now_and_a_deleted_one_where_it_was() {
    use std::fs;
    let place = std::env::temp_dir().join(format!("system-where-is-{}", std::process::id()));
    fs::create_dir_all(place.join("Rain")).unwrap();
    // The system's own folder for such things can be behind a link.
    let place = fs::canonicalize(place).unwrap();
    let rain = place.join("Rain/song");
    let file = File::create(&rain).unwrap();
    assert_eq!(where_is(&file).unwrap(), rain);
    for name in ["Snow", "Hail 2 🌧", "hail"] {
        let now = place.join(name);
        let was = where_is(&file).unwrap();
        fs::rename(was.parent().unwrap(), &now).unwrap();
        assert_eq!(where_is(&file).unwrap(), now.join("song"), "{name}");
    }
    let was = where_is(&file).unwrap();
    fs::remove_dir_all(place.join("hail")).unwrap();
    assert_eq!(where_is(&file).unwrap(), was);
    fs::remove_dir_all(place).unwrap();
}

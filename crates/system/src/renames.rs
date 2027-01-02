//! Another name for a folder, and never in the place of anything.
use std::ffi::CString;
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// Gives a folder another name on the same disk. Refused if anything has that name, also an empty folder, which an ordinary
/// rename would replace. The system looks and renames in one step, so nothing can come in between. On a disk that can't do that
/// it's refused too. Only its own name in other capitals is no other thing.
pub fn rename_onto_nothing(from: &Path, to: &Path) -> io::Result<()> {
    match at_once(from, to) {
        // On most of a Mac's disks `rain` is there if `Rain` is. Then both are this same folder, so nothing is replaced.
        Err(e) if e.kind() == ErrorKind::AlreadyExists && is_same(from, to) => fs::rename(from, to),
        went => went,
    }
}

fn is_same(one: &Path, other: &Path) -> bool {
    let which =
        |path: &Path| fs::symlink_metadata(path).map(|it| (it.is_dir(), it.dev(), it.ino()));
    match (which(one), which(other)) {
        (Ok(one), Ok(other)) => one.0 && one == other,
        _ => false,
    }
}

fn at_once(from: &Path, to: &Path) -> io::Result<()> {
    let text = |path: &Path| CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other);
    let (from, to) = (text(from)?, text(to)?);
    // Safety: both are paths that end with a 0, and it writes in neither.
    #[cfg(target_os = "macos")]
    let went = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) };
    // Safety: the same.
    #[cfg(target_os = "linux")]
    let went = unsafe {
        let here = libc::AT_FDCWD;
        libc::renameat2(
            here,
            from.as_ptr(),
            here,
            to.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    match went {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

#[test]
fn nothing_is_ever_replaced() {
    let place = std::env::temp_dir().join(format!("system-renames-{}", std::process::id()));
    let at = |name: &str| place.join(name);
    for folder in ["Rain", "Empty", "Full"] {
        fs::create_dir_all(at(folder)).unwrap();
    }
    fs::write(at("Rain/song"), "rain").unwrap();
    fs::write(at("Full/song"), "full").unwrap();
    fs::write(at("File"), "file").unwrap();
    std::os::unix::fs::symlink("nowhere", at("Link")).unwrap();
    for taken in ["Empty", "Full", "File", "Link"] {
        let no = rename_onto_nothing(&at("Rain"), &at(taken)).unwrap_err();
        assert_eq!(no.kind(), ErrorKind::AlreadyExists, "{taken}");
    }
    assert!(rename_onto_nothing(&at("Snow"), &at("Hail")).is_err());
    for name in ["rain", "Snow"] {
        let from = if name == "rain" { "Rain" } else { "rain" };
        rename_onto_nothing(&at(from), &at(name)).unwrap();
        let all = fs::read_dir(&place).unwrap();
        let all: Vec<_> = all.map(|one| one.unwrap().file_name()).collect();
        assert!(all.iter().any(|one| one == name), "{all:?}");
        assert_eq!(all.len(), 5);
    }
    assert_eq!(fs::read(at("Snow/song")).unwrap(), b"rain");
    assert_eq!(fs::read(at("Full/song")).unwrap(), b"full");
    fs::remove_dir_all(place).unwrap();
}

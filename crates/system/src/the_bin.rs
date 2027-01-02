//! The Mac's own Bin.
use std::path::Path;

/// Why something isn't in the Bin. It's where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotBinned {
    /// The disk that it's on has none, such as many on a network. Anything but a Mac has none either.
    NoBin,
    NotAllowed,
    /// What the system said, for the log. There's no path in it.
    Failed(String),
}

/// Puts this file or folder in the Bin, whole. It can be put back in Finder. If something in the Bin has that name, the Mac gives
/// this one another. **Nothing is ever deleted:** without a Bin it stays where it is.
///
/// Every disk has a Bin of its own, so nothing is copied. It waits for the disk, so not on a thread that others wait for.
pub fn move_to_bin(path: &Path) -> Result<(), NotBinned> {
    if !path.is_absolute() {
        return Err(NotBinned::Failed("it isn't a whole path".into()));
    }
    goes(path)
}

#[cfg(not(target_os = "macos"))]
fn goes(_: &Path) -> Result<(), NotBinned> {
    Err(NotBinned::NoBin)
}

#[cfg(target_os = "macos")]
fn goes(path: &Path) -> Result<(), NotBinned> {
    use objc2_foundation::{NSFileManager, NSURL};
    // What the Mac makes on the way is let go at the end of this, because the thread has no such pool of its own.
    objc2::rc::autoreleasepool(|_| {
        let url = NSURL::from_directory_path(path);
        let url = url.ok_or_else(|| NotBinned::Failed("the Mac can't take its name".into()))?;
        let files = NSFileManager::defaultManager();
        let went = files.trashItemAtURL_resultingItemURL_error(&url, None);
        went.map_err(|e| why(&e.domain().to_string(), e.code() as i64))
    })
}

/// By the numbers in the Mac's own `FoundationErrors.h`. Its words can have a path in them.
#[cfg(any(target_os = "macos", test))]
fn why(domain: &str, code: i64) -> NotBinned {
    /// `NSFeatureUnsupportedError`
    const NO_BIN: i64 = 3328;
    /// `NSFileWriteNoPermissionError`
    const NO_PERMISSION: i64 = 513;
    /// `NSFileWriteVolumeReadOnlyError`
    const READ_ONLY: i64 = 642;
    match (domain, code) {
        ("NSCocoaErrorDomain", NO_BIN) => NotBinned::NoBin,
        ("NSCocoaErrorDomain", NO_PERMISSION | READ_ONLY) => NotBinned::NotAllowed,
        _ => NotBinned::Failed(format!("{domain} {code}")),
    }
}

/// What's really put in the Bin was tried on one of GitHub's Macs (#2270): a test that did it would fill a person's own.
#[test]
fn what_cant_go_in_the_bin_says_why() {
    for path in ["Rain.dawai", "-a", ""] {
        let why = move_to_bin(Path::new(path));
        let not_whole = NotBinned::Failed("it isn't a whole path".into());
        assert_eq!(why, Err(not_whole), "{path}");
    }
    let cocoa = |code| why("NSCocoaErrorDomain", code);
    assert_eq!(cocoa(3328), NotBinned::NoBin);
    assert_eq!(cocoa(513), NotBinned::NotAllowed);
    assert_eq!(cocoa(4), NotBinned::Failed("NSCocoaErrorDomain 4".into()));
    let other = NotBinned::Failed("NSPOSIXErrorDomain 513".into());
    assert_eq!(why("NSPOSIXErrorDomain", 513), other);
}

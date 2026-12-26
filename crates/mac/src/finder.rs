//! Shows a person where something is on their Mac.
use std::path::Path;
use std::process::{Command, Stdio};

/// Opens a Finder window with this file or folder selected in it. Nothing in it is opened or changed. It waits for the Mac, so
/// not on a thread that others wait for. An error is for whoever reads the log.
pub fn show_in_finder(path: &Path) -> Result<(), String> {
    // So that it's never taken for one of `open`'s own words, or for a place that depends on where dawai was started.
    if !path.is_absolute() {
        return Err("it isn't a whole path".into());
    }
    if !cfg!(target_os = "macos") {
        return Err("only a Mac has Finder".into());
    }
    // The Mac's own program for this. `-R` only shows: without it the file would be opened.
    let open = Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    match open.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&open.stderr).trim().into()),
    }
}

/// What's shown for real is for the Tester: a test that did it would open windows on a person's Mac.
#[test]
fn only_a_whole_path_is_shown() {
    for path in ["Song.wav", "-a", ""] {
        let why = show_in_finder(Path::new(path));
        assert_eq!(why, Err("it isn't a whole path".into()), "{path}");
    }
}

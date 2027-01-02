//! Taking a closed song away from where it is, whole.
use super::IN_USE;
use super::agreed::takes;
use super::disk::{is_it, which};
use std::io::{self, ErrorKind};
use std::path::Path;

/// Nobody can open the song in this folder while `goes` takes the folder somewhere else, and `goes` only runs if nobody has it open.
/// What `goes` says is passed on. An error is that it wasn't asked, and then nothing has changed.
pub fn take_away<T>(at: &Path, goes: impl FnOnce() -> T) -> io::Result<T> {
    let in_use = takes(at)?;
    // The lock has to be that of the song that's here now: somebody can have put another one in its place.
    if !is_it(at, which(&in_use.metadata()?)) {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            format!("{IN_USE} is another one by now"),
        ));
    }
    let went = goes();
    // Closing the file isn't enough: a program that's being started right now has it open for a moment too.
    let _ = in_use.unlock();
    Ok(went)
}

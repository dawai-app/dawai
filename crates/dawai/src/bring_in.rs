//! Brings a sound file from the Mac into the song. It begins with an opened file and the name it had, so nothing here knows
//! what a path is, but for one line: `song::folders` opens what an agent named, or says why it can't.
//!
//! What's played is the copy in the song's folder, read back from there. So what's heard now is what's heard after dawai is
//! opened again, and the original can be moved or deleted. It's only ever read.
//!
//! All of it waits for the disk, so never on the song's thread.
use crate::browser::Browser;
use crate::fresh::Fresh;
use crate::memory::Full;
use song::folders::{self, NotOpened};
use song::saving::{Ending, Found};
use sound_files::{Kind, SoundFile, Unreadable};
use std::fs::File;
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tools::{BroughtIn, Imported, NotImported, Recording};

/// 40 dB over full level. No recording is that loud, and a damaged one can be: a few wrong bytes make any number at all.
pub(crate) const TOO_LOUD: f32 = 100.0;

/// The most bytes one sample takes in any file.
const BIGGEST: u64 = 8;
/// What a file may have in it besides its sound, such as a cover and tags. All of it is copied into the song.
const BESIDES: u64 = 50_000_000;

/// How much stays free on the disk. The song itself has to be saved too, and so does everything else on the Mac.
const STAYS_FREE: u64 = 1_000_000_000;

/// For one edit, on a thread of its own.
pub struct Importer {
    pub fresh: Fresh,
    /// For a path that begins with `~/`.
    pub home: Option<PathBuf>,
    /// The folders that a person picked.
    pub folders: Option<Arc<Browser>>,
}

impl tools::Importer for Importer {
    fn bring_in(&self, file: &str, is_wanted: &dyn Fn() -> bool) -> Result<Imported, NotImported> {
        let open = folders::open_named(file, self.home.as_deref());
        let open = open.map_err(|why| match why {
            NotOpened::NotWhole => NotImported::NotWhole,
            NotOpened::NotThere => NotImported::NotThere,
            NotOpened::NotAFile => NotImported::NotAFile,
            NotOpened::OnlyOnline => NotImported::OnlyOnline,
            NotOpened::Failed(e) => no_access(&e),
        })?;
        let source = Path::new(file).file_name().unwrap_or_default();
        bring_in(open, &source.to_string_lossy(), &self.fresh, is_wanted)
    }

    fn bring_found(
        &self,
        number: u64,
        is_wanted: &dyn Fn() -> bool,
    ) -> Result<Imported, (Option<String>, NotImported)> {
        match &self.folders {
            Some(folders) => folders.brings_in(number, &self.fresh, is_wanted),
            None => Err((None, NotImported::NotListed)),
        }
    }
}

/// Copies this file into the song's folder and reads the copy. `source` is the name it had, without its folder: that's all the
/// song keeps of where it came from. If no edit uses it, it goes again with what this gives.
pub fn bring_in(
    file: File,
    source: &str,
    fresh: &Fresh,
    is_wanted: &dyn Fn() -> bool,
) -> Result<Imported, NotImported> {
    // What can be known without reading all of it is refused before anything is copied.
    let same = file.try_clone().map_err(|e| no_access(&e))?;
    let goes_on = |_| match is_wanted() {
        true => ControlFlow::Continue(()),
        false => ControlFlow::Break(()),
    };
    let looked = SoundFile::of(same, goes_on).map_err(unreadable)?;
    let (kind, frames, bytes) = (looked.kind, looked.frames, looked.bytes);
    let of_sound = frames.saturating_mul(looked.channels as u64 * BIGGEST);
    if looked.is_film || bytes > of_sound.saturating_add(BESIDES) {
        return Err(NotImported::MostlyOther);
    }
    drop(looked);
    fresh.room_for(frames).map_err(full)?;
    if fills_the_disk(bytes, fresh.free_on_disk()) {
        let why = "the disk would be almost full";
        return Err(NotImported::NotCopied(why.into()));
    }

    let not_copied = |e: io::Error| match is_wanted() {
        true => NotImported::NotCopied(reason(&e)),
        false => NotImported::Stopped,
    };
    let mut from = &file;
    from.seek(SeekFrom::Start(0)).map_err(not_copied)?;
    let ending = match kind {
        Kind::Wav => Ending::Wav,
        Kind::Aiff => Ending::Aiff,
        Kind::Flac => Ending::Flac,
        Kind::Mp3 => Ending::Mp3,
        Kind::M4a => Ending::M4a,
    };
    let (name, held) = fresh
        .copy_in(WhileWanted(from, is_wanted), ending)
        .map_err(not_copied)?;

    let damaged = || unreadable(Unreadable::Damaged(None));
    let path = match fresh.find(&name).map_err(not_copied)? {
        Found::At(path) => path,
        Found::Missing | Found::Changed => return Err(damaged()),
    };
    let copy = File::open(&path).map_err(not_copied)?;
    let copy = SoundFile::of(copy, goes_on).map_err(unreadable)?;
    // Someone may have written in the original meanwhile.
    if copy.frames != frames {
        return Err(damaged());
    }
    fresh.takes_room(&name, frames).map_err(full)?;
    let about = (copy.rate, copy.channels as i64, copy.note, copy.loops);
    let (rate, channels, note, loops) = about;
    let sound = copy.read(goes_on).map_err(unreadable)?;
    // What it's told at the very end doesn't stop it any more.
    if !is_wanted() {
        return Err(NotImported::Stopped);
    }
    if sound.iter().flatten().any(|x| x.abs() > TOO_LOUD) {
        return Err(damaged());
    }
    let whole = |at: u64| i64::try_from(at).ok();
    Ok(Imported {
        new: BroughtIn {
            file: name,
            recording: Recording {
                rate,
                // This copies it once, so for a moment it takes twice as much.
                sound: sound.into(),
            },
            held,
        },
        source: source.into(),
        channels,
        // The highest there is in a song.
        note: note.map(|note| note.min(127.0)),
        loops: loops.and_then(|(from, to)| whole(from).zip(whole(to))),
    })
}

/// If nobody knows how much is free, the disk itself says when it's full.
pub(crate) fn fills_the_disk(bytes: u64, free: Option<u64>) -> bool {
    free.is_some_and(|free| free < bytes.saturating_add(STAYS_FREE))
}

/// Reads a file for as long as someone wants it.
struct WhileWanted<'a>(&'a File, &'a dyn Fn() -> bool);

impl Read for WhileWanted<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match (self.1)() {
            true => self.0.read(into),
            false => Err(io::Error::other("nobody waits for it any more")),
        }
    }
}

fn full(Full { needs, used, limit }: Full) -> NotImported {
    NotImported::DoesntFit {
        needs,
        room: limit.saturating_sub(used),
        limit,
    }
}

fn unreadable(why: Unreadable) -> NotImported {
    match why {
        Unreadable::NoAccess(e) => no_access(&e),
        Unreadable::NotSound => NotImported::NotSound,
        Unreadable::Unsupported(..) => NotImported::Unsupported(why.to_string()),
        Unreadable::Empty | Unreadable::CutShort(_) | Unreadable::Damaged(_) => {
            NotImported::Damaged(why.to_string())
        }
        Unreadable::TooBig => no_memory(),
        Unreadable::Stopped => NotImported::Stopped,
    }
}

/// It's too long for what the Mac has left, whatever recordings may take.
pub(crate) fn no_memory() -> NotImported {
    NotImported::NoAccess("there isn't enough memory for it".into())
}

fn no_access(e: &io::Error) -> NotImported {
    match e.kind() {
        ErrorKind::PermissionDenied => NotImported::NotAllowed,
        _ => NotImported::NoAccess(reason(e)),
    }
}

/// `No space left on device`: the Mac's own words, without their number, and never with a path in them.
pub(crate) fn reason(e: &io::Error) -> String {
    let says = match e.raw_os_error() {
        Some(number) => io::Error::from_raw_os_error(number).to_string(),
        None => e.kind().to_string(),
    };
    let words = says.split(" (os error").next();
    words.unwrap_or(&says).into()
}

#[cfg(test)]
mod tests;

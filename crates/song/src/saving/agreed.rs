//! What a song's folder was called when that was last the song's own name too, and giving a folder another name.
//!
//! It's in a small file in the folder: `{"folder":"Rain"}`. If the two names differ when the song is
//! opened, it tells who changed theirs: if the folder is still called that, the song was renamed in dawai, and if not, somebody
//! renamed the folder in Finder. An older dawai doesn't look at it. Without it nothing is lost but that.
use super::disk::{Disk, Folder, swap_in};
use super::{IN_USE, is_song, sync_names};
use crate::folders::{self, NotTaken};
use serde_json::{Value, json};
use std::io::{self, ErrorKind};
use std::path::Path;

const AGREED: &str = "name.json";

/// Of a song that's open.
#[derive(Debug)]
pub struct Agreed {
    disk: Folder,
    name: Option<String>,
}

impl Agreed {
    /// A file that can't be read is as good as none.
    pub(super) fn read(mut disk: Folder) -> Agreed {
        let read = disk.read(AGREED).ok().flatten();
        let said: Option<Value> = read.and_then(|read| serde_json::from_slice(&read).ok());
        let name = said.and_then(|said| said["folder"].as_str().map(String::from));
        Agreed { disk, name }
    }

    /// What the folder was called then. Nothing in a song from before there was such a file.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The song and its folder are both called this now, and the song's own files say so already.
    pub fn is(&mut self, name: &str) {
        if self.name() == Some(name) {
            return;
        }
        let written = write(&mut self.disk, name);
        self.name = written.is_ok().then(|| name.into());
    }
}

/// What a closed song's folder was called when that was last its own name too, if that's known.
pub fn agreed_name(at: &Path) -> Option<String> {
    Agreed::read(Folder::new(at.into(), None)).name
}

/// If there's no room for it the old one goes too: a wrong one would be worse than none.
pub(super) fn write(disk: &mut impl Disk, name: &str) -> io::Result<()> {
    let says = json!({"folder": name});
    let written = swap_in(disk, AGREED, format!("{says}\n").as_bytes());
    if written.is_err() {
        let _ = disk.remove(AGREED);
    }
    written
}

/// Gives the folder of a song that's closed another name, `name`, which makes its path `to`. Nobody can open the song
/// meanwhile. `moves` renames a folder, and refuses if there's anything at `to`.
///
/// After an error it's still where it was. Otherwise it says whether the new name is sure to be on disk.
pub fn move_folder(
    at: &Path,
    to: &Path,
    name: &str,
    moves: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<bool> {
    if !is_song(at) {
        return Err(ErrorKind::NotFound.into());
    }
    let in_use = folders::take(&at.join(IN_USE)).map_err(|not| match not {
        NotTaken::InUse => io::Error::other("the song is open"),
        NotTaken::IsALink => io::Error::other(format!("{IN_USE} is a link")),
        // Another dawai could have it open.
        NotTaken::CantLock(_, e) | NotTaken::Failed(e) => e,
    })?;
    moves(at, to)?;
    let synced = to.parent().is_none_or(|folder| sync_names(folder).is_ok());
    // If that fails, or dawai ends before it: the two names are the same now, so the next opening writes it.
    let _ = write(&mut Folder::new(to.into(), Some(in_use)), name);
    Ok(synced)
}

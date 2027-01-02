//! What a song's folder was called when that was last the song's own name too, and giving a folder another name.
//!
//! It's in a small file in the folder: `{"folder":"Rain"}`. If the two names differ when the song is
//! opened, it tells who changed theirs: if the folder is still called that, the song was renamed in dawai, and if not, somebody
//! renamed the folder in Finder. An older dawai doesn't look at it. Without it nothing is lost but that.
use super::disk::{Disk, Folder, swap_in};
use super::{IN_USE, is_song, sync_names};
use crate::folders::{self, NotTaken};
use serde_json::{Value, json};
use std::fs::File;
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
    let in_use = takes(at)?;
    moves(at, to)?;
    let synced = is_synced(to);
    // If that fails, or dawai ends before it: the two names are the same now, so the next opening writes it.
    let _ = write(&mut Folder::new(to.into(), Some(in_use)), name);
    Ok(synced)
}

/// The same, but it's the folder that gets a new name, as if somebody had renamed it in Finder. The song isn't read. It gets the name
/// itself when it's next opened, because [`AGREED`] still has another one then. If that can't be seen to, nothing is renamed.
///
/// After an error the song is where it was, and would still get the same name as before.
pub fn rename_folder(
    at: &Path,
    to: &Path,
    moves: impl FnOnce(&Path, &Path) -> io::Result<()>,
) -> io::Result<bool> {
    let name = |path: &Path| {
        path.file_stem()
            .and_then(|name| name.to_str().map(String::from))
    };
    let (Some(was), Some(new)) = (name(at), name(to)) else {
        return Err(io::Error::other("its name isn't text"));
    };
    let mut folder = Folder::new(at.into(), Some(takes(at)?));
    let agreed = Agreed::read(folder.another());
    // Any other name there stays. It can be from before somebody renamed the folder in Finder, and if this one's were written now and
    // dawai stopped before the folder is renamed, the next opening would take that back.
    let is_other = |name: &str| name.to_lowercase() != new.to_lowercase();
    if !agreed.name().is_some_and(is_other) {
        // Not `write`, which takes the old one away if there's no room.
        let says = json!({"folder": was});
        swap_in(&mut folder, AGREED, format!("{says}\n").as_bytes())?;
    }
    moves(at, to)?;
    Ok(is_synced(to))
}

/// Nobody can open the song as long as this is kept.
pub(super) fn takes(at: &Path) -> io::Result<File> {
    if !is_song(at) {
        return Err(ErrorKind::NotFound.into());
    }
    folders::take(&at.join(IN_USE)).map_err(|not| match not {
        NotTaken::InUse => io::Error::new(ErrorKind::ResourceBusy, "the song is open"),
        NotTaken::IsALink => io::Error::other(format!("{IN_USE} is a link")),
        // Another dawai could have it open.
        NotTaken::CantLock(_, e) | NotTaken::Failed(e) => e,
    })
}

fn is_synced(to: &Path) -> bool {
    to.parent().is_none_or(|folder| sync_names(folder).is_ok())
}

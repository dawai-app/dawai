//! One of dawai's own small files, in its folder: the key for agents, and which agents there are. Only this user can
//! read it, from the moment it's made.
use std::fs::{self, File, Permissions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

const ONLY_THIS_USER: u32 = 0o600;

/// Got from [`Folder::keeps`](crate::folder::Folder::keeps).
#[derive(Clone, Debug)]
pub struct Kept {
    folder: PathBuf,
    name: &'static str,
}

impl Kept {
    pub(crate) fn new(folder: PathBuf, name: &'static str) -> Kept {
        Kept { folder, name }
    }

    /// Nothing, if it was never written. It may be damaged, and then not even be text.
    pub fn read(&self) -> io::Result<Option<Vec<u8>>> {
        let path = self.path();
        match fs::read(&path) {
            Ok(text) => {
                // Such as after a copy back from somewhere else.
                fs::set_permissions(&path, Permissions::from_mode(ONLY_THIS_USER))?;
                Ok(Some(text))
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Puts this in the place of what was there. It's on disk when this returns. After a crash it's one or the other.
    pub fn write(&self, text: &str) -> io::Result<()> {
        let new = self.folder.join(format!("{}.new", self.name));
        // Left from a crash.
        match fs::remove_file(&new) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .mode(ONLY_THIS_USER)
            .open(&new)?;
        let written = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_all());
        if let Err(e) = written.and_then(|()| fs::rename(&new, self.path())) {
            let _ = fs::remove_file(&new);
            return Err(e);
        }
        File::open(&self.folder)?.sync_all()
    }

    /// Gives it another name, for a person to look at. Nothing reads it any more.
    pub fn set_aside(&self) -> io::Result<()> {
        fs::rename(
            self.path(),
            self.folder.join(format!("{}.damaged", self.name)),
        )
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.folder.join(self.name)
    }
}

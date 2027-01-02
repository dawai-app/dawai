//! A song's own folder, for what's in it while it isn't open. [`song::saving::inside`] reads the song, and this hands it the files:
//! on the library's threads and by the same rules as in any folder, so it only reads, fetches nothing and holds up nobody. No link
//! is followed, neither on the way to the song nor in it. Only a file that's called as dawai calls a recording is ever opened as one.
use super::{Asked, Fault, Folder, Here, Library, Open, Picked, Sort, Sound, Step, What, Why};
use song::folders::NotOpened;
use song::saving::inside::{Fingerprint, Looks, Of, places};
use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Where a song is, and what hangs together with it: a disk that hangs is only asked by one thread. Nobody else is told where.
#[derive(Clone)]
pub struct SongFolder {
    at: PathBuf,
    on: Folder,
}

impl SongFolder {
    /// `on`: the folder that it was found in, or [`Folder::of_songs`].
    pub(crate) fn new(at: PathBuf, on: Folder) -> SongFolder {
        SongFolder { at, on }
    }
}

impl Folder {
    /// For songs that are in none that was picked. It can't be looked through.
    pub(crate) fn of_songs() -> Folder {
        Folder(Arc::new(Picked {
            picked: None,
            is_read: AtomicBool::new(false),
        }))
    }
}

/// A sound to read.
#[derive(Clone)]
pub enum ToRead {
    /// A file in a picked folder.
    Found(Sound),
    /// A recording in this song, by the sample's `file`.
    Recording(SongFolder, String),
}

impl ToRead {
    pub(super) fn folder(&self) -> &Folder {
        match self {
            ToRead::Found(sound) => sound.folder.picked(),
            ToRead::Recording(song, _) => &song.on,
        }
    }
}

impl From<&Sound> for ToRead {
    fn from(sound: &Sound) -> ToRead {
        ToRead::Found(sound.clone())
    }
}

impl From<&ToRead> for ToRead {
    fn from(one: &ToRead) -> ToRead {
        one.clone()
    }
}

impl Library {
    /// Looks into this song, on a thread that may hang. It goes beside everything else, and one song at a time. While something
    /// hangs in the same folder, `then` hears at once that the disk isn't answering, as with [`open`](Self::open).
    pub fn looks_inside(
        &self,
        song: &SongFolder,
        then: impl FnOnce(Result<Inside<'_>, Why>) + Send + 'static,
    ) -> Asked {
        let song = song.clone();
        let on = song.on.clone();
        self.ask(Sort::Inside, &on, move |here| match here {
            Ok(here) if !here.life.is_wanted() => {}
            Ok(here) => then(match here.finds_song(&song.at) {
                Ok(at) => Ok(Inside { here, at }),
                Err(fault) => Err(here.not_inside(fault)),
            }),
            Err(why) => then(Err(why)),
        })
    }
}

/// A song that's looked into. It gives [`song::saving::inside`] its files.
pub struct Inside<'a> {
    here: &'a Here<'a>,
    /// Where it really is.
    at: PathBuf,
}

impl Inside<'_> {
    /// Whether the song is where it was, after it was read. If it went meanwhile, such as into the Bin, what was read isn't all of it,
    /// and it would seem to be damaged.
    pub fn is_still_here(&self) -> Result<(), Why> {
        let found = self.here.finds_song(&self.at);
        found.map(drop).map_err(|fault| self.here.not_inside(fault))
    }
}

impl<'a> Looks for Inside<'a> {
    type No = Why;
    type File = Reads<'a>;

    fn open(&mut self, name: &str) -> Result<Option<(Reads<'a>, u64)>, Why> {
        let at = self.at.join(name);
        let here = self.here;
        let file = match here.does(Step::Opens, |disk| disk.open(&at)) {
            Ok(file) => file,
            Err(not) if is_not_there(&not) => return Ok(None),
            Err(not) => return Err(here.not_inside(Fault::not_opened(not))),
        };
        let seen = here.does(Step::Reads, |_| file.metadata());
        let bytes = seen.map_err(|e| self.failed(e))?.len();
        Ok(Some((Reads { here, file }, bytes)))
    }

    fn size(&mut self, name: &str) -> Result<Option<u64>, Why> {
        let at = self.at.join(name);
        let here = self.here;
        let look = here.finds(&at).and_then(|real| match real == at {
            true => here.looks(&at),
            false => Err(Fault::new(Step::Looks, Why::Gone)),
        });
        match look {
            Ok(look) => Ok((look.is == What::File).then_some(look.bytes)),
            Err(fault) if fault.why == Why::Gone => Ok(None),
            Err(fault) => Err(here.not_inside(fault)),
        }
    }

    fn names(&mut self, folder: &str, of: Of) -> Result<Vec<String>, Why> {
        match self.here.names(&self.at.join(folder), of) {
            Ok(names) => Ok(names),
            Err(fault) if fault.why == Why::Gone => Ok(vec![]),
            Err(fault) => Err(self.here.not_inside(fault)),
        }
    }

    fn failed(&mut self, e: io::Error) -> Why {
        self.here.not_inside(Fault::of(Step::Reads, &e))
    }
}

/// A file that's open to read. Each piece is a sign that the disk answers, and it ends as soon as nobody wants it any more.
pub struct Reads<'a> {
    here: &'a Here<'a>,
    file: File,
}

impl Read for Reads<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        if !self.here.life.is_wanted() {
            return Err(io::Error::other("nobody wants it any more"));
        }
        let file = &mut self.file;
        self.here.does(Step::Reads, |disk| disk.read(file, into))
    }
}

impl Open<'_> {
    /// Reads through all of it, to see whether it's what this name of a recording says, and goes back to its start. `goes_on` is asked
    /// a few times a second. Nothing, if that or anyone who asked for it says no.
    pub fn is_still(
        &mut self,
        file: &str,
        goes_on: impl Fn() -> bool,
    ) -> Result<Option<bool>, Why> {
        /// A slow disk has to give a sign of itself well within the time after which it counts as hanging.
        const PIECE: usize = 128 << 10;
        let (mut print, mut piece) = (Fingerprint::default(), vec![0; PIECE]);
        loop {
            if !self.goes_on() || !goes_on() {
                return Ok(None);
            }
            match self.read(&mut piece)? {
                0 => break,
                has => print.add(&piece[..has]),
            }
        }
        let went = self.here.does(Step::Reads, |_| self.file.rewind());
        went.map_err(|e| self.failed(&e))?;
        Ok(Some(print.is_of(file)))
    }
}

/// Also if it's a link, or there's one on the way.
fn is_not_there(not: &NotOpened) -> bool {
    matches!(
        not,
        NotOpened::NotThere | NotOpened::NotAFile | NotOpened::NotWhole
    )
}

impl Here<'_> {
    /// Where this song really is, if it's still a folder there and no link, and not the other app's.
    fn finds_song(&self, at: &Path) -> Result<PathBuf, Fault> {
        let gone = Fault::new(Step::Finds, Why::Gone);
        let (Some(folder), Some(name)) = (at.parent(), at.file_name()) else {
            return Err(gone);
        };
        // A folder on the way can have become a link since the song was listed.
        if self.finds(folder)? != folder {
            return Err(gone);
        }
        let at = folder.join(name);
        let look = self.looks(&at)?;
        if look.is != What::Folder || !self.does(Step::Finds, |disk| disk.is_ours(&at)) {
            return Err(gone);
        }
        match look.is_only_online {
            true => Err(Fault::new(Step::Looks, Why::OnlyOnline)),
            false => Ok(at),
        }
    }

    /// Opens the recording that this song calls `file`, whatever its ending is now.
    pub(super) fn opens_recording(&self, song: &SongFolder, file: &str) -> Result<File, Why> {
        let went = self.finds_song(&song.at).and_then(|song| {
            for name in places(file) {
                let at = song.join(name);
                match self.does(Step::Opens, |disk| disk.open(&at)) {
                    Err(not) if is_not_there(&not) => {}
                    went => return went.map_err(Fault::not_opened),
                }
            }
            Err(Fault::new(Step::Opens, Why::Gone))
        });
        went.map_err(|fault| self.not_inside(fault))
    }

    /// What's right in this folder, which has to be where its path says.
    fn names(&self, at: &Path, of: Of) -> Result<Vec<String>, Fault> {
        let gone = Fault::new(Step::Looks, Why::Gone);
        let look = self.looks(at)?;
        if look.is != What::Folder {
            return Err(gone);
        }
        if look.is_only_online {
            return Err(Fault::new(Step::Looks, Why::OnlyOnline));
        }
        let cant = |e: io::Error| Fault::of(Step::Lists, &e);
        let mut list = self.does(Step::Lists, |disk| disk.list(at)).map_err(cant)?;
        // A link can have been put in its place in between, and would lead elsewhere.
        if self.finds(at)? != at || self.looks(at)?.which != look.which {
            return Err(gone);
        }
        let wanted = match of {
            Of::Files => What::File,
            Of::Folders => What::Folder,
        };
        let mut names = vec![];
        while self.life.is_wanted()
            && let Some(one) = self.does(Step::Lists, |_| list.next())
        {
            let (name, is) = one.map_err(cant)?;
            // No name of ours has anything else in it.
            if is == wanted
                && let Ok(name) = name.into_string()
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    /// Says in the log that something in a song couldn't be read, unless nobody wants it any more, and gives why.
    fn not_inside(&self, fault: Fault) -> Why {
        match self.life.is_wanted() && fault.why != Why::Gone {
            true => self.not_a_file(fault),
            false => fault.why,
        }
    }
}

#[cfg(test)]
mod tests;

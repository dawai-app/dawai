//! "Save as": the open song goes on in a new folder with everything it has, and the old one stays as it was at one change. Nobody who
//! works on it has to wait. "Save as" in plan/song-format.md has the decisions.
//!
//! 1. [`Half::make`], on a thread of its own, makes the new song under a hidden name: its recordings and versions are copied, and all the
//!    rest is written from memory, so that it also works when the old song can't be saved.
//! 2. [`Half::holds`] copies what came in meanwhile, and lets no more recordings in until what it gives is dropped.
//! 3. [`Saver::goes_on_in`] has the thread that saves do the step, between two changes. First the new folder gets everything up to that
//!    change, and its name. Only then is it the open song's, for everybody who has its [`Place`]. What comes later goes there alone.
//! 4. [`Closes`] closes the old song, on another thread.
//!
//! **Until the new folder has its name nothing is taken from the old song,** and after any error that one goes on as if nothing had been.
//!
//! [`Saver::goes_on_in`]: super::Saver::goes_on_in
use super::disk::{Disk, Folder, Place};
use super::samples::{Samples, fingerprint_in, read_through};
use super::write::{Whole, Writer};
use super::{
    BESIDE, IN_USE, Note, SAMPLES, Trouble, agreed, in_words, is_full, sync_names, versions,
};
use crate::aside::{LOT, Numbers};
use crate::folders::{self, NotTaken};
use crate::{Change, Fact, Id, Kind, Record, Records};
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard};

/// So many bytes of the new song's disk stay free, whatever is copied.
const KEEPS_FREE: u64 = 1_000_000_000;

/// What it asks of whoever wants it.
pub trait Helps: Send + Sync {
    /// Once this is false it stops, and leaves nothing of the new song. It's asked between small pieces of each recording.
    fn goes_on(&self) -> bool {
        true
    }
    /// How far the copying is, from 0 to 1.
    fn is_at(&self, _done: f64) {}
    /// How many bytes can still be written where this is, if that's known.
    fn free(&self, _at: &Path) -> Option<u64> {
        None
    }
    /// Makes the file `to` of `from` so that it takes no room. Says no if these disks can't.
    fn clones(&self, _from: &Path, _to: &Path) -> io::Result<bool> {
        Ok(false)
    }
    /// Gives a folder another name, and refuses if there's anything by that.
    fn gives_name(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// For tests: this has just been done.
    fn has_done(&self, _what: &str) {}
}

/// Why there's no new song. The old one goes on as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CantSaveAs {
    /// There's something by that name already.
    Taken,
    /// [`Helps::goes_on`] said so.
    Stopped,
    /// Or nearly: some of it has to stay free.
    DiskFull,
    /// The folder it was to go in isn't there.
    NoFolder,
    NotAllowed,
    /// In words for a person, without a full stop.
    Couldnt(String),
}

impl From<io::Error> for CantSaveAs {
    fn from(e: io::Error) -> CantSaveAs {
        match e.kind() {
            _ if is_full(&e) => CantSaveAs::DiskFull,
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => CantSaveAs::NotAllowed,
            _ => CantSaveAs::Couldnt(in_words(&e).0),
        }
    }
}

/// The new song until it has its name. If it never gets one, nothing of it is left once this goes.
pub struct Half {
    /// Nothing before it's whole, and once the thread that saves goes on with it.
    writer: Option<Writer<Folder>>,
    /// Where it is now, and where it's to be.
    at: PathBuf,
    to: PathBuf,
    helps: Arc<dyn Helps>,
    /// The recordings it has by now.
    has: BTreeSet<String>,
    /// Every recording that something in the song needs, each with what it's called.
    needs: BTreeMap<String, String>,
    /// The bytes of the recordings that have been read, and how many there are.
    read: u64,
    all: u64,
}

/// No recording comes in while somebody has this.
pub struct Holds<'a>(#[allow(dead_code)] MutexGuard<'a, Folder>);

/// The song goes on in the new folder.
#[derive(Debug)]
pub struct WentOn {
    /// What couldn't be brought along, by name: recordings, and versions.
    pub left_out: Vec<String>,
    /// Where the song before is, which stays as it was.
    pub before: Place,
    /// What's still to be done for that one. Its folder is locked until then.
    pub closes: Closes,
    /// What's worth telling a person.
    pub note: Option<Note>,
}

/// The song it came from, to be closed on a thread that can wait for its disk.
pub struct Closes {
    writer: Writer<Box<dyn Disk>>,
    /// Changes that couldn't be saved there, up to the one it stays at.
    unsaved: Vec<Arc<Change>>,
    given: Numbers,
}

impl std::fmt::Debug for Closes {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Closes(up to {})", self.writer.last())
    }
}

/// It didn't come about.
pub struct NotGone {
    pub why: CantSaveAs,
    /// What's left of the new song. It goes with this, which can take a moment.
    _half: Half,
}

impl std::fmt::Debug for NotGone {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "NotGone({:?})", self.why)
    }
}

impl Half {
    /// Makes one of a song that's open, to be at `to` in the end. `samples` is what that one was opened with. `also`: recordings that
    /// something else needs, such as a private try, each with what it's called.
    pub fn make(
        to: &Path,
        whole: Whole,
        also: impl IntoIterator<Item = (String, String)>,
        samples: &Samples,
        helps: Arc<dyn Helps>,
    ) -> Result<Half, CantSaveAs> {
        let to = folders::ours(to).map_err(CantSaveAs::Couldnt)?;
        if to.symlink_metadata().is_ok() {
            return Err(CantSaveAs::Taken);
        }
        let (Some(parent), Some(name)) = (to.parent(), to.file_name()) else {
            return Err(CantSaveAs::Taken);
        };
        let at = parent.join(format!(
            ".{}.{}.new",
            name.to_string_lossy(),
            std::process::id()
        ));
        fs::create_dir(&at).map_err(|e| match e.kind() {
            ErrorKind::NotFound => CantSaveAs::NoFolder,
            _ => e.into(),
        })?;
        let mut half = Half {
            writer: None,
            at,
            to,
            helps,
            has: BTreeSet::new(),
            needs: also.into_iter().collect(),
            read: 0,
            all: 0,
        };
        let in_use = match folders::take(&half.at.join(IN_USE)) {
            Ok(file) | Err(NotTaken::CantLock(file, _)) => file,
            Err(NotTaken::Failed(e)) => return Err(e.into()),
            Err(NotTaken::InUse | NotTaken::IsALink) => return Err(CantSaveAs::Taken),
        };
        let mut disk = Folder::new(half.at.clone(), Some(in_use));
        let mut old = samples.another();
        half.has_recordings_of(samples)?;
        for number in versions::all_numbers(&mut old).unwrap_or_default() {
            half.may_go_on(0)?;
            // One that can't be read is tried once more at the end, and then it's told.
            if let Some(song) = versions::copy(&mut old, &mut disk, number)? {
                half.needs.extend(recordings_in(&song));
            }
        }
        let changes = whole.changes.iter().map(|one| &**one);
        needed(&mut half.needs, &whole.records, changes);
        if whole.beside.is_left_alone()
            && let Ok(Some(all)) = old.read(BESIDE)
        {
            disk.write(BESIDE, &all)?;
            disk.sync(BESIDE)?;
        }
        half.may_go_on(0)?;
        let aside = whole.given.plus(LOT);
        let mut writer = Writer::make_whole(disk, whole, aside)?;
        // So that the thread that saves has less to do.
        writer.find_versions()?;
        half.writer = Some(writer);
        half.helps.has_done("made");
        Ok(half)
    }

    /// Copies the recordings that have come in since. Then none comes in any more, for as long as somebody keeps what this gives.
    /// Everything else goes on.
    pub fn holds<'a>(&mut self, samples: &'a Samples) -> Result<Holds<'a>, CantSaveAs> {
        // Most of them while others can still come in.
        self.has_recordings_of(samples)?;
        let held = samples.holds();
        self.has_recordings_of(samples)?;
        Ok(Holds(held))
    }

    /// The last change that it has.
    pub(super) fn last(&self) -> u64 {
        self.writer.as_ref().map_or(0, Writer::last)
    }

    /// Whether there's room for so much more, and nobody has stopped it.
    fn may_go_on(&self, more: u64) -> Result<(), CantSaveAs> {
        if !self.helps.goes_on() {
            return Err(CantSaveAs::Stopped);
        }
        match self.helps.free(&self.at) {
            Some(free) if free < more.saturating_add(KEEPS_FREE) => Err(CantSaveAs::DiskFull),
            _ => Ok(()),
        }
    }

    /// Copies every recording that it hasn't got, also those that only an undo, a version or a private try needs. One that can't be read,
    /// or isn't what its name says, is left where it is.
    fn has_recordings_of(&mut self, samples: &Samples) -> Result<(), CantSaveAs> {
        // If the folder can't be read, whatever the song needs is missing at the end, and told then.
        let there = samples.names().unwrap_or_default().into_iter();
        let new = there.filter(|name| !self.has.contains(name));
        let new: Vec<(String, u64)> = new
            .map(|name| {
                let size = samples.size(&name).unwrap_or(0);
                (name, size)
            })
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        self.all += new.iter().map(|(_, size)| size).sum::<u64>();
        let folder = self.at.join(SAMPLES);
        match fs::create_dir(&folder) {
            Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(e.into()),
            _ => sync_names(&self.at)?,
        }
        for (name, size) in new {
            let before = self.read;
            if self.copies(samples, &name)? {
                self.has.insert(name);
            }
            // Also if it ended sooner.
            self.read = before + size;
            self.tells();
        }
        sync_names(&folder)?;
        Ok(())
    }

    fn tells(&self) {
        let done = self.read as f64 / self.all.max(1) as f64;
        self.helps.is_at(done.min(1.0));
    }

    /// Says whether it's there now, whole and on the disk. An error is the new disk's, or that somebody has stopped it.
    fn copies(&mut self, samples: &Samples, name: &str) -> Result<bool, CantSaveAs> {
        let to = self.at.join(SAMPLES).join(name);
        self.may_go_on(0)?;
        let helps = self.helps.clone();
        let went = samples.reads_one(name, |from| {
            // Of a link it would make another link.
            let is_file = fs::symlink_metadata(from)?.is_file();
            Ok(is_file && helps.clones(from, &to).unwrap_or(false))
        });
        let (from, into) = match went.unwrap_or(false) {
            true => (File::open(&to), None),
            false => {
                // What a clone that failed may have left.
                let _ = fs::remove_file(&to);
                let from = samples.reads_one(name, |from| match fs::metadata(from)?.is_file() {
                    true => File::open(from),
                    false => Err(io::Error::other("it isn't a file")),
                });
                let into = File::options().write(true).create_new(true).open(&to)?;
                (from, Some(into))
            }
        };
        let mut stops = None;
        let its = from.and_then(|from| self.passes_through(from, into, &mut stops));
        if let Some(stops) = stops {
            return Err(stops);
        }
        // Only a recording with the right sound in it is ever brought along.
        if !its.is_ok_and(|its| fingerprint_in(name) == Some(&*its)) {
            let _ = fs::remove_file(&to);
            return Ok(false);
        }
        // Only for reading: one that nobody may write in is cloned like that.
        File::open(&to)?.sync_all()?;
        Ok(true)
    }

    /// Reads it all, writes it if it's to go somewhere, and gives its fingerprint. `stops` is why it went no further, unless it's that it
    /// can't be read.
    fn passes_through(
        &mut self,
        from: File,
        mut into: Option<File>,
        stops: &mut Option<CantSaveAs>,
    ) -> io::Result<String> {
        read_through(from, |piece| {
            let size = piece.len() as u64;
            let went = self.may_go_on(if into.is_some() { size } else { 0 });
            let went = went.and_then(|()| match &mut into {
                Some(into) => into.write_all(piece).map_err(CantSaveAs::from),
                None => Ok(()),
            });
            self.read += size;
            self.tells();
            went.map_err(|why| {
                *stops = Some(why);
                io::Error::other("it stops here")
            })
        })
    }

    /// What's needed and isn't here, by name.
    fn is_missing(&self) -> Vec<String> {
        // The same recording can be there with another ending.
        let has = self.has.iter().filter_map(|one| fingerprint_in(one));
        let has: BTreeSet<&str> = has.collect();
        // No recording was ever called anything else.
        let is_missing = |file: &str| fingerprint_in(file).is_some_and(|its| !has.contains(its));
        let missing = self.needs.iter().filter(|(file, _)| is_missing(file));
        let names: BTreeSet<&String> = missing.map(|(_, name)| name).collect();
        names.into_iter().cloned().collect()
    }
}

impl Half {
    /// The step, on the thread that saves. `old` has every change that the song has by now, though maybe not on its disk. `more` are those
    /// that this hasn't got, and `unsaved` those that the old one still has to save. `place` is the open song's, which is this one from
    /// then on. `given`: the last numbers given out, and `numbers` how far they're to be set aside.
    ///
    /// After an error `old` goes on as it was.
    pub(super) fn goes(
        &mut self,
        old: &mut Writer<Box<dyn Disk>>,
        place: &Place,
        (more, unsaved): (&[Arc<Change>], &[Arc<Change>]),
        (given, numbers): (Numbers, Numbers),
    ) -> Result<WentOn, CantSaveAs> {
        self.may_go_on(0)?;
        let writer = self.writer.as_mut().ok_or(CantSaveAs::Stopped)?;
        let mut left_out = writer.catches_up(old, more, numbers)?;
        // Until the song has its new name, and that's saved, this is another one than its folder's. So whoever opens it takes the
        // folder's: see `agreed.rs`.
        let name = writer.records().name(Id::SONG).unwrap_or_default();
        let name = name.to_string();
        agreed::write(&mut writer.disk, &name)?;
        let changes = more.iter().map(|one| &**one);
        needed(&mut self.needs, writer.records(), changes);
        self.helps.has_done("caught up");
        let synced = self.gets_its_name()?;
        self.helps.has_done("named");
        let mut writer = self.writer.take().ok_or(CantSaveAs::Stopped)?;
        let mut before = place.clone();
        writer.disk.goes_on_as(place, |its| {
            before = its.clone();
            old.disk.stays_behind(its);
        });
        self.helps.has_done("gone on");
        let writer = writer.on(|disk| Box::new(disk) as Box<dyn Disk>);
        let writer = std::mem::replace(old, writer);
        left_out.splice(0..0, self.is_missing());
        let note = synced.err().map(|e| {
            let says = format!(
                "The song is made, but its folder could still be lost if the Mac loses power now ({e})."
            );
            Note::new(Trouble::Passing, says)
        });
        Ok(WentOn {
            left_out,
            before,
            closes: Closes {
                writer,
                unsaved: unsaved.to_vec(),
                given,
            },
            note,
        })
    }

    /// From here on there are two songs. An error inside is that this disk can't make sure of a name at all: some never do.
    fn gets_its_name(&mut self) -> Result<io::Result<()>, CantSaveAs> {
        if self.to.symlink_metadata().is_ok() {
            return Err(CantSaveAs::Taken);
        }
        let hidden = self.at.clone();
        let named = self.helps.gives_name(&hidden, &self.to);
        named.map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty => CantSaveAs::Taken,
            _ => e.into(),
        })?;
        // Wherever it is, it goes if this fails.
        self.is_now(self.to.clone());
        let parent = self.to.parent().unwrap_or(&self.to);
        match sync_names(parent) {
            Err(e) if !matches!(e.kind(), ErrorKind::Unsupported | ErrorKind::InvalidInput) => {
                // A power cut could take it, and with it what's done from here on. Its name goes first, so that there's never half a song
                // by that.
                if fs::rename(&self.to, &hidden).is_ok() {
                    self.is_now(hidden);
                }
                Err(e.into())
            }
            synced => Ok(synced),
        }
    }

    fn is_now(&mut self, at: PathBuf) {
        if let Some(writer) = &mut self.writer {
            writer.disk.is_now(at.clone());
        }
        self.at = at;
    }

    pub(super) fn stays(self, why: CantSaveAs) -> NotGone {
        NotGone { why, _half: self }
    }
}

impl Drop for Half {
    fn drop(&mut self) {
        // If it has its name and somebody else goes on with it, it's the open song.
        let is_the_song = self.at == self.to && self.writer.is_none();
        if !is_the_song {
            // Only what was made here.
            let _ = fs::remove_dir_all(&self.at);
        }
    }
}

impl Closes {
    /// Everything that's done when a song is closed, and then its folder is let go of. All of it is in the new song too, so an error
    /// loses nothing. It says why, without a full stop.
    pub fn close(mut self) -> Result<(), String> {
        let went = self.saves();
        went.map_err(|e| in_words(&e).0)
    }

    fn saves(&mut self) -> io::Result<()> {
        let writer = &mut self.writer;
        writer.add(&self.unsaved)?;
        writer.write_people()?;
        writer.write_beside()?;
        if writer.song_is_behind() {
            writer.write_song()?;
        }
        writer.set_aside(self.given)
    }
}

/// The recordings that this song and these changes name, each with what it's called, or was last.
fn needed<'a>(
    needs: &mut BTreeMap<String, String>,
    now: &Records,
    changes: impl DoubleEndedIterator<Item = &'a Change>,
) {
    let (mut files, mut names) = (BTreeMap::new(), HashMap::new());
    let mut has = |id: Id, sample: &Record| {
        let text = |field| Some(sample.get(field)?.text()?.to_string());
        if let Some(name) = text("name") {
            names.entry(id).or_insert(name);
        }
        if let Some(file) = text("file") {
            files.entry(file).or_insert(id);
        }
    };
    now.of(Kind::Sample)
        .for_each(|(id, sample)| has(id, sample));
    // The newest first, so that each has its last name.
    let facts = changes.rev().flat_map(|change| change.facts.iter().rev());
    let mut others = vec![];
    for fact in facts.filter(|fact| fact.id().kind() == Kind::Sample) {
        match fact {
            Fact::Made(id, sample) | Fact::Gone(id, sample) => has(*id, sample),
            Fact::Set {
                id,
                field,
                was,
                now,
            } if field.name == "file" => {
                let both = [now, was].into_iter().flatten();
                others.extend(both.filter_map(|file| Some((file.text()?.to_string(), *id))));
            }
            Fact::Set { .. } => {}
        }
    }
    for (file, id) in others {
        files.entry(file).or_insert(id);
    }
    for (file, id) in files {
        let name = names.get(&id).unwrap_or(&file).clone();
        needs.entry(file).or_insert(name);
    }
}

/// The same for a song's own file. Most of its lines aren't even looked into.
fn recordings_in(song: &[u8]) -> Vec<(String, String)> {
    const SAMPLE: &[u8] = b"\"kind\":\"sample\"";
    let lines = song.split(|byte| *byte == b'\n');
    let samples = lines.filter(|line| line.windows(SAMPLE.len()).any(|part| part == SAMPLE));
    let named = samples.filter_map(|line| {
        let sample: Json = serde_json::from_slice(line).ok()?;
        let file = sample["file"].as_str()?;
        let name = sample["name"].as_str().unwrap_or(file);
        Some((file.into(), name.into()))
    });
    named.collect()
}

//! The song's recordings: one file each in `samples/`, called by a fingerprint of what's in it. So the same recording is
//! only there once, and one that's missing or changed is noticed.
use super::SAMPLES;
use super::disk::{Disk, Folder};
use crate::{Kind, Records};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// What a recording is called until it's all there. Only then is its fingerprint known.
const HALF: &str = "coming-in.new";

/// How much is read and written at a time.
const PIECE: u64 = 1 << 20;

/// The recordings of a song that's open. It can be used for as long as the song is, from any thread but the song's own:
/// a long recording takes a while. That holds up neither editing nor saving.
#[derive(Clone, Debug)]
pub struct Samples {
    /// One recording comes in at a time.
    disk: Arc<Mutex<Folder>>,
    /// The same folder, to look in while one comes in.
    reads: Arc<Folder>,
}

/// How a recording's name ends, so that other programs can open it. It comes from what's in the file, never from what the
/// file was called. Otherwise the same recording could have two names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Wav,
    Aiff,
    Flac,
    Mp3,
    M4a,
}

impl Ending {
    pub(super) const ALL: [Ending; 5] = [
        Ending::Wav,
        Ending::Aiff,
        Ending::Flac,
        Ending::Mp3,
        Ending::M4a,
    ];

    fn text(self) -> &'static str {
        match self {
            Ending::Wav => "wav",
            Ending::Aiff => "aiff",
            Ending::Flac => "flac",
            Ending::Mp3 => "mp3",
            Ending::M4a => "m4a",
        }
    }
}

/// What there is of a recording that a song uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// Here, just as it was put in.
    At(PathBuf),
    /// There's no such file in the song's folder.
    Missing,
    /// There's something else under its name: a file with something else in it, or no file at all.
    Changed,
}

/// What stands in a few places on the disk, to see later whether anything there has changed. Taking one opens no file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Glance(Vec<Result<Stamp, ErrorKind>>);

/// What a file can hardly keep if something else takes its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    size: u64,
    /// Seconds, and billionths of one.
    written: (i64, i64),
    /// Also when it was moved here with its old date, or may be read again.
    touched: (i64, i64),
    number: u64,
}

impl Glance {
    pub fn at(places: impl IntoIterator<Item = PathBuf>) -> Glance {
        let look = |path: PathBuf| match fs::metadata(path) {
            Ok(file) => Ok(Stamp {
                size: file.len(),
                written: (file.mtime(), file.mtime_nsec()),
                touched: (file.ctime(), file.ctime_nsec()),
                number: file.ino(),
            }),
            Err(e) => Err(e.kind()),
        };
        Glance(places.into_iter().map(look).collect())
    }
}

impl Samples {
    pub(super) fn new(disk: Folder) -> Samples {
        Samples {
            reads: Arc::new(disk.another()),
            disk: Arc::new(Mutex::new(disk)),
        }
    }

    /// The song's own folder, which these are in.
    pub fn song_folder(&self) -> PathBuf {
        self.reads.place().at()
    }

    fn folder(&self) -> PathBuf {
        self.reads.to_read(SAMPLES)
    }

    /// The same folder, to read anything else in it.
    pub(super) fn another(&self) -> Folder {
        self.reads.another()
    }

    /// None comes in, goes or is put back while somebody has this. What's on its way in is finished first.
    pub(super) fn holds(&self) -> MutexGuard<'_, Folder> {
        self.disk.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the recordings that are here are called. Nothing else is one of ours.
    pub(super) fn names(&self) -> io::Result<Vec<String>> {
        let mut all = self.another().names(SAMPLES)?;
        all.retain(|name| fingerprint_in(name).is_some());
        Ok(all)
    }

    pub(super) fn size(&self, name: &str) -> Option<u64> {
        let size = self.another().size(&format!("{SAMPLES}/{name}"));
        size.ok().flatten()
    }

    /// Reads one of them, which is here.
    pub(super) fn reads_one<T>(
        &self,
        name: &str,
        mut reads: impl FnMut(&Path) -> io::Result<T>,
    ) -> io::Result<T> {
        self.reads.reads(|at| reads(&at.join(SAMPLES).join(name)))
    }

    /// Puts a recording in, and gives what the song calls it: a sample's `file`. Once this returns it's on disk, so do it
    /// before the edit that uses it.
    pub fn add(&self, contents: impl Read, ending: Ending) -> io::Result<String> {
        let mut disk = self.disk.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(add(&mut *disk, contents, ending)?.0)
    }

    /// The same, and whether it wasn't there before. Only then may whoever put it in take it out again.
    pub fn add_new(&self, contents: impl Read, ending: Ending) -> io::Result<(String, bool)> {
        let mut disk = self.disk.lock().unwrap_or_else(PoisonError::into_inner);
        add(&mut *disk, contents, ending)
    }

    /// Takes out a recording that nothing in the song ever used, such as one made for an edit that was refused. Never one
    /// that has been in the song: its history still needs that.
    pub fn take_out(&self, file: &str) -> io::Result<()> {
        if fingerprint_in(file).is_none() {
            return Ok(());
        }
        let mut disk = self.disk.lock().unwrap_or_else(PoisonError::into_inner);
        disk.remove(&format!("{SAMPLES}/{file}"))?;
        disk.sync_names(SAMPLES)
    }

    /// Looks for a sample's `file`, and reads through it to see that it's the same as ever. One that's put back in the
    /// folder by hand is found too.
    pub fn find(&self, file: &str) -> io::Result<Found> {
        // A song from someone else could ask for any file on this Mac.
        let Some(its) = fingerprint_in(file) else {
            return Ok(Found::Missing);
        };
        let found = self.reads.reads(|at| {
            match find_in(&at.join(SAMPLES), its)? {
                // So that it's looked for again if the song has just been moved.
                Found::Missing => Err(ErrorKind::NotFound.into()),
                found => Ok(found),
            }
        });
        match found {
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Found::Missing),
            found => found,
        }
    }

    /// What stands where [`find`](Self::find) would look for this one. It's quick however long the file is, so whoever misses
    /// one can ask often, and only read again once this gives something else.
    pub fn glance(&self, file: &str) -> Glance {
        let its = fingerprint_in(file).into_iter();
        let names = its.flat_map(|its| Ending::ALL.map(|ending| name(its, ending)));
        let folder = self.folder();
        Glance::at(names.map(|name| folder.join(name)))
    }

    /// Copies every recording that a sample of this song plays into another song's folder. They're on disk once this returns.
    /// Gives the names of the samples whose recording isn't here to copy.
    pub(super) fn copy_to(
        &self,
        disk: &mut Folder,
        song: &Records,
        goes_on: impl Fn() -> bool,
    ) -> io::Result<Vec<String>> {
        let files = song.of(Kind::Sample).filter_map(|(_, sample)| {
            let file = sample.get("file")?.text()?;
            let name = sample.get("name").and_then(|name| name.text());
            Some((file.to_string(), name.unwrap_or(file).to_string()))
        });
        let files: BTreeMap<String, String> = files.collect();
        let (mut has_any, mut missing) = (false, vec![]);
        for (file, called) in files {
            if !goes_on() {
                return Err(io::Error::other("copying its samples took too long"));
            }
            // Only an ordinary file with the right sound in it is ever read, whatever is in a folder that came from someone else.
            let Found::At(from) = self.find(&file)? else {
                missing.push(called);
                continue;
            };
            let name = from.file_name().and_then(|name| name.to_str());
            let name = name.expect("we made it of a fingerprint and an ending");
            if !has_any {
                disk.make_folder(SAMPLES)?;
                disk.sync_names("")?;
                has_any = true;
            }
            let to = disk.to_read(SAMPLES).join(name);
            // On a Mac's own disk it takes no room, however long it is.
            fs::copy(&from, &to)?;
            // Only for reading: one that nobody may write in is copied like that.
            File::open(&to)?.sync_all()?;
        }
        if has_any {
            disk.sync_names(SAMPLES)?;
        }
        Ok(missing)
    }

    /// A missing recording may have turned up. It goes back if this is the same one, and then nothing in the song has to
    /// change. Otherwise nothing is done, and it says `false`: using it instead is an edit, after asking.
    pub fn put_back(&self, file: &str, contents: impl Read) -> io::Result<bool> {
        let mut disk = self.disk.lock().unwrap_or_else(PoisonError::into_inner);
        put_back(&mut *disk, file, contents)
    }
}

/// `its`: the fingerprint.
fn find_in(folder: &Path, its: &str) -> io::Result<Found> {
    let mut found = Found::Missing;
    for name in Ending::ALL.map(|ending| name(its, ending)) {
        let path = folder.join(name);
        // In a song from someone else it could also be a pipe that never answers, or a link to something without an end.
        // Only a file is opened.
        let is_file = match fs::metadata(&path) {
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            there => there?.is_file(),
        };
        if is_file && read_through(File::open(&path)?, |_| Ok(()))? == its {
            return Ok(Found::At(path));
        }
        found = Found::Changed;
    }
    Ok(found)
}

/// Gives its name, and whether it wasn't there before.
pub(super) fn add(
    disk: &mut impl Disk,
    contents: impl Read,
    ending: Ending,
) -> io::Result<(String, bool)> {
    let done = bring_in(disk, contents, |its| Some(name(its, ending)))?;
    let (file, is_new) = done.expect("it's always wanted");
    if let Err(e) = disk.sync_names(SAMPLES) {
        // Whoever asked doesn't get its name, so nothing will use it.
        if is_new {
            let _ = disk.remove(&format!("{SAMPLES}/{file}"));
        }
        return Err(e);
    }
    Ok((file, is_new))
}

pub(super) fn put_back(disk: &mut impl Disk, file: &str, contents: impl Read) -> io::Result<bool> {
    let wanted = |its: &str| (fingerprint_in(file) == Some(its)).then(|| file.to_string());
    let is_back = bring_in(disk, contents, wanted)?.is_some();
    if is_back {
        disk.sync_names(SAMPLES)?;
    }
    Ok(is_back)
}

/// Copies a recording in, and gives its name and whether it wasn't there before. `call` says what to call the one with this
/// fingerprint, or that it isn't wanted. If it was there already it keeps the name it had. Its name isn't certain to be on
/// disk until the folder has been synced after this.
fn bring_in(
    disk: &mut impl Disk,
    contents: impl Read,
    call: impl Fn(&str) -> Option<String>,
) -> io::Result<Option<(String, bool)>> {
    disk.make_folder(SAMPLES)?;
    disk.sync_names("")?;
    let half = format!("{SAMPLES}/{HALF}");
    let done = copy(disk, contents, &half).and_then(|its| {
        let Some(new) = call(&its) else {
            return Ok(None);
        };
        let there = disk.names(SAMPLES)?.into_iter();
        let old = there
            .filter(|name| fingerprint_in(name) == Some(&*its))
            .min();
        let is_new = old.is_none();
        let name = old.unwrap_or(new);
        disk.sync(&half)?;
        // Also over one that's there: something may have changed what's in it.
        disk.rename(&half, &format!("{SAMPLES}/{name}"))?;
        Ok(Some((name, is_new)))
    });
    if !matches!(done, Ok(Some(_))) {
        // It takes room, and the history may need that.
        let _ = disk.remove(&half);
    }
    done
}

/// Writes it in pieces, and gives its fingerprint.
fn copy(disk: &mut impl Disk, contents: impl Read, to: &str) -> io::Result<String> {
    disk.write(to, b"")?;
    let mut at = 0;
    read_through(contents, |piece| {
        disk.add(to, at, piece)?;
        at += piece.len() as u64;
        Ok(())
    })
}

/// Gives the fingerprint of it all, and hands over each piece on the way.
pub(super) fn read_through(
    mut contents: impl Read,
    mut each: impl FnMut(&[u8]) -> io::Result<()>,
) -> io::Result<String> {
    let mut sha = Sha256::new();
    let mut piece = vec![];
    loop {
        piece.clear();
        (&mut contents).take(PIECE).read_to_end(&mut piece)?;
        if piece.is_empty() {
            return Ok(in_letters(sha));
        }
        sha.update(&piece);
        each(&piece)?;
    }
}

pub(super) fn name(fingerprint: &str, ending: Ending) -> String {
    format!("{fingerprint}.{}", ending.text())
}

/// Whether a recording can be called this in a song's folder: a fingerprint, and one of our endings. Any other name in a
/// sample's `file` is no recording's, and leads nowhere.
pub fn is_a_recording(file: &str) -> bool {
    fingerprint_in(file).is_some()
}

/// The fingerprint in a recording's name. Nothing, if we wouldn't call one that.
pub(super) fn fingerprint_in(name: &str) -> Option<&str> {
    let (its, ending) = name.split_once('.')?;
    let ours = its.len() == 64 && its.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let known = Ending::ALL.iter().any(|known| known.text() == ending);
    (ours && known).then_some(its)
}

pub(super) fn in_letters(sha: Sha256) -> String {
    sha.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// Songs that are saved rely on this. If it ever gives something else, every recording is missing.
    #[test]
    fn the_fingerprint_never_changes() {
        assert_eq!(in_letters(Sha256::new_with_prefix("abc")), ABC);
    }

    #[test]
    fn only_our_names_are_ours() {
        for ending in Ending::ALL {
            assert_eq!(fingerprint_in(&name(ABC, ending)), Some(ABC));
        }
        let not = [
            "".into(),
            "../secret".into(),
            ABC.into(),
            format!("{ABC}.txt"),
            format!("{ABC}.wav.new"),
            format!("._{ABC}.wav"),
            format!("{}.wav", &ABC[1..]),
            format!("{}.wav", ABC.to_uppercase()),
        ];
        for not in &not {
            assert_eq!(fingerprint_in(not), None, "{not}");
        }
    }
}

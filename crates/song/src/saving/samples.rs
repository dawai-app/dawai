//! The song's recordings: one file each in `samples/`, called by a fingerprint of what's in it. So the same recording is
//! only there once, and one that's missing or changed is noticed.
use super::disk::{Disk, Folder};
use super::write::unread;
use super::{HISTORY, SAMPLES};
use crate::{Fact, Kind, Record, Song, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// A recording that nothing uses is kept this long. The last take before a crash may be in nobody's history, and be the
/// only copy.
const KEPT_FOR: Duration = Duration::from_secs(7 * 24 * 60 * 60);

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
    folder: PathBuf,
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
    const ALL: [Ending; 5] = [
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
    /// There's a file, and something else is in it.
    Changed,
}

impl Samples {
    pub(super) fn new(disk: Folder) -> Samples {
        Samples {
            folder: disk.at(SAMPLES),
            disk: Arc::new(Mutex::new(disk)),
        }
    }

    /// Puts a recording in, and gives what the song calls it: a sample's `file`. Once this returns it's on disk, so do it
    /// before the edit that uses it.
    pub fn add(&self, contents: impl Read, ending: Ending) -> io::Result<String> {
        let mut disk = self.disk.lock().unwrap_or_else(PoisonError::into_inner);
        add(&mut *disk, contents, ending)
    }

    /// Looks for a sample's `file`, and reads through it to see that it's the same as ever. One that's put back in the
    /// folder by hand is found too.
    pub fn find(&self, file: &str) -> io::Result<Found> {
        // A song from someone else could ask for any file on this Mac.
        let Some(its) = fingerprint_in(file) else {
            return Ok(Found::Missing);
        };
        let mut found = Found::Missing;
        for name in Ending::ALL.map(|ending| name(its, ending)) {
            let path = self.folder.join(name);
            let contents = match File::open(&path) {
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                opened => opened?,
            };
            if read_through(contents, |_| Ok(()))? == its {
                return Ok(Found::At(path));
            }
            found = Found::Changed;
        }
        Ok(found)
    }

    /// A missing recording may have turned up. It goes back if this is the same one, and then nothing in the song has to
    /// change. Otherwise nothing is done, and it says `false`: using it instead is an edit, after asking.
    pub fn put_back(&self, file: &str, contents: impl Read) -> io::Result<bool> {
        let mut disk = self.disk.lock().unwrap_or_else(PoisonError::into_inner);
        put_back(&mut *disk, file, contents)
    }
}

pub(super) fn add(disk: &mut impl Disk, contents: impl Read, ending: Ending) -> io::Result<String> {
    let done = bring_in(disk, contents, |its| Some(name(its, ending)));
    done.map(|name| name.expect("it's always wanted"))
}

pub(super) fn put_back(disk: &mut impl Disk, file: &str, contents: impl Read) -> io::Result<bool> {
    let wanted = |its: &str| (fingerprint_in(file) == Some(its)).then(|| file.to_string());
    Ok(bring_in(disk, contents, wanted)?.is_some())
}

/// Copies a recording in, and gives its name. `call` says what to call the one with this fingerprint, or that it isn't
/// wanted. If it was there already it keeps the name it had.
fn bring_in(
    disk: &mut impl Disk,
    contents: impl Read,
    call: impl Fn(&str) -> Option<String>,
) -> io::Result<Option<String>> {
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
        let name = old.unwrap_or(new);
        disk.sync(&half)?;
        // Also over one that's there: something may have changed what's in it.
        disk.rename(&half, &format!("{SAMPLES}/{name}"))?;
        Ok(Some(name))
    });
    if !matches!(done, Ok(Some(_))) {
        // It takes room, and the history may need that.
        let _ = disk.remove(&half);
        return done;
    }
    disk.sync_names(SAMPLES)?;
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
fn read_through(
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

/// Takes away the recordings that neither the song nor its history uses, and what a crash left half written. Only for a
/// song that's being opened, with its lock and with its whole history on disk: later, one may have been put in that no
/// edit uses yet.
pub(super) fn clean(disk: &mut impl Disk, song: &Song) -> io::Result<()> {
    let (start, _) = unread(HISTORY);
    // The history beside this one may use others, and somebody may still get it back.
    if disk.names("")?.iter().any(|name| name.starts_with(&start)) {
        return Ok(());
    }
    let used = used(song);
    for name in disk.names(SAMPLES)? {
        let unused = match fingerprint_in(&name) {
            Some(its) => !used.contains(its),
            // Nothing else that's in there is ours.
            None => name == HALF,
        };
        let name = format!("{SAMPLES}/{name}");
        if unused && disk.age(&name)? > KEPT_FOR {
            disk.remove(&name)?;
        }
    }
    Ok(())
}

/// The fingerprint of every recording that the song names, or that undoing something could make it name.
fn used(song: &Song) -> HashSet<&str> {
    fn of(record: &Record) -> Option<&Value> {
        record.get("file")
    }
    let now = song.records().of(Kind::Sample);
    let now = now.filter_map(|(_, record)| of(record));
    let facts = song.since(0).flat_map(|change| &change.facts);
    let facts = facts.filter(|fact| fact.id().kind() == Kind::Sample);
    let before = facts.flat_map(|fact| match fact {
        Fact::Made(_, record) | Fact::Gone(_, record) => [of(record), None],
        // Whichever field it is: no other looks like a fingerprint.
        Fact::Set { was, now, .. } => [was.as_ref(), now.as_ref()],
    });
    let all = now.chain(before.flatten());
    all.filter_map(|file| fingerprint_in(file.text()?))
        .collect()
}

fn name(fingerprint: &str, ending: Ending) -> String {
    format!("{fingerprint}.{}", ending.text())
}

/// The fingerprint in a recording's name. Nothing, if we wouldn't call one that.
fn fingerprint_in(name: &str) -> Option<&str> {
    let (its, ending) = name.split_once('.')?;
    let ours = its.len() == 64 && its.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    let known = Ending::ALL.iter().any(|known| known.text() == ending);
    (ours && known).then_some(its)
}

fn in_letters(sha: Sha256) -> String {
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

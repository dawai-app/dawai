//! What's in a song that isn't open: its recordings, and its versions. **It only reads.** It opens nothing itself: whoever may open
//! files there hands them over, see [`Looks`], so there's no path in here, no lock, and nothing that writes.
//!
//! - Of the song's own file only the first part is read. Its records stand by kind, and samples come before every clip and note, so
//!   reading stops at the first record after them. Each line up to there is read as strictly as when the song is opened.
//! - That file is what was last written whole. After a crash it can be up to a minute behind the history, which isn't read for this.
//! - A version's file is only compared by how long it is, because its fingerprint takes all of it. That's enough to show what's in
//!   it. Opening a version goes through `read_whole`, and a recording is compared by [`Fingerprint`] before anybody uses it.
//! - Nothing that a song names is opened, unless it's called as we'd call a recording.
use super::read::{read_people, read_start};
use super::samples::{Ending, fingerprint_in, in_letters, name};
use super::text::{NotRead, Reader, read_record};
use super::versions::{ABOUT, About, VERSIONS, Version, about_in, numbers, song_in};
use super::{PEOPLE, SAMPLES, SONG};
use crate::{Kind, Nodes, People, Record, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{self, BufRead, BufReader, Read};

/// The longest line that's read. Ours have a few hundred bytes, and the longest some thousands. A damaged file may have no end of a
/// line at all, and would fill the memory.
const LONGEST_LINE: u64 = 4 << 20;
/// The most that's read of a small file, such as the one with the people.
const LONGEST_SMALL: u64 = 16 << 20;

/// Whoever may open what's in one song's folder, and only to read. Names are as in [`Disk`](super::Disk): `versions/3/song.jsonl`.
/// It follows no link: to this, one isn't there, and neither is anything behind one.
pub trait Looks {
    /// Why something can't be read.
    type No;
    type File: Read;
    /// The file and how long it is. Nothing, if there's no such file.
    fn open(&mut self, name: &str) -> Result<Option<(Self::File, u64)>, Self::No>;
    /// How long it is, without opening it. Nothing, if there's no such file.
    fn size(&mut self, name: &str) -> Result<Option<u64>, Self::No>;
    /// What's right in this folder is called. Nothing, if there's no such folder.
    fn names(&mut self, folder: &str, of: Of) -> Result<Vec<String>, Self::No>;
    /// A file that was opened couldn't be read on.
    fn failed(&mut self, e: io::Error) -> Self::No;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    Files,
    Folders,
}

/// One recording of a song, by the name that it has there.
#[derive(Clone, Debug, PartialEq)]
pub struct InSong {
    pub name: String,
    /// As the sample says it. It can be anything at all, so only [`places`] says where to look for it.
    pub file: String,
    /// In seconds, as it was brought in.
    pub length: f64,
    /// There's a file with its name. Nobody has looked whether it's the right one.
    pub is_there: bool,
}

/// Why the sounds of a song can't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CantLook<No> {
    /// There's no song there, or no version with this number.
    NotThere,
    Newer,
    /// What's wrong, for the log. There's no path in it.
    Damaged(String),
    No(No),
}

impl<No> From<NotRead> for CantLook<No> {
    fn from(why: NotRead) -> CantLook<No> {
        match why {
            NotRead::Newer(_) => CantLook::Newer,
            NotRead::Damaged(why) => CantLook::Damaged(why),
        }
    }
}

impl<No> From<String> for CantLook<No> {
    fn from(why: String) -> CantLook<No> {
        CantLook::Damaged(why)
    }
}

/// The recordings of the song as it was last written, or of this version of it, in the order their records have. One that's in the
/// song twice under the same name is given once.
pub fn sounds_in<L: Looks>(
    looks: &mut L,
    nodes: &Nodes,
    version: Option<u64>,
) -> Result<Vec<InSong>, CantLook<L::No>> {
    let found = match version {
        None => {
            let Some((file, _)) = looks.open(SONG).map_err(CantLook::No)? else {
                return Err(CantLook::NotThere);
            };
            samples_in(looks, nodes, file)?.1
        }
        Some(number) => {
            let about = match small(looks, &about_in(number)).map_err(CantLook::No)? {
                Some(about) => About::read(&about)?,
                None if is_there(looks, number).map_err(CantLook::No)? => {
                    return Err(CantLook::Damaged(format!("there's no {ABOUT} in it")));
                }
                None => return Err(CantLook::NotThere),
            };
            let file = looks.open(&song_in(number)).map_err(CantLook::No)?;
            let file = file.filter(|(_, bytes)| *bytes == about.bytes);
            let (file, _) = file.ok_or_else(|| "its song isn't as long as it was".to_string())?;
            let (last, found) = samples_in(looks, nodes, file)?;
            if last != about.change {
                return Err("its song is of another change".to_string().into());
            }
            found
        }
    };
    let there = looks.names(SAMPLES, Of::Files).map_err(CantLook::No)?;
    let there: HashSet<&str> = there
        .iter()
        .filter_map(|name| fingerprint_in(name))
        .collect();
    let mut seen = HashSet::new();
    let found = found.into_iter();
    let found = found.filter(|one| seen.insert((one.name.clone(), one.file.clone())));
    let found = found.map(|one| InSong {
        is_there: fingerprint_in(&one.file).is_some_and(|its| there.contains(its)),
        ..one
    });
    Ok(found.collect())
}

/// The song's versions, newest first. One that can't be used says so, as in the song itself.
pub fn versions_in<L: Looks>(looks: &mut L) -> Result<Vec<Version>, L::No> {
    let names = looks.names(VERSIONS, Of::Folders)?;
    let mut all: Vec<u64> = numbers(&names).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    let all = all.into_iter().map(|number| {
        let about = small(looks, &about_in(number)).ok().flatten();
        Version::looked_at(number, about.as_deref(), || {
            looks.size(&song_in(number)).ok().flatten()
        })
    });
    Ok(all.collect())
}

/// Who worked on the song, for the names of those who made its versions. Nothing, if that can't be read: then nobody has a name.
pub fn people_in<L: Looks>(looks: &mut L) -> Option<People> {
    let all = small(looks, PEOPLE).ok().flatten()?;
    read_people(&all).ok()
}

/// Where in the song's folder a sample's recording can be, the likeliest first: its file can have another ending. Nowhere, if
/// `file` isn't what we'd call a recording.
pub fn places(file: &str) -> Vec<String> {
    let Some(its) = fingerprint_in(file) else {
        return vec![];
    };
    let all = Ending::ALL.map(|ending| name(its, ending));
    let others = all.iter().filter(|name| *name != file);
    let all = [file].into_iter().chain(others.map(String::as_str));
    all.map(|name| format!("{SAMPLES}/{name}")).collect()
}

/// The fingerprint of a recording, taken while that's read.
#[derive(Default)]
pub struct Fingerprint(Sha256);

impl Fingerprint {
    /// The next piece of it.
    pub fn add(&mut self, piece: &[u8]) {
        self.0.update(piece);
    }

    /// Whether all of it together is what this sample's `file` says.
    pub fn is_of(self, file: &str) -> bool {
        fingerprint_in(file) == Some(&*in_letters(self.0))
    }
}

/// All of a small file. One that's longer than any of ours is cut off, and so it's damaged.
fn small<L: Looks>(looks: &mut L, name: &str) -> Result<Option<Vec<u8>>, L::No> {
    let Some((file, _)) = looks.open(name)? else {
        return Ok(None);
    };
    let mut all = vec![];
    match file.take(LONGEST_SMALL).read_to_end(&mut all) {
        Ok(_) => Ok(Some(all)),
        Err(e) => Err(looks.failed(e)),
    }
}

fn is_there<L: Looks>(looks: &mut L, number: u64) -> Result<bool, L::No> {
    let names = looks.names(VERSIONS, Of::Folders)?;
    Ok(numbers(&names).any(|one| one == number))
}

/// The song's last change, and its samples. None of them was looked for yet.
fn samples_in<L: Looks>(
    looks: &mut L,
    nodes: &Nodes,
    file: L::File,
) -> Result<(u64, Vec<InSong>), CantLook<L::No>> {
    let mut lines = Lines {
        file: BufReader::new(file),
        line: vec![],
        number: 0,
    };
    let mut next = |lines: &mut Lines<L::File>| {
        lines.next().map_err(|cut| match cut {
            Cut::Long(number) => CantLook::Damaged(format!("line {number} has no end")),
            Cut::Disk(e) => CantLook::No(looks.failed(e)),
        })
    };
    next(&mut lines)?;
    let mut start = read_start(&lines.line, "song")?;
    let (last, count) = (start.number("last")?, start.number("records")?);
    start.is_done()?;
    let reader = Reader::new(nodes);
    let (mut samples, mut read) = (vec![], 0);
    while next(&mut lines)? {
        if lines.line.is_empty() {
            continue;
        }
        let number = lines.number;
        let read_it = read_record(&reader, &lines.line).map_err(|why| match why {
            NotRead::Damaged(why) => NotRead::Damaged(format!("line {number}: {why}")),
            newer => newer,
        });
        let (id, record) = read_it?;
        if id.kind() > Kind::Sample {
            return Ok((last, samples));
        }
        read += 1;
        if id.kind() == Kind::Sample {
            samples.push(sample(&record).ok_or_else(|| format!("{id} isn't whole"))?);
        }
    }
    // Only if that was all of it, its end can be missing.
    match read == count {
        true => Ok((last, samples)),
        false => Err(format!("it should have {count} records, and has {read}").into()),
    }
}

fn sample(record: &Record) -> Option<InSong> {
    let text = |field| record.get(field).and_then(Value::text);
    let whole = |field| record.get(field).and_then(Value::whole).filter(|n| *n > 0);
    Some(InSong {
        name: text("name")?.into(),
        file: text("file")?.into(),
        length: whole("frames")? as f64 / whole("rate")? as f64,
        is_there: false,
    })
}

struct Lines<F> {
    file: BufReader<F>,
    /// Without its end.
    line: Vec<u8>,
    /// Which one it is, from 1 on.
    number: u64,
}

enum Cut {
    /// This line goes on and on.
    Long(u64),
    Disk(io::Error),
}

impl<F: Read> Lines<F> {
    /// Goes on to the next line, and says whether there's one.
    fn next(&mut self) -> Result<bool, Cut> {
        self.line.clear();
        self.number += 1;
        let mut file = (&mut self.file).take(LONGEST_LINE);
        let has = file.read_until(b'\n', &mut self.line).map_err(Cut::Disk)?;
        if self.line.last() == Some(&b'\n') {
            self.line.pop();
        } else if has as u64 == LONGEST_LINE {
            return Err(Cut::Long(self.number));
        }
        Ok(has > 0)
    }
}

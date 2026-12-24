//! Which song dawai opens when it starts.
//!
//! It remembers the song that was open last, in its own folder, and opens that. If that can't be done it says so, and
//! never opens another one without a word. The first time, it makes [`FIRST`] in the person's folder of songs: an ordinary
//! song of their own, to hear and to change.
use crate::first_song::{FIRST, first_song};
use crate::folder::Folder;
use crate::kept::Kept;
use serde_json::{Value, json};
use song::saving::{self, Opened};
use song::{Song, folders};
use std::io;
use std::path::{Path, PathBuf};

/// Where dawai's own folder says which song was open last.
pub const LAST: &str = "last-song.json";

/// What a song's folder ends with.
pub const ENDS: &str = "dawai";

/// How many of our first song there can be beside each other. Each but the last can't be opened, so it's never many.
const MOST_FIRST: usize = 20;

/// What dawai is asked to open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// The song that was open last, or our own first one if there never was one. Songs are in this folder.
    Last(PathBuf),
    /// Our own first song, whatever was open last.
    First(PathBuf),
    /// The song in this folder, or a new one if nothing is there.
    This(PathBuf),
}

impl Asked {
    /// The person's folder of songs, by where it really is. None if dawai was given only one song.
    pub fn songs(&self) -> Result<Option<PathBuf>, String> {
        match self {
            Asked::Last(songs) | Asked::First(songs) => folders::ours(songs).map(Some),
            Asked::This(_) => Ok(None),
        }
    }
}

/// A song that's open, and where it is.
#[derive(Debug)]
pub struct Found {
    pub opened: Opened,
    pub folder: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Couldnt {
    /// The song that was open last can't be opened. Nothing else was tried. [`Asked::First`] is the way out.
    Last(String),
    Open(String),
}

impl From<String> for Couldnt {
    fn from(why: String) -> Couldnt {
        Couldnt::Open(why)
    }
}

/// `own`: dawai's own folder.
pub fn open(asked: &Asked, own: &Folder) -> Result<Found, Couldnt> {
    let kept = own.keeps(LAST);
    let (opened, folder) = match asked {
        Asked::This(folder) => {
            let folder = folders::ours(folder)?;
            let opened = match folder.symlink_metadata() {
                Ok(_) => saving::open(&folder, translator::nodes())?,
                Err(_) => saving::make(&folder, translator::nodes())?,
            };
            (opened, folder)
        }
        Asked::First(songs) => first_that_opens(&folders::ours(songs)?)?,
        Asked::Last(songs) => match last(&kept).map_err(Couldnt::Last)? {
            None => {
                let songs = folders::ours(songs)?;
                // It's there and can't be opened, so there's the same way out as for the last one.
                let is_there = named(&songs, FIRST).exists();
                first(&songs, FIRST).map_err(|why| match is_there {
                    true => Couldnt::Last(why),
                    false => Couldnt::Open(why),
                })?
            }
            Some(folder) => (open_last(&folder).map_err(Couldnt::Last)?, folder),
        },
    };
    let mut found = Found { opened, folder };
    if let Err(why) = remember(&kept, &found.folder) {
        let note = format!("dawai can't remember which song was open last: {why}.");
        found.opened.notes.push(note);
    }
    Ok(found)
}

fn open_last(folder: &Path) -> Result<Opened, String> {
    if !folder.exists() {
        return Err(format!(
            "the song that was open last isn't there any more: {}. It may have been moved or renamed",
            folder.display()
        ));
    }
    let opened = saving::open(folder, translator::nodes());
    opened.map_err(|why| format!("{why}. It's the song that was open last"))
}

/// The song that was open last, if there ever was one.
fn last(kept: &Kept) -> Result<Option<PathBuf>, String> {
    let text = match kept.read() {
        Ok(Some(text)) => text,
        Ok(None) => return Ok(None),
        Err(e) => return Err(cant_tell(&e.to_string())),
    };
    let said: Value = serde_json::from_slice(&text).unwrap_or_default();
    match said["song"].as_str() {
        Some(song) => Ok(Some(song.into())),
        None => Err(cant_tell("it doesn't name a song")),
    }
}

fn cant_tell(why: &str) -> String {
    format!("it can't tell which song was open last, from {LAST} in its own folder: {why}")
}

pub(crate) fn remember(kept: &Kept, song: &Path) -> io::Result<()> {
    let name = song.to_str();
    let name = name.ok_or_else(|| io::Error::other("its folder's name isn't text"))?;
    kept.write(&format!("{}\n", json!({ "song": name })))
}

/// Where our first song is in the person's folder of songs, or another by that name and a number.
fn named(songs: &Path, name: &str) -> PathBuf {
    songs.join(format!("{name}.{ENDS}"))
}

/// Our first song in the person's folder of songs. It's made there once, whole or not at all, and from then on it's theirs.
/// How we made it isn't in its history, so they can't undo a part of it.
fn first(songs: &Path, name: &str) -> Result<(Opened, PathBuf), String> {
    let there = named(songs, name);
    let nodes = translator::nodes();
    let opened = if there.symlink_metadata().is_ok() {
        saving::open(&there, nodes)?
    } else {
        let mut song = Song::new(nodes);
        first_song(&mut song, name)?;
        saving::make_from(&there, song)?
    };
    Ok((opened, there))
}

/// The same, for someone who has to get to a song. One that's there and can't be opened is left exactly as it is, and
/// there's another beside it, such as "First song 2". But nothing is wrong with one that's only open already.
fn first_that_opens(songs: &Path) -> Result<(Opened, PathBuf), String> {
    let others = (2..=MOST_FIRST).map(|n| format!("{FIRST} {n}"));
    let mut why = None;
    for name in std::iter::once(FIRST.to_string()).chain(others) {
        let there = named(songs, &name);
        // Only then is the song the trouble. Otherwise it's the folder, and another name is no help.
        let is_there = there.symlink_metadata().is_ok();
        match first(songs, &name) {
            Ok(found) => return Ok(found),
            Err(this) if !is_there || saving::is_in_use(&there) => return Err(this),
            Err(this) => why = why.or(Some(this)),
        }
    }
    Err(why.unwrap_or_default())
}

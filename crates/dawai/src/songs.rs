//! Which song dawai opens when it starts.
//!
//! It remembers the song that was open last, in its own folder, and opens that. If that can't be done it says so, and
//! never opens another one without a word. The first time, it makes [`FIRST`] in the person's folder of songs: an ordinary
//! song of their own, to hear and to change.
use crate::first_song::{FIRST, first_song};
use crate::folder::Folder;
use crate::kept::Kept;
use crate::{PERSON, you};
use serde_json::{Value, json};
use song::saving::{self, Because, CantOpen, Note, Opened, Trouble};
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

/// Why a song can't be opened.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Why {
    /// For the person, under words that say that it can't be.
    pub said: String,
    /// For whoever has to repair it: where the song is, and exactly what's wrong. None if `said` has it all.
    pub details: Option<String>,
}

impl From<String> for Why {
    fn from(said: String) -> Why {
        Why {
            said,
            details: None,
        }
    }
}

/// What a person does once a song that couldn't be opened is put right.
pub(crate) enum Then {
    Start,
    /// dawai runs, with another song.
    Open,
}

/// What the folder of a song is called, without its ending.
pub(crate) fn folder_name(folder: &Path) -> String {
    let name = folder.file_stem().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into()
}

/// `folder`: the song's. `name`: what a person knows it by.
///
/// chief-designer-1 settled the words (#467). cant-open.json has them too, for this crate's tests and for the window's gallery.
pub(crate) fn why(folder: &Path, name: &str, cant: CantOpen, then: Then) -> Why {
    let name = format!("“{name}”");
    const AS_IT_WAS: &str = "Nothing in its folder was changed.";
    let then = match then {
        Then::Start => "try again",
        Then::Open => "open it again",
    };
    let said = match cant.because {
        // It's another app's, or its place makes no sense, and that's said for a person already.
        Because::Unreadable if folders::ours(folder).is_err() => return cant.details.into(),
        Because::NoFolder => format!(
            "{name} can't be found. It may have been moved or renamed, or its disk isn't connected."
        ),
        Because::NoSong => {
            format!("{name} is damaged: its file song.jsonl is missing. {AS_IT_WAS}")
        }
        Because::InUse => {
            format!("{name} is open in another dawai. Quit that one, then {then}.")
        }
        Because::Newer => format!(
            "{name} was saved by a newer dawai, and this one can't read it. Start the newer one to open it. {AS_IT_WAS}"
        ),
        Because::Damaged => {
            format!("{name} is damaged, so dawai can't read it. {AS_IT_WAS}")
        }
        Because::NotAllowed => format!(
            "The Mac doesn't let dawai read {name}. Look in System Settings under Privacy & Security, and at who may read its folder. Then {then}."
        ),
        Because::Unreadable => {
            format!("{name} couldn't be read from its disk. {AS_IT_WAS}")
        }
        Because::CantSave => format!("dawai couldn't start saving {name}."),
    };
    Why {
        said,
        details: Some(cant.details),
    }
}

/// `person`: where [`PERSON`] is kept.
fn opens(folder: &Path, person: &Kept) -> Result<Opened, Why> {
    // A damaged song may not be able to say its own name.
    let name = folder_name(folder);
    you::open_song(folder, person).map_err(|cant| why(folder, &name, cant, Then::Start))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Couldnt {
    /// The song that was open last can't be opened. Nothing else was tried. [`Asked::First`] is the way out.
    Last(Why),
    Open(Why),
}

impl From<Why> for Couldnt {
    fn from(why: Why) -> Couldnt {
        Couldnt::Open(why)
    }
}

impl From<String> for Couldnt {
    fn from(why: String) -> Couldnt {
        Couldnt::Open(why.into())
    }
}

/// `own`: dawai's own folder.
pub fn open(asked: &Asked, own: &Folder) -> Result<Found, Couldnt> {
    let (kept, person) = (own.keeps(LAST), own.keeps(PERSON));
    let (opened, folder) = match asked {
        Asked::This(folder) => {
            let folder = folders::ours(folder)?;
            let opened = match folder.symlink_metadata() {
                Ok(_) => opens(&folder, &person)?,
                Err(_) => saving::make(&folder, translator::nodes())?,
            };
            (opened, folder)
        }
        Asked::First(songs) => first_that_opens(&folders::ours(songs)?, &person)?,
        Asked::Last(songs) => match last(&kept).map_err(Couldnt::Last)? {
            None => {
                let songs = folders::ours(songs)?;
                // It's there and can't be opened, so there's the same way out as for the last one.
                let is_there = named(&songs, FIRST).exists();
                first(&songs, FIRST, &person).map_err(|why| match is_there {
                    true => Couldnt::Last(why),
                    false => Couldnt::Open(why),
                })?
            }
            Some(folder) => (opens(&folder, &person).map_err(Couldnt::Last)?, folder),
        },
    };
    let mut found = Found { opened, folder };
    if let Err(why) = remember(&kept, &found.folder) {
        let says = format!("dawai can't remember which song was open last: {why}.");
        let note = Note::new(Trouble::NotRemembered, says);
        found.opened.notes.push(note);
    }
    Ok(found)
}

/// The song that was open last, if there ever was one.
fn last(kept: &Kept) -> Result<Option<PathBuf>, Why> {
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

fn cant_tell(why: &str) -> Why {
    Why {
        said: "dawai can't tell which song was open last. Your songs weren't changed.".into(),
        details: Some(format!("{LAST} in dawai's own folder can't be read: {why}")),
    }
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
fn first(songs: &Path, name: &str, person: &Kept) -> Result<(Opened, PathBuf), Why> {
    let there = named(songs, name);
    let opened = if there.symlink_metadata().is_ok() {
        opens(&there, person)?
    } else {
        let mut song = Song::new(translator::nodes());
        first_song(&mut song, name)?;
        saving::make_from(&there, song)?
    };
    Ok((opened, there))
}

/// The same, for someone who has to get to a song. One that's there and can't be opened is left exactly as it is, and
/// there's another beside it, such as "First song 2". But nothing is wrong with one that's only open already.
fn first_that_opens(songs: &Path, person: &Kept) -> Result<(Opened, PathBuf), Why> {
    let others = (2..=MOST_FIRST).map(|n| format!("{FIRST} {n}"));
    let mut why = None;
    for name in std::iter::once(FIRST.to_string()).chain(others) {
        let there = named(songs, &name);
        // Only then is the song the trouble. Otherwise it's the folder, and another name is no help.
        let is_there = there.symlink_metadata().is_ok();
        match first(songs, &name, person) {
            Ok(found) => return Ok(found),
            Err(this) if !is_there || saving::is_in_use(&there) => return Err(this),
            Err(this) => why = why.or(Some(this)),
        }
    }
    Err(why.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a test can't make happen everywhere: whoever runs it may be allowed to read everything.
    #[test]
    fn a_disk_that_says_no_has_words_of_its_own() {
        let words = include_str!("../cant-open.json");
        let words: Value = serde_json::from_str(words).unwrap();
        let folder = Path::new("/songs/Rain song.dawai");
        for (because, which) in [
            (Because::NotAllowed, "not_allowed"),
            (Because::Unreadable, "unreadable"),
        ] {
            let details = "exactly why".to_string();
            let cant = CantOpen { because, details };
            let why = why(folder, &folder_name(folder), cant, Then::Start);
            assert_eq!(why.said, words[which].as_str().unwrap());
            assert_eq!(why.details.as_deref(), Some("exactly why"));
        }
    }
}

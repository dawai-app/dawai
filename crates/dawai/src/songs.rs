//! Which song dawai opens when it starts.
//!
//! It remembers the song that was open last, in its own folder, and opens that. If that can't be done it says so, and
//! never opens another one without a word. The first time, it makes [`FIRST`] in the person's folder of songs: an ordinary
//! song of their own, to hear and to change.
use crate::first_song::{FIRST, first_song};
use serde_json::{Value, json};
use song::folders;
use song::saving::{self, Opened};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

/// Where dawai's own folder says which song was open last.
pub const LAST: &str = "last-song.json";

/// What a song's folder ends with.
const ENDS: &str = "dawai";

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

/// `own`: dawai's own folder, which nobody else is using.
pub fn open(asked: &Asked, own: &Path) -> Result<Found, Couldnt> {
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
        Asked::Last(songs) => match last(own).map_err(Couldnt::Last)? {
            None => {
                let songs = folders::ours(songs)?;
                // It's there and can't be opened, so there's the same way out as for the last one.
                let is_there = songs.join(format!("{FIRST}.{ENDS}")).exists();
                first(&songs, FIRST).map_err(|why| match is_there {
                    true => Couldnt::Last(why),
                    false => Couldnt::Open(why),
                })?
            }
            Some(folder) => (open_last(&folder).map_err(Couldnt::Last)?, folder),
        },
    };
    let mut found = Found { opened, folder };
    if let Err(why) = remember(own, &found.folder) {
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
fn last(own: &Path) -> Result<Option<PathBuf>, String> {
    let file = own.join(LAST);
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(cant_tell(&file, &e.to_string())),
    };
    let said: Value = serde_json::from_str(&text).unwrap_or_default();
    match said["song"].as_str() {
        Some(song) => Ok(Some(song.into())),
        None => Err(cant_tell(&file, "it doesn't name a song")),
    }
}

fn cant_tell(file: &Path, why: &str) -> String {
    let file = file.display();
    format!("it can't tell which song was open last, from {file}: {why}")
}

/// After a crash at any point the file has the old song in it, or the new one.
fn remember(own: &Path, song: &Path) -> io::Result<()> {
    let name = song.to_str();
    let name = name.ok_or_else(|| io::Error::other("its folder's name isn't text"))?;
    let new = own.join(format!("{LAST}.new"));
    let mut file = File::create(&new)?;
    writeln!(file, "{}", json!({ "song": name }))?;
    file.sync_all()?;
    fs::rename(&new, own.join(LAST))
}

/// Our first song in the person's folder of songs. It's made there once, and from then on it's theirs.
fn first(songs: &Path, name: &str) -> Result<(Opened, PathBuf), String> {
    let there = songs.join(format!("{name}.{ENDS}"));
    if there.symlink_metadata().is_err() {
        make_first(songs, name, &there)?;
    }
    Ok((saving::open(&there, translator::nodes())?, there))
}

/// The same, for someone who has to get to a song. One that's there and can't be opened is left exactly as it is, and
/// there's another beside it, such as "First song 2".
fn first_that_opens(songs: &Path) -> Result<(Opened, PathBuf), String> {
    let mut found = first(songs, FIRST);
    for n in 2..=MOST_FIRST {
        if found.is_ok() {
            break;
        }
        found = first(songs, &format!("{FIRST} {n}"));
    }
    found
}

/// It gets its name once all of it is there and on the disk, so a crash never leaves a part of it to be opened later.
fn make_first(songs: &Path, name: &str, there: &Path) -> Result<(), String> {
    let half = songs.join(format!(".{name}.{}.new", std::process::id()));
    let Opened {
        mut song,
        mut saver,
        ..
    } = saving::make(&half, translator::nodes())?;
    let made = first_song(&mut song, name).and_then(|()| {
        saver.save(&song);
        saver.close(&song)
    });
    let named = made.and_then(|()| {
        let named = fs::rename(&half, there).and_then(|()| File::open(songs)?.sync_all());
        named.map_err(|e| format!("it couldn't get its name: {e}"))
    });
    named.map_err(|why| {
        let _ = fs::remove_dir_all(&half); // only what was just made here
        format!("{name} couldn't be made in {}: {why}", songs.display())
    })
}

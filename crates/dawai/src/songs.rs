//! Which song dawai opens when it starts.
//!
//! It remembers the song that was open last, in its own folder, and opens that. If that can't be done it says so, and
//! never opens another one without a word. The first time, it makes [`FIRST`] in the person's folder of songs: an ordinary
//! song of their own, to hear and to change.
use crate::first_song::{FIRST, first_song};
use crate::folder::Folder;
use crate::follows::Follows;
use crate::kept::Kept;
use crate::known::{NEWEST, has_moved};
use crate::{PERSON, you};
use serde_json::{Value, json};
use song::saving::{self, Because, CantOpen, Note, Opened, Trouble};
use song::{Song, folders};
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};

/// Where dawai's own folder says which song was open last.
pub const LAST: &str = "last-song.json";

/// In that file, where the song is if it isn't at the first place.
const OR: &str = "or";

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
    /// The same, and it stays closed.
    Rename,
    /// It goes in the Bin.
    Bin,
    /// A person only looks at what's in it.
    Look,
}

impl Then {
    fn says(self) -> &'static str {
        match self {
            Then::Start => "try again",
            Then::Open => "open it again",
            Then::Rename => "rename it again",
            Then::Bin => "move it to the Bin again",
            Then::Look => "look again",
        }
    }
}

/// What the folder of a song is called, without its ending.
pub(crate) fn folder_name(folder: &Path) -> String {
    let name = folder.file_stem().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into()
}

/// `folder`: the song's. It's called what that is called, because a damaged song can't say its own name.
///
/// chief-designer-1 settled the words (#467). cant-open.json has them too, for this crate's tests and for the window's gallery.
pub(crate) fn why(folder: &Path, cant: CantOpen, then: Then) -> Why {
    // It's another app's, or its place makes no sense, and that's said for a person already.
    if cant.because == Because::Unreadable && folders::ours(folder).is_err() {
        return cant.details.into();
    }
    Why {
        said: says_why(&folder_name(folder), cant.because, then),
        details: Some(cant.details),
    }
}

/// The same words without looking at the disk. `name`: what the song is called.
pub(crate) fn says_why(name: &str, because: Because, then: Then) -> String {
    const AS_IT_WAS: &str = "Nothing in its folder was changed.";
    let (name, then) = (format!("“{name}”"), then.says());
    match because {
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
    }
}

/// Words for a person when [`is_partly_online`].
pub(crate) fn only_online(folder: &Path, then: Then) -> String {
    says_only_online(&folder_name(folder), then)
}

pub(crate) fn says_only_online(name: &str, then: Then) -> String {
    let then = then.says();
    format!(
        "“{name}” isn't all on this Mac: some of it is only in iCloud. Download it in Finder, then {then}."
    )
}

/// Whether the Mac has only the name of something in this song's folder, and the rest of it is in iCloud. Opening the song would
/// fetch it, or the song would seem to have lost it. Looking at names and marks fetches nothing. What can't be looked at is left
/// for the opening to say. `is_online`: [`folders::is_only_online`].
pub(crate) fn is_partly_online(folder: &Path, is_online: fn(&Metadata) -> bool) -> bool {
    let Ok(its) = fs::symlink_metadata(folder) else {
        return false;
    };
    // Before a folder is read, because that would fetch what's in it.
    if is_online(&its) {
        return true;
    }
    if !its.is_dir() {
        // What macOS put there before 14, in the place of each such file.
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        return name.starts_with('.') && name.ends_with(".icloud");
    }
    let Ok(files) = fs::read_dir(folder) else {
        return false;
    };
    let mut files = files.filter_map(Result::ok);
    files.any(|file| is_partly_online(&file.path(), is_online))
}

/// How to open one. `person`: where [`PERSON`] is kept.
struct How {
    person: Kept,
    newest: Kept,
    follows: Option<Follows>,
}

impl How {
    /// Also gives where it is then: its folder may have got the song's name.
    fn opens(&self, folder: &Path) -> Result<(Opened, PathBuf), Why> {
        if is_partly_online(folder, folders::is_only_online) {
            return Err(only_online(folder, Then::Start).into());
        }
        let opened = match &self.follows {
            Some(follows) => follows.opens(folder.into(), &self.person),
            None => you::open_song(folder, &self.person).map(|opened| (opened, folder.into())),
        };
        let (opened, now) = opened.map_err(|cant| why(folder, cant, Then::Start))?;
        if now != folder {
            has_moved(&self.newest, folder, &now);
        }
        Ok((opened, now))
    }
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
    let kept = own.keeps(LAST);
    let how = How {
        person: own.keeps(PERSON),
        newest: own.keeps(NEWEST),
        follows: asked
            .songs()?
            .map(|songs| Follows::new(songs, kept.clone())),
    };
    let (opened, folder) = match asked {
        Asked::This(folder) => {
            let folder = folders::ours(folder)?;
            match folder.symlink_metadata() {
                Ok(_) => how.opens(&folder)?,
                Err(_) => (saving::make(&folder, translator::nodes())?, folder),
            }
        }
        Asked::First(songs) => first_that_opens(&folders::ours(songs)?, &how)?,
        Asked::Last(songs) => match last(&kept).map_err(Couldnt::Last)? {
            None => {
                let songs = folders::ours(songs)?;
                // It's there and can't be opened, so there's the same way out as for the last one.
                let is_there = named(&songs, FIRST).exists();
                first(&songs, FIRST, &how).map_err(|why| match is_there {
                    true => Couldnt::Last(why),
                    false => Couldnt::Open(why),
                })?
            }
            Some(folder) => how.opens(&folder).map_err(Couldnt::Last)?,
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

/// The song that was open last, if there ever was one. If dawai ended while its folder was getting another name, it's in one of two
/// places.
pub(crate) fn last(kept: &Kept) -> Result<Option<PathBuf>, Why> {
    let text = match kept.read() {
        Ok(Some(text)) => text,
        Ok(None) => return Ok(None),
        Err(e) => return Err(cant_tell(&e.to_string())),
    };
    let said: Value = serde_json::from_slice(&text).unwrap_or_default();
    let at = |which: &str| said[which].as_str().map(PathBuf::from);
    let is_there = |at: &Path| at.symlink_metadata().is_ok();
    match (at("song"), at(OR)) {
        (Some(song), Some(or)) if !is_there(&song) && is_there(&or) => Ok(Some(or)),
        (Some(song), _) => Ok(Some(song)),
        (None, _) => Err(cant_tell("it doesn't name a song")),
    }
}

fn cant_tell(why: &str) -> Why {
    Why {
        said: "dawai can't tell which song was open last. Your songs weren't changed.".into(),
        details: Some(format!("{LAST} in dawai's own folder can't be read: {why}")),
    }
}

/// Whether it says that this song was open last, or that its folder was getting this place.
pub(crate) fn is_last(kept: &Kept, song: &Path) -> io::Result<bool> {
    let text = kept.read()?.unwrap_or_default();
    let said: Value = serde_json::from_slice(&text).unwrap_or_default();
    let is_it = |which: &str| said[which].as_str().map(Path::new) == Some(song);
    Ok(is_it("song") || is_it(OR))
}

pub(crate) fn remember(kept: &Kept, song: &Path) -> io::Result<()> {
    kept.write(&format!("{}\n", json!({ "song": in_text(song)? })))
}

/// The same while its folder gets another name. An older dawai only reads the first.
pub(crate) fn remember_both(kept: &Kept, song: &Path, or: &Path) -> io::Result<()> {
    let both = json!({"song": in_text(song)?, OR: in_text(or)?});
    kept.write(&format!("{both}\n"))
}

fn in_text(song: &Path) -> io::Result<&str> {
    let name = song.to_str();
    name.ok_or_else(|| io::Error::other("its folder's name isn't text"))
}

/// Where our first song is in the person's folder of songs, or another by that name and a number.
fn named(songs: &Path, name: &str) -> PathBuf {
    songs.join(format!("{name}.{ENDS}"))
}

/// Our first song in the person's folder of songs. It's made there once, whole or not at all, and from then on it's theirs.
/// How we made it isn't in its history, so they can't undo a part of it.
fn first(songs: &Path, name: &str, how: &How) -> Result<(Opened, PathBuf), Why> {
    let there = named(songs, name);
    if there.symlink_metadata().is_ok() {
        return how.opens(&there);
    }
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, name)?;
    Ok((saving::make_from(&there, song)?, there))
}

/// The same, for someone who has to get to a song. One that's there and can't be opened is left exactly as it is, and
/// there's another beside it, such as "First song 2". But nothing is wrong with one that's only open already.
fn first_that_opens(songs: &Path, how: &How) -> Result<(Opened, PathBuf), Why> {
    let others = (2..=MOST_FIRST).map(|n| format!("{FIRST} {n}"));
    let mut why = None;
    for name in std::iter::once(FIRST.to_string()).chain(others) {
        let there = named(songs, &name);
        // Only then is the song the trouble. Otherwise it's the folder, and another name is no help.
        let is_there = there.symlink_metadata().is_ok();
        match first(songs, &name, how) {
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

    /// The mark is given by the test: nothing here can make such a file.
    #[test]
    fn a_song_thats_partly_online_isnt_opened_and_says_so() {
        let name = format!("dawai-partly-online-{}", std::process::id());
        let song = std::env::temp_dir().join(name).join("Rain song.dawai");
        let samples = song.join("samples");
        fs::create_dir_all(&samples).unwrap();
        fs::write(samples.join("kick.wav"), "online").unwrap();
        let marked = |its: &Metadata| its.is_file() && its.len() == 6;
        assert!(is_partly_online(&song, marked));
        assert!(is_partly_online(&song, |its| its.is_dir()));
        assert!(!is_partly_online(&song, |_| false));
        fs::write(samples.join(".snare.wav.icloud"), "").unwrap();
        assert!(is_partly_online(&song, |_| false));
        fs::remove_dir_all(song.parent().unwrap()).unwrap();
        assert!(!is_partly_online(&song, |_| true), "it's gone");
        let words = include_str!("../cant-open.json");
        let words: Value = serde_json::from_str(words).unwrap();
        let said = only_online(&song, Then::Start);
        assert_eq!(said, words["only_online"].as_str().unwrap());
    }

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
            let why = why(folder, CantOpen { because, details }, Then::Start);
            assert_eq!(why.said, words[which].as_str().unwrap());
            assert_eq!(why.details.as_deref(), Some("exactly why"));
        }
    }
}

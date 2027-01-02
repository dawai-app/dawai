//! What's in a song that isn't open: its sounds and its versions, as they are on the disk. The library's threads hand
//! [`song::saving::inside`] the files, and nothing there is ever written, locked or put right.
//!
//! A sound in a song has a number as one in a folder has, from the same count, and it's heard and brought in the same way. The number
//! stands for the song, the recording and the name that it has there: in another version the same recording can be called something
//! else, and it comes in under the name that was seen. Where it is isn't kept, because the song can get another name meanwhile.
//!
//! Its recording can be anything at all by now. So all of it is read and compared with its name before anybody hears it or gets it:
//! see [`Wanted::recording`].
use super::{All, Browser, LOOKS};
use crate::library::{Folder, Inside, SongFolder, Sound, State, ToRead, Why, order};
use crate::open_song::row_of_a_version;
use crate::songs::{Then, says_only_online, says_why};
use link::{FoundInside, NotInside, ROWS, SoundInSong, VersionRow, WantsInside};
use song::saving::inside::{CantLook, InSong, people_in, sounds_in, versions_in};
use song::saving::{Because, Version, is_a_recording};
use song::{People, Who};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;

/// The sounds in songs that somebody was told of since dawai started.
#[derive(Default)]
pub(super) struct InSongs {
    numbers: HashMap<Recording, u64>,
    recordings: HashMap<u64, Recording>,
    /// Those with something else in their file.
    changed: HashSet<u64>,
    /// What songs hang together with that are in no folder that was opened: by their disk or the folder they're in.
    on: HashMap<PathBuf, Folder>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Recording {
    song: u64,
    /// What a sample in it says its file is called.
    file: String,
    name: String,
}

/// A sound that somebody wants to hear or to bring in, wherever it was listed.
#[derive(Clone)]
pub(super) struct Wanted {
    pub what: ToRead,
    /// As it's listed.
    pub name: String,
    /// The picked folder it's in. None if it's in a song.
    pub folder: Option<u64>,
}

impl Wanted {
    pub fn found(folder: u64, sound: &Sound) -> Wanted {
        Wanted {
            what: sound.into(),
            name: sound.name(),
            folder: Some(folder),
        }
    }

    /// What its file is called in its song, for which the whole of it has to be right. None for a file in a folder.
    pub fn recording(&self) -> Option<&str> {
        match &self.what {
            ToRead::Found(_) => None,
            ToRead::Recording(_, file) => Some(file),
        }
    }

    /// The name of a file with this in it. A sample is called after that, without the ending.
    pub fn source(&self) -> String {
        match self.recording().and_then(|file| file.rsplit_once('.')) {
            Some((_, ending)) => format!("{}.{ending}", self.name),
            None => self.name.clone(),
        }
    }
}

/// What was read of a song.
struct Looked {
    /// None if only one of them was asked for.
    versions: Option<Result<Vec<Version>, Why>>,
    people: People,
    sounds: Result<Vec<InSong>, CantLook<Why>>,
}

impl Looked {
    /// Refused if the song isn't there any more by the end, because then it would seem to be damaged.
    fn at(inside: &mut Inside, version: Option<u64>) -> Result<Looked, Why> {
        let looked = Looked {
            versions: version.is_none().then(|| versions_in(inside)),
            people: match version {
                None => people_in(inside).unwrap_or_default(),
                Some(_) => People::default(),
            },
            sounds: sounds_in(inside, &translator::nodes(), version),
        };
        inside.is_still_here().map(|()| looked)
    }
}

/// The `why` is as messages.ts has it.
fn not_inside(wrong: String, fix: Option<&'static str>, why: &'static str) -> NotInside {
    NotInside {
        wrong,
        fix,
        why,
        versions: None,
    }
}

/// `name`: the song's.
fn cant_read(name: &str, why: Why) -> NotInside {
    let says = |because, why| not_inside(says_why(name, because, Then::Look), None, why);
    match why {
        Why::Gone => says(Because::NoFolder, "not_there"),
        Why::NotAllowed => says(Because::NotAllowed, "not_allowed"),
        Why::OnlyOnline => not_inside(says_only_online(name, Then::Look), None, "only_online"),
        Why::NotAnswering => not_inside(
            format!("The disk with “{name}” isn't answering"),
            Some("Look whether it's connected, and then look again"),
            "failed",
        ),
        Why::NotSafe | Why::MayNot(_) | Why::Changed | Why::Failed => {
            says(Because::Unreadable, "failed")
        }
    }
}

/// What's wrong exactly isn't in the log: it can quote the song, and what's in that isn't ours.
fn cant_look(name: &str, version: Option<u64>, why: CantLook<Why>) -> NotInside {
    let says = |because, why| not_inside(says_why(name, because, Then::Look), None, why);
    let its = |wrong: &str, why| not_inside(format!("That version of “{name}” {wrong}"), None, why);
    match (why, version) {
        (CantLook::No(why), _) => cant_read(name, why),
        (CantLook::NotThere, None) => says(Because::NoSong, "damaged"),
        (CantLook::Newer, None) => says(Because::Newer, "newer"),
        (CantLook::Damaged(_), None) => says(Because::Damaged, "damaged"),
        (CantLook::NotThere, _) => its("isn't there.", "not_there"),
        (CantLook::Newer, _) => its(
            "was made by a newer dawai, and this one can't read it. Start the newer one to open it.",
            "newer",
        ),
        (CantLook::Damaged(_), _) => its(
            "is damaged, so dawai can't read it. Nothing in its folder was changed.",
            "damaged",
        ),
    }
}

/// What can hang together with a song here: the whole of a disk that's connected, or the folder it's in.
fn hangs_with(at: &Path) -> PathBuf {
    let mut parts = at.components();
    let is_on_a_disk = parts.next() == Some(Component::RootDir)
        && parts.next() == Some(Component::Normal(OsStr::new("Volumes")));
    match parts.next() {
        Some(disk) if is_on_a_disk => Path::new("/Volumes").join(disk),
        _ => at.parent().unwrap_or(at).into(),
    }
}

impl Browser {
    /// On a thread of its own, which touches no disk: it only waits for the one that does.
    pub(super) fn looks(
        &self,
        wants: WantsInside,
        then: Box<dyn FnOnce(Result<FoundInside, NotInside>) + Send>,
    ) {
        let Some(me) = self.me.upgrade() else { return };
        let thread = thread::Builder::new().name("looks into a song".into());
        // Without a thread `then` is let go, and answers by itself.
        let _ = thread.spawn(move || then(me.inside(&wants)));
    }

    /// Where the song with this number is now, and what it's called.
    fn song(&self, song: u64) -> Option<(PathBuf, String)> {
        let known = &self.songs.get()?.known;
        let (_, one) = known.song(song).filter(|(_, one)| !one.is_gone)?;
        let (_, name) = known.names(&[song]).pop()?;
        Some((one.at(), name))
    }

    fn folder_of(&self, song: PathBuf) -> SongFolder {
        let mut all = self.all();
        let All {
            folders, inside, ..
        } = &mut *all;
        let mut picked = self.picked.all_to_browse().into_iter();
        let on = picked.find_map(|(number, picked)| {
            let read = folders.get(&number).filter(|_| picked.has(&song))?;
            Some(read.folder.clone())
        });
        let on = on.unwrap_or_else(|| {
            let on = inside.on.entry(hangs_with(&song));
            on.or_insert_with(Folder::of_songs).clone()
        });
        SongFolder::new(song, on)
    }

    fn inside(&self, wants: &WantsInside) -> Result<FoundInside, NotInside> {
        let (at, name) = self.song(wants.song).ok_or_else(|| {
            let wrong = "That song isn't in the list any more";
            not_inside(wrong.into(), Some("Look again in its folder"), "not_there")
        })?;
        let looked = self.looked_at(&self.folder_of(at), wants.version);
        let looked = looked.map_err(|why| cant_read(&name, why))?;
        let versions = match looked.versions {
            Some(Ok(versions)) => Some(self.rows_of(&versions, &looked.people)),
            Some(Err(why)) => return Err(cant_read(&name, why)),
            None => None,
        };
        let mut sounds = match looked.sounds {
            Ok(sounds) => sounds,
            Err(why) => {
                return Err(NotInside {
                    versions,
                    ..cant_look(&name, wants.version, why)
                });
            }
        };
        sounds.sort_by(|a, b| {
            let names = order::compare(OsStr::new(&a.name), OsStr::new(&b.name));
            names.then_with(|| a.file.cmp(&b.file))
        });
        let all = sounds.len();
        let sounds = sounds.into_iter().skip(wants.from).take(ROWS);
        Ok(FoundInside {
            sounds: self.numbered(wants.song, sounds),
            all,
            versions: versions.unwrap_or_default(),
        })
    }

    /// Waits for the library, but not for a disk that says nothing.
    fn looked_at(&self, song: &SongFolder, version: Option<u64>) -> Result<Looked, Why> {
        let (tells, told) = channel();
        let asked = self.library.looks_inside(song, move |inside| {
            let went = inside.and_then(|mut inside| Looked::at(&mut inside, version));
            let _ = tells.send(went); // it may have taken too long
        });
        loop {
            match told.recv_timeout(LOOKS) {
                Ok(went) => return went,
                Err(RecvTimeoutError::Timeout) => {
                    if matches!(asked.state(), State::NotAnswering | State::OthersHang) {
                        return Err(Why::NotAnswering);
                    }
                }
                // Only a fault ends it without a word.
                Err(RecvTimeoutError::Disconnected) => return Err(Why::Failed),
            }
        }
    }

    fn rows_of(&self, versions: &[Version], people: &People) -> Vec<VersionRow> {
        let back = self.songs.get().map(|songs| songs.back.clone());
        let you = back.and_then(|back| back.ask(|open| open.you.who.clone()).ok());
        let you = you.unwrap_or_else(|| Who::new(Who::ANY_PERSON));
        let rows = versions.iter();
        rows.map(|one| row_of_a_version(one, &you, people))
            .collect()
    }

    fn numbered(&self, song: u64, sounds: impl Iterator<Item = InSong>) -> Vec<SoundInSong> {
        let mut all = self.all();
        let All { last, inside, .. } = &mut *all;
        let sounds = sounds.map(|one| {
            let its = Recording {
                song,
                file: one.file,
                name: one.name,
            };
            let number = inside.numbers.get(&its).copied().unwrap_or_else(|| {
                *last += 1;
                inside.numbers.insert(its.clone(), *last);
                inside.recordings.insert(*last, its.clone());
                *last
            });
            SoundInSong {
                number,
                name: its.name,
                length: one.length,
                is_missing: !one.is_there || inside.changed.contains(&number),
            }
        });
        sounds.collect()
    }

    /// The sound with this number, in a song or a folder. It can go through a million rows.
    pub(super) fn wanted(&self, number: u64) -> Option<Wanted> {
        let recording = self.all().inside.recordings.get(&number).cloned();
        let Some(Recording { song, file, name }) = recording else {
            let (folder, sound) = self.sound_of(number)?;
            return Some(Wanted::found(folder, &sound));
        };
        // Any other name leads nowhere.
        if !is_a_recording(&file) {
            return None;
        }
        let (at, _) = self.song(song)?;
        Some(Wanted {
            what: ToRead::Recording(self.folder_of(at), file),
            name,
            folder: None,
        })
    }

    /// Somebody has read all of this recording, and it's what its name says or isn't. Whoever asks for the song's sounds is told.
    pub(super) fn knows_recording(&self, number: u64, is_still: bool) {
        let mut all = self.all();
        match is_still {
            true => all.inside.changed.remove(&number),
            false => all.inside.changed.insert(number),
        };
    }
}

#[cfg(test)]
mod tests;

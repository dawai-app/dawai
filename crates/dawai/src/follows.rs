//! A song's name is its folder's name. Here the two are made one again, where they differ.
//!
//! A rename in dawai is an edit, and the folder stays where it is while the song is open, because it's being saved there.
//! [`Follows::closed`] gives the folder that name once the song is closed. [`Follows::opens`] does it for a song where that
//! didn't come about, such as after a crash, or that was renamed before dawai did this.
//!
//! **No folder is ever moved onto anything,** nor one that somebody has open. If it isn't certain that the folder can have the
//! name, it stays as it is: a wrong name is small, and a lost song isn't.
use crate::kept::Kept;
use crate::songs::{ENDS, folder_name, remember, remember_both};
use crate::you;
use song::saving::{self, CantOpen, Note, Opened, Place, Trouble};
use song::{By, Id, Step};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Lets folders follow. Without one, such as with `--song`, whoever started dawai named the folder, and it's never renamed.
#[derive(Clone, Debug)]
pub(crate) struct Follows {
    /// The person's folder of songs.
    songs: PathBuf,
    /// Where it says which song was open last.
    last: Kept,
}

/// Whether the folder can have the song's name.
#[derive(Debug, PartialEq, Eq)]
enum Room {
    /// It has it.
    Has,
    /// It would be here.
    Free(PathBuf),
    /// It never can, or not as long as something else is there. In words for a person.
    No(String),
    /// Nobody can say, or it isn't a folder that dawai would name.
    Unknown,
}

/// Why a folder kept its name.
#[derive(Debug, PartialEq, Eq)]
enum Stays {
    Taken,
    Couldnt(String),
}

impl Follows {
    pub(crate) fn new(songs: PathBuf, last: Kept) -> Follows {
        Follows { songs, last }
    }

    /// Opens the song in this folder, and gives where it is then. If the two names differ, a small file in the folder says what
    /// it was called when they were last the same:
    ///
    /// - It's still called that, or there's no such file: the song was renamed in dawai, and the folder follows.
    /// - It's called something else: somebody renamed it in Finder, and the song gets that name, as a change that can be undone.
    ///
    /// If the folder can't have the song's name, the song gets the folder's too, and its notes say so.
    pub(crate) fn opens(&self, at: PathBuf, person: &Kept) -> Result<(Opened, PathBuf), CantOpen> {
        let mut opened = you::open_song(&at, person)?;
        // A song that something is wrong with is left as it is.
        if !opened.notes.is_empty() || opened.saver.state().trouble.is_some() {
            return Ok((opened, at));
        }
        let name = own_name(&opened);
        let folder = folder_name(&at);
        let room = self.room(&at, &name);
        if room == Room::Unknown {
            return Ok((opened, at));
        }
        if room == Room::Has {
            opened.agreed.is(&folder);
            return Ok((opened, at));
        }
        let was = opened.agreed.name();
        if was.is_some_and(|was| !is_called(&at, was)) {
            gets_name(&mut opened, &folder);
            return Ok((opened, at));
        }
        let to = match room {
            Room::Free(to) => to,
            Room::No(why) => return Ok((gives_way(opened, &name, &folder, &why), at)),
            Room::Has | Room::Unknown => return Ok((opened, at)),
        };
        // It's only ever moved while it's closed.
        let Opened { song, saver, .. } = opened;
        if saver.close(&song).is_err() {
            return Ok((you::open_song(&at, person)?, at));
        }
        let went = self.moves(&at, &to, &name, |_| ());
        let at = if went.is_ok() { to } else { at };
        let mut opened = you::open_song(&at, person)?;
        match went {
            Ok(()) => {}
            Err(Stays::Taken) => opened = gives_way(opened, &name, &folder, &taken(&name)),
            Err(Stays::Couldnt(why)) => opened.notes.push(says(stays(&name, &folder, &why))),
        }
        Ok((opened, at))
    }

    /// The song that was here is closed, and was called this. Gives where its folder is now. If it couldn't follow, why, in a
    /// sentence for a person: it's tried again when the song is next opened.
    pub(crate) fn closed(&self, place: &Place, name: &str) -> Result<PathBuf, String> {
        let at = &*place.at();
        // Somebody has taken it away, or put something else there, such as another song.
        if !place.is_here() || !saving::is_song(at) {
            return Ok(at.into());
        }
        // Somebody has renamed it in Finder since, and the song hasn't got that name: there was no time, or dawai doesn't allow it.
        if saving::agreed_name(at).is_some_and(|was| !is_called(at, &was)) {
            return Ok(at.into());
        }
        let folder = folder_name(at);
        match self.room(at, name) {
            Room::Has | Room::Unknown => Ok(at.into()),
            Room::No(why) => Err(stays(name, &folder, &why)),
            Room::Free(to) => match self.moves(at, &to, name, |_| ()) {
                Ok(()) => Ok(to),
                Err(Stays::Taken) => Err(stays(name, &folder, &taken(name))),
                Err(Stays::Couldnt(why)) => Err(stays(name, &folder, &why)),
            },
        }
    }

    /// What a person is told beforehand, if the folder won't be able to follow once this song is closed.
    pub(crate) fn wont(&self, at: &Path, name: &str) -> Option<String> {
        match self.room(at, name) {
            Room::No(why) => Some(stays(name, &folder_name(at), &why)),
            _ => None,
        }
    }

    fn room(&self, at: &Path, name: &str) -> Room {
        let (Some(here), Some(ending)) = (at.parent(), at.extension()) else {
            return Room::Unknown;
        };
        let folder = at.file_stem().and_then(|name| name.to_str());
        // One that isn't text couldn't be the song's, and one that starts with a dot isn't listed.
        if ending != ENDS || folder.is_none_or(|name| name.is_empty() || name.starts_with('.')) {
            return Room::Unknown;
        }
        if is_called(at, name) {
            return Room::Has;
        }
        if let Err(no) = tools::check_name(name) {
            return Room::No(format!("{}.", no.wrong));
        }
        let to = here.join(format!("{name}.{ENDS}"));
        match fs::symlink_metadata(&to) {
            // Its own name in other capitals.
            Ok(there) if which(at) == Some((there.dev(), there.ino())) => {}
            Ok(_) => return Room::No(taken(name)),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(_) => return Room::Unknown,
        }
        match leads_to(&self.songs, at) {
            Ok(false) => Room::Free(to),
            Ok(true) => Room::No("A link in your songs folder leads to it.".into()),
            Err(_) => Room::Unknown,
        }
    }

    /// Gives the folder of a song that's closed the song's name. See [`moves`].
    fn moves(
        &self,
        at: &Path,
        to: &Path,
        name: &str,
        mut step: impl FnMut(&str),
    ) -> Result<(), Stays> {
        let went = moves(&self.last, at, to, &mut step, |step| {
            saving::move_folder(at, to, name, |at, to| {
                system::rename_onto_nothing(at, to)?;
                step("agrees");
                Ok(())
            })
        });
        let couldnt = |why: String| Stays::Couldnt(format!("{}.", why.trim_end_matches('.')));
        went.map_err(|not| match not {
            NotMoved::Unknown(why) => couldnt(why),
            NotMoved::Disk(e) if e.kind() == ErrorKind::AlreadyExists => Stays::Taken,
            NotMoved::Disk(e) => couldnt(reason(&e)),
        })
    }
}

/// Why a folder wasn't given another name. It's where it was.
#[derive(Debug)]
pub(crate) enum NotMoved {
    /// Nobody can say whether it's the one that was open last. In words for a person.
    Unknown(String),
    Disk(io::Error),
}

/// Gives the folder of a closed song another name, by `goes`, which says whether that's sure to be on disk. `last` is where it says
/// which song was open last. If it's that one, both places are written there first, so that it's found wherever a crash leaves it.
/// If they can't be, nothing is moved. `step` is told before each step.
pub(crate) fn moves(
    last: &Kept,
    at: &Path,
    to: &Path,
    step: &mut dyn FnMut(&str),
    goes: impl FnOnce(&mut dyn FnMut(&str)) -> io::Result<bool>,
) -> Result<(), NotMoved> {
    let newest = crate::songs::last(last).map_err(|why| NotMoved::Unknown(why.said))?;
    let is_last = newest.is_some_and(|newest| newest == at);
    step("both");
    if is_last {
        remember_both(last, at, to).map_err(NotMoved::Disk)?;
    }
    step("moves");
    let synced = goes(&mut *step).map_err(|e| {
        if is_last {
            // If this fails, the old place is still the first of the two.
            let _ = remember(last, at);
        }
        NotMoved::Disk(e)
    })?;
    step("one");
    // Until the new name is sure to be on disk, the old one is still worth knowing.
    if is_last && synced {
        let _ = remember(last, to);
    }
    Ok(())
}

/// What the song calls itself.
fn own_name(opened: &Opened) -> String {
    let name = opened.song.records().name(Id::SONG);
    name.unwrap_or_default().into()
}

pub(crate) fn which(path: &Path) -> Option<(u64, u64)> {
    let there = fs::symlink_metadata(path).ok()?;
    Some((there.dev(), there.ino()))
}

/// Whether this is the folder's name. A disk can write an é in another way than it was given, and take both for the same: then
/// they are. In other capitals it's another name.
pub(crate) fn is_called(at: &Path, name: &str) -> bool {
    let folder = folder_name(at);
    if folder == name {
        return true;
    }
    if folder.is_ascii() && name.is_ascii() || folder.to_lowercase() == name.to_lowercase() {
        return false;
    }
    // A name can be no path, such as `a/b`.
    if tools::check_name(name).is_err() {
        return false;
    }
    let same = at.with_file_name(format!("{name}.{ENDS}"));
    which(at).is_some_and(|one| which(&same) == Some(one))
}

/// Whether a link right in this folder leads there. It would lead to nothing once that has another name.
pub(crate) fn leads_to(folder: &Path, at: &Path) -> io::Result<bool> {
    let files = match fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        files => files?,
    };
    for file in files {
        let file = file?;
        if file.file_type()?.is_symlink()
            && song::folders::really(&file.path()).is_ok_and(|real| real.starts_with(at))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The song takes its folder's name instead, because that can't have the song's.
fn gives_way(mut opened: Opened, name: &str, folder: &str, why: &str) -> Opened {
    if gets_name(&mut opened, folder) {
        let said = format!(
            "This song was called “{name}”, and now it's called “{folder}”, as its folder is. {why}"
        );
        opened.notes.push(says(said));
    }
    opened
}

/// Gives the song its folder's name, as a change like any other. Says whether it has it.
fn gets_name(opened: &mut Opened, name: &str) -> bool {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let date = since.map_or(0, |since| since.as_millis() as i64);
    let steps = vec![Step::set(Id::SONG, "name", name.to_string())];
    let by = By::new(&opened.people.dawai(), date, 1);
    if opened.song.edit(steps, by).is_err() {
        return false;
    }
    opened.saver.save_people(&opened.people);
    opened.saver.save(&opened.song);
    // Not before: if the name were lost after that, the folder would seem to have the older one.
    if opened.saver.wait().trouble.is_none() {
        opened.agreed.is(name);
    }
    true
}

fn taken(name: &str) -> String {
    format!("There's already something called “{name}” in the same folder.")
}

/// `why`: a sentence.
fn stays(name: &str, folder: &str, why: &str) -> String {
    format!("“{name}” is still called “{folder}” in Finder. {why}")
}

fn says(what: String) -> Note {
    Note::new(Trouble::Other, what)
}

fn reason(e: &io::Error) -> String {
    let why = match e.raw_os_error() {
        Some(_) => crate::bring_in::reason(e),
        // The words are our own.
        None => e.to_string(),
    };
    format!("The folder couldn't be renamed: {why}")
}

#[cfg(test)]
mod tests;

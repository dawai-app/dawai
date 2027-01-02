//! A closed song gets another name, by giving its folder that name. The song itself isn't read: it gets the name when it's next
//! opened, as after a rename in Finder. See `follows.rs`.
//!
//! **No folder is moved onto anything,** nor one that somebody has open, here or in another dawai.
use super::{
    MAY_NOT_WRITE, There, is_nowhere, lock, lock_by, looks_beside, names_but, not_there,
    without_path,
};
use crate::bring_in::reason;
use crate::follows::{NotMoved, leads_to, moves};
use crate::songs::{ENDS, Then, folder_name, is_partly_online, only_online, why};
use song::folders;
use song::saving::{self, CantOpen};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};
use tools::{Because, Cant, No, check_new_name};

/// How long a song that somebody has just left may take to be closed. Its disk can hang.
const LETS_GO: Duration = Duration::from_secs(4);
/// Once it's closed its folder may still get the song's name, which is quick. Whoever comes in between is right too: then it keeps theirs.
const GETS_ITS_NAME: Duration = Duration::from_millis(100);

impl There {
    /// Gives the song with this number another name. If that's refused, nothing has changed. It takes as long as its disk does.
    pub(crate) fn renames(&self, number: u64, name: &str) -> Result<(), No> {
        // Before any disk is asked which others there are.
        check_new_name(name, [])?;
        self.is_let_go(number)?;
        let at = self.numbered(number)?;
        // And before anything is locked, so a disk that hangs here holds up nobody else.
        is_as_it_was(&at)?;
        if is_partly_online(&at, folders::is_only_online) {
            let said = only_online(&at, Then::Rename);
            return Err(No::Cant(Cant::because(Because::OnlyOnline, &said)));
        }

        // One after the other, and not while a song is opened or its folder follows its name.
        let places = lock(&self.places);
        // It can just have been closed, and have its own name by now.
        let at = self.numbered(number)?;
        if folder_name(&at) == name {
            return Ok(());
        }
        is_closed(&at, Then::Rename)?;
        let folder = at.parent().unwrap_or(&at);
        let mut names = names_but(folder, Some(&at)).map_err(|e| couldnt(&at, &e))?;
        // The open one's folder gets that name once it's closed.
        if self.follows.is_some() && self.open_at().parent() == Some(folder) {
            names.push(self.name.clone());
        }
        check_new_name(name, names.iter().map(String::as_str))?;
        if let Some(songs) = &self.songs
            && leads_to(songs, &at).map_err(|e| couldnt(&at, &e))?
        {
            let wrong = format!(
                "“{}” can't be renamed: a link in your songs folder leads to it, and would stop working. Remove the link in Finder first.",
                folder_name(&at)
            );
            return Err(No::Cant(Cant::because(Because::Failed, &wrong)));
        }

        let to = folder.join(format!("{name}.{ENDS}"));
        let went = moves(&places.kept, &at, &to, &mut |_| (), |_| {
            saving::rename_folder(&at, &to, mac::rename_onto_nothing)
        });
        went.map_err(|not| match not {
            NotMoved::Unknown(why) => No::Cant(Cant::because(Because::Failed, &why)),
            NotMoved::Disk(e) => match e.kind() {
                // It came since the others were looked at.
                ErrorKind::AlreadyExists => No::Taken(name.into()),
                ErrorKind::ResourceBusy => cant(&at, saving::Because::InUse, Then::Rename),
                _ => couldnt(&at, &e),
            },
        })?;
        self.known.moved(&at, &to);
        self.known.save();
        self.looks_beside_the_open();
        Ok(())
    }

    /// Waits a little for a song that somebody has only just left. It's this dawai that still has it, and no other.
    pub(super) fn is_let_go(&self, number: u64) -> Result<(), No> {
        let until = Instant::now() + LETS_GO;
        let mut free = None;
        while self.known.is_closing(number) {
            let at = self.numbered(number)?;
            // Looking takes its lock for a moment, and whoever gives its folder another name needs that.
            let places = lock_by(&self.places, until);
            let is_in_use = places.is_none() || saving::is_in_use(&at);
            drop(places);
            if is_in_use {
                free = None;
            } else if free.get_or_insert_with(Instant::now).elapsed() > GETS_ITS_NAME {
                break;
            }
            if Instant::now() >= until {
                let name = folder_name(&at);
                let said = format!("“{name}” is still being closed. Try again in a moment.");
                return Err(No::Cant(Cant::because(Because::Failed, &said)));
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    /// Which names the open song can't have, now that a folder beside it may have gone or got another name.
    pub(super) fn looks_beside_the_open(&self) {
        if self.follows.is_some() {
            let open = lock(&self.taken).by;
            looks_beside(&self.taken, open, &self.known.at(open));
        }
    }
}

/// Why nothing is done with the song that's here, in the words for a song that can't be opened.
pub(super) fn cant(at: &Path, because: saving::Because, then: Then) -> No {
    let details = without_path(&format!("{because:?}: {}", at.display()), at);
    let cant = CantOpen {
        because,
        details: details.clone(),
    };
    No::Cant(Cant {
        why: details,
        said: Some(why(at, cant, then).said),
        because: Some(super::because(because)),
    })
}

/// There's a song here, and nobody has it open, as far as can be told without its lock.
pub(super) fn is_closed(at: &Path, then: Then) -> Result<(), No> {
    if !saving::is_song(at) {
        return Err(match fs::symlink_metadata(at) {
            Err(e) if is_nowhere(&e) => No::Cant(not_there(&folder_name(at))),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                cant(at, saving::Because::NotAllowed, then)
            }
            _ => cant(at, saving::Because::NoSong, then),
        });
    }
    match saving::is_in_use(at) {
        true => Err(cant(at, saving::Because::InUse, then)),
        false => Ok(()),
    }
}

/// A link that has come since leads to what nobody picked, and another app's songs are never touched.
pub(super) fn is_as_it_was(at: &Path) -> Result<(), No> {
    super::is_no_link(at).map_err(No::Cant)?;
    match folders::ours(at) {
        Ok(ours) if ours == at => Ok(()),
        Ok(_) => Err(No::Cant(not_there(&folder_name(at)))),
        Err(why) => Err(No::Cant(without_path(&why, at).into())),
    }
}

fn couldnt(at: &Path, e: &io::Error) -> No {
    let name = folder_name(at);
    if is_nowhere(e) {
        return No::Cant(not_there(&name));
    }
    let why = match e.raw_os_error() {
        Some(_) => reason(e),
        // The words are our own.
        None => without_path(&e.to_string(), at),
    };
    let (because, said) = match e.kind() {
        ErrorKind::PermissionDenied => (
            Because::NotAllowed,
            format!(
                "The Mac doesn't let dawai rename “{name}”. Look in System Settings under Privacy & Security, and at who may change the folder that it's in."
            ),
        ),
        _ => (
            Because::Failed,
            format!("“{name}” couldn't be renamed: {why}"),
        ),
    };
    let why = match because {
        Because::NotAllowed => MAY_NOT_WRITE.into(),
        _ => said.clone(),
    };
    No::Cant(Cant {
        why,
        said: Some(said),
        because: Some(because),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder;
    use crate::library::tests::Place;
    use crate::shelf::Shelf;
    use crate::songs::{LAST, is_last, remember};
    use song::Song;
    use std::sync::Arc;

    /// What's left to do for it then has nothing to take back. Also if somebody had moved it in Finder while it was open.
    #[test]
    fn a_song_thats_renamed_just_as_its_closed_keeps_that_name() {
        for (calls_itself, is_moved) in [
            ("Rain", false),
            ("Dusk", false),
            ("Rain", true),
            ("Dusk", true),
        ] {
            let place = Place::new();
            let at = |name: &str| place.sounds().join(format!("{name}.{ENDS}"));
            let makes =
                |name: &str| saving::make_from(&at(name), Song::new(translator::nodes())).unwrap();
            let (open, hail) = (makes("Rain"), makes("Hail"));
            hail.saver.close(&hail.song).unwrap();
            let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
            let mut shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
            shelf.keeps_up(Arc::default());
            let rain = shelf.known().numbers([at("Rain")])[0];
            let now = match is_moved {
                true => place.sounds().join("Album").join(format!("Rain.{ENDS}")),
                false => at("Rain"),
            };
            if is_moved {
                fs::create_dir(now.parent().unwrap()).unwrap();
                fs::rename(at("Rain"), &now).unwrap();
            }
            let after = shelf.opens(hail.place, None, calls_itself, 1);
            // The last of it is saved where it is now.
            open.saver.close(&open.song).unwrap();
            let there = shelf.there("Hail", None);
            assert!(there.numbered(rain).is_ok_and(|at| at == now));
            assert!(there.renames(rain, "Snow").is_ok());
            assert!(after(true).followed.is_ok());

            let snow = now.with_file_name(format!("Snow.{ENDS}"));
            assert_eq!(shelf.known().names(&[rain]), [(rain, "Snow".into())]);
            assert!(there.numbered(rain).is_ok_and(|now| now == snow));
            assert!(snow.is_dir() && !now.exists() && !at("Rain").exists());
            assert!(!now.with_file_name(format!("Dusk.{ENDS}")).exists());
        }
    }

    /// Somebody puts it in the Bin after another song is open, and before it's closed. Nothing follows it there.
    #[test]
    fn a_song_thats_put_in_the_bin_while_its_closed_isnt_there_any_more() {
        let place = Place::new();
        let at = |name: &str| place.sounds().join(format!("{name}.{ENDS}"));
        let makes =
            |name: &str| saving::make_from(&at(name), Song::new(translator::nodes())).unwrap();
        let (open, hail) = (makes("Rain"), makes("Hail"));
        let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
        let last = own.keeps(LAST);
        remember(&last, &at("Rain")).unwrap();
        let mut shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
        shelf.keeps_up(Arc::default());
        let rain = shelf.known().numbers([at("Rain")])[0];
        let after = shelf.opens(hail.place.clone(), None, "Dusk", 1);

        let bin = place.sounds().join(".Trash");
        let binned = bin.join(format!("Rain.{ENDS}"));
        fs::create_dir(&bin).unwrap();
        fs::rename(at("Rain"), &binned).unwrap();
        let history = || fs::read(binned.join("history.jsonl")).unwrap();
        let before = history();
        let is_closed = open.saver.close(&open.song).is_ok();
        assert_eq!(open.place.at(), at("Rain"));
        assert!(is_last(&last, &at("Rain")).unwrap());
        assert!(after(is_closed).followed.is_ok());

        assert!(is_last(&last, &at("Hail")).unwrap());
        let there = shelf.there("Hail", None);
        assert!(there.numbered(rain).is_ok_and(|now| now == at("Rain")));
        let is_not_there = |no: No| match no {
            No::Cant(cant) => matches!(cant.because, Some(Because::NotThere)),
            _ => false,
        };
        assert!(
            there
                .opens_number(rain, None, None)
                .is_err_and(is_not_there)
        );
        assert!(there.renames(rain, "Snow").is_err_and(is_not_there));
        assert_eq!(fs::read_dir(&bin).unwrap().count(), 1);
        assert!(history() == before && !at("Rain").exists() && !at("Dusk").exists());
    }
}

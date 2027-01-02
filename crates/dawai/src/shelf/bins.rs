//! A song goes in the Mac's own Bin, or is shown in Finder. Both are for a person only, and go by the song's number.
//!
//! **dawai never deletes a song.** It can be put back from the Bin, and without a Bin on its disk it stays where it is.
use super::renames::{cant, is_as_it_was, is_closed};
use super::{There, is_nowhere, lock, not_there};
use crate::bring_in::reason;
use crate::follows::which;
use crate::songs::{Then, folder_name, is_partly_online, only_online};
use song::folders;
use song::saving;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use system::NotBinned;
use tools::{Because, Cant, No};

impl There {
    /// Has `goes` put the closed song with this number in the Bin: [`system::move_to_bin`], or what stands in for it in a test. If it's
    /// refused, the song is where it was. It takes as long as its disk does.
    pub(crate) fn bins(
        &self,
        number: u64,
        goes: impl FnOnce(&Path) -> Result<(), NotBinned>,
    ) -> Result<(), No> {
        self.is_let_go(number)?;
        let at = self.numbered(number)?;
        // Before anything is locked, so a disk that hangs here holds up nobody else.
        is_as_it_was(&at)?;
        let its = which(&at).ok_or_else(|| gone(&folder_name(&at)))?;
        if saving::is_in_a_bin(&at) {
            let said = format!("“{}” is in the Bin already.", folder_name(&at));
            return Err(No::Cant(Cant::because(Because::Failed, &said)));
        }
        if is_partly_online(&at, folders::is_only_online) {
            let said = only_online(&at, Then::Bin);
            return Err(No::Cant(Cant::because(Because::OnlyOnline, &said)));
        }
        // Somebody can have moved the open one in there, and nothing was saved since. It tells others, so nothing may be locked yet.
        let open = self.known.place(self.open);
        let open = open.and_then(|place| place.finds().ok());
        let open = open.unwrap_or_else(|| self.open_at());
        if is_inside(&open, its) {
            return Err(has_another(&at, &open));
        }

        self.bins_it(number, its, goes)
    }

    /// `its`: which folder the song had when it was asked for.
    fn bins_it(
        &self,
        number: u64,
        its: (u64, u64),
        goes: impl FnOnce(&Path) -> Result<(), NotBinned>,
    ) -> Result<(), No> {
        // Not while a song is opened, or its folder gets another name.
        let _places = lock(&self.places);
        // It can just have been closed, and have its own name by now. It's still the same folder.
        let at = self.numbered(number)?;
        // The open one can have been moved since. Its path comes first: one that's elsewhere can be on a disk that hangs.
        let open = self.open_at();
        if open.starts_with(&at) && is_inside(&open, its) {
            return Err(has_another(&at, &open));
        }
        is_closed(&at, Then::Bin)?;
        let went = saving::take_away(&at, || {
            // Nobody can open it from here on. Once more, right before it goes: what's there is the song that was asked for, and no
            // link leads to it.
            is_as_it_was(&at)?;
            if which(&at) != Some(its) {
                return Err(gone(&folder_name(&at)));
            }
            if let Some(other) = song_right_inside(&at).map_err(|e| failed(&at, &reason(&e)))? {
                return Err(has_another(&at, &other));
            }
            goes(&at).map_err(|not| not_binned(&at, not))
        });
        went.map_err(|e| not_taken(&at, &e))??;
        if let Some((place, _)) = self.known.song(number) {
            self.known.binned(place, &at);
        }
        self.known.save();
        // Its name is free again.
        self.looks_beside_the_open();
        Ok(())
    }

    /// Has `shows` show the song with this number in Finder: [`system::show_in_finder`], or what stands in for it in a test. The open one
    /// too. Nothing is opened or changed, and what's damaged or only online is shown as well.
    pub(crate) fn shows(
        &self,
        number: u64,
        shows: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), No> {
        let (at, name) = match self.numbered(number) {
            Err(No::IsOpen(name)) => (self.open_at(), name),
            at => {
                let at = at?;
                let name = folder_name(&at);
                (at, name)
            }
        };
        is_as_it_was(&at)?;
        if !fs::symlink_metadata(&at).is_ok_and(|its| its.is_dir()) {
            return Err(gone(&name));
        }
        // Somebody has moved the open one, and what's there now is another.
        let open = self.known.song(number);
        let open = open.and_then(|(place, _)| self.known.place(place));
        if open.is_some_and(|place| !place.is_here()) {
            return Err(gone(&name));
        }
        shows(&at).map_err(|why| {
            No::Cant(Cant {
                why: super::without_path(&why, &at),
                said: Some(format!("Finder couldn't show “{name}”.")),
                because: Some(Because::Failed),
            })
        })
    }
}

fn gone(name: &str) -> No {
    No::Cant(not_there(name))
}

/// Whether the song at `at` is there, and somewhere in the folder with these numbers. That can be written in another way in its path,
/// such as in other capitals. If it's that folder itself, another song took its place.
fn is_inside(at: &Path, folder: (u64, u64)) -> bool {
    let mut above = at.ancestors().skip(1);
    which(at).is_some() && above.any(|one| which(one) == Some(folder))
}

/// A song in this folder, open or not. One that's deeper inside isn't looked for, a link isn't one, and what begins with a dot isn't
/// one yet.
fn song_right_inside(at: &Path) -> io::Result<Option<PathBuf>> {
    for file in fs::read_dir(at)? {
        let file = file?;
        let is_hidden = file.file_name().as_encoded_bytes().starts_with(b".");
        if !is_hidden && file.file_type()?.is_dir() && saving::is_song(&file.path()) {
            return Ok(Some(file.path()));
        }
    }
    Ok(None)
}

fn has_another(at: &Path, other: &Path) -> No {
    let (name, other) = (folder_name(at), folder_name(other));
    let said = format!(
        "“{name}” can't go in the Bin, because “{other}” is inside it. In Finder, right-click “{name}”, choose Show Package Contents, and move “{other}” out first."
    );
    No::Cant(Cant::because(Because::Failed, &said))
}

/// Its lock couldn't be had, so it was never asked to go.
fn not_taken(at: &Path, e: &io::Error) -> No {
    match e.kind() {
        ErrorKind::ResourceBusy => cant(at, saving::Because::InUse, Then::Bin),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => not_allowed(at, &reason(e)),
        _ if is_nowhere(e) => gone(&folder_name(at)),
        _ => failed(at, &reason(e)),
    }
}

fn not_binned(at: &Path, not: NotBinned) -> No {
    match not {
        NotBinned::NoBin => {
            let name = folder_name(at);
            let said = format!(
                "“{name}” can't be moved to the Bin, because its disk has none. It's still where it was."
            );
            No::Cant(Cant::because(Because::Failed, &said))
        }
        NotBinned::NotAllowed => not_allowed(at, "the Mac doesn't allow it"),
        NotBinned::Failed(why) => failed(at, &why),
    }
}

fn not_allowed(at: &Path, why: &str) -> No {
    let name = folder_name(at);
    let said = format!(
        "The Mac doesn't let dawai move “{name}” to the Bin. Look in Finder, under Get Info, whether it's locked. If it isn't, look in System Settings under Privacy & Security, and at who may change the folder that it's in."
    );
    No::Cant(Cant {
        why: why.into(),
        said: Some(said),
        because: Some(Because::NotAllowed),
    })
}

fn failed(at: &Path, why: &str) -> No {
    let name = folder_name(at);
    let said = format!("“{name}” couldn't be moved to the Bin. It's still where it was.");
    No::Cant(Cant {
        why: why.into(),
        said: Some(said),
        because: Some(Because::Failed),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder;
    use crate::known::Known;
    use crate::library::tests::Place;
    use crate::shelf::Shelf;
    use crate::songs::ENDS;
    use song::Song;
    use std::os::unix::fs::symlink;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    /// Rain is open, and Hail and Snow are closed.
    struct Try {
        place: Place,
        shelf: Shelf,
        _open: saving::Opened,
    }

    impl Try {
        fn new() -> Try {
            let place = Place::new();
            let makes = |name: &str| {
                let at = place.sounds().join(format!("{name}.{ENDS}"));
                saving::make_from(&at, Song::new(translator::nodes())).unwrap()
            };
            let open = makes("Rain");
            for name in ["Hail", "Snow"] {
                let closed = makes(name);
                closed.saver.close(&closed.song).unwrap();
            }
            let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
            let shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
            Try {
                place,
                shelf,
                _open: open,
            }
        }

        fn at(&self, name: &str) -> PathBuf {
            self.place.sounds().join(format!("{name}.{ENDS}"))
        }

        fn there(&self) -> There {
            self.shelf.there("Rain")
        }

        fn known(&self) -> Arc<Known> {
            self.shelf.known()
        }

        fn number(&self, name: &str) -> u64 {
            self.known().numbers([self.at(name)])[0]
        }
    }

    fn never(_: &Path) -> Result<(), NotBinned> {
        panic!("it mustn't go")
    }

    fn because(no: Result<(), No>) -> Because {
        no.unwrap_err().because().unwrap()
    }

    #[test]
    fn a_closed_song_goes_whole_and_is_simply_there_again_once_its_put_back() {
        let its = Try::new();
        let (snow, at) = (its.number("Snow"), its.at("Snow"));
        its.known().opens(&*at, None);
        its.there().looks_beside_the_open();
        assert!(its.shelf.taken().contains(&"Snow".into()));
        let binned = its.place.sounds().join("binned");
        let history = fs::read(at.join("history.jsonl")).unwrap();
        let went = its.there().bins(snow, |from| {
            assert_eq!(from, at);
            assert!(saving::is_in_use(from), "somebody could open it now");
            fs::rename(from, &binned).unwrap();
            Ok(())
        });
        assert!(went.is_ok());
        assert_eq!(fs::read(binned.join("history.jsonl")).unwrap(), history);
        assert!(!saving::is_in_use(&binned));
        assert_eq!(because(its.there().bins(snow, never)), Because::NotThere);
        assert!(its.known().names(&[snow]).is_empty());
        let (newest, _) = its.there().recent();
        assert!(newest.iter().all(|song| song.number != snow));
        assert!(!its.shelf.taken().contains(&"Snow".into()));

        fs::rename(&binned, &at).unwrap();
        let again = its.number("Snow");
        assert_eq!(its.known().names(&[again]), [(again, "Snow".into())]);
        assert!(its.there().opens_number(again, None, None).is_ok());
    }

    /// As right after another one was opened.
    #[test]
    fn a_song_thats_still_being_closed_is_waited_for() {
        let its = Try::new();
        let (snow, at) = (its.number("Snow"), its.at("Snow"));
        let closes = || {
            let open = saving::open(&at, translator::nodes()).unwrap();
            its.known().closes(snow as usize - 1, "Snow");
            let known = its.known();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(100));
                open.saver.close(&open.song).unwrap();
                known.closed(snow as usize - 1, None);
            })
        };
        let closing = closes();
        let went = its.there().renames(snow, "Mist");
        assert!(went.is_ok(), "{}", went.unwrap_err().for_a_person());
        closing.join().unwrap();
        its.there().renames(snow, "Snow").map_err(drop).unwrap();

        let closing = closes();
        let went = its.there().bins(snow, |from| {
            fs::rename(from, its.at("binned")).unwrap();
            Ok(())
        });
        assert!(went.is_ok(), "{}", went.unwrap_err().for_a_person());
        closing.join().unwrap();
    }

    #[test]
    fn a_song_that_cant_go_is_where_it_was_and_says_why() {
        let its = Try::new();
        let snow = its.number("Snow");
        for (not, why, says) in [
            (NotBinned::NoBin, Because::Failed, "its disk has none"),
            (NotBinned::NotAllowed, Because::NotAllowed, "doesn't let"),
            (NotBinned::Failed("4".into()), Because::Failed, "couldn't"),
        ] {
            let no = its.there().bins(snow, |_| Err(not)).unwrap_err();
            assert_eq!(no.because(), Some(why));
            let said = no.for_a_person();
            assert!(said.contains(says) && !said.contains('/'), "{said}");
            assert!(!saving::is_in_use(&its.at("Snow")));
            assert_eq!(its.known().names(&[snow]), [(snow, "Snow".into())]);
        }
        assert!(its.there().opens_number(snow, None, None).is_ok());
    }

    #[test]
    fn what_isnt_that_closed_song_never_goes() {
        let its = Try::new();
        let [rain, hail, snow] = ["Rain", "Hail", "Snow"].map(|name| its.number(name));
        let there = its.there();
        let no = there.bins(rain, never);
        assert!(matches!(no, Err(No::IsOpen(name)) if name == "Rain"));
        // Another dawai has it.
        let other = saving::open(&its.at("Snow"), translator::nodes()).unwrap();
        assert_eq!(because(there.bins(snow, never)), Because::InUse);
        other.saver.close(&other.song).unwrap();
        // Another song came in its place after it was asked for.
        let first = which(&its.at("Hail")).unwrap();
        let no = there.bins_it(snow, first, never);
        assert_eq!(because(no), Because::NotThere);
        // A link did, to a song that's fine.
        fs::rename(its.at("Snow"), its.at("Away")).unwrap();
        symlink(its.at("Away"), its.at("Snow")).unwrap();
        let first = which(&its.at("Snow")).unwrap();
        for no in [there.bins(snow, never), there.bins_it(snow, first, never)] {
            assert_eq!(because(no), Because::NotThere);
        }
        // It's there already.
        let bin = its.place.sounds().join(".Trash");
        fs::create_dir(&bin).unwrap();
        let binned = bin.join("Hail.dawai");
        fs::rename(its.at("Hail"), &binned).unwrap();
        assert_eq!(because(there.bins(hail, never)), Because::NotThere);
        let hail = its.known().numbers([binned])[0];
        let said = there.bins(hail, never).unwrap_err().for_a_person();
        assert_eq!(said, "“Hail” is in the Bin already.");
    }

    #[test]
    fn a_song_with_another_in_its_folder_stays_where_it_is() {
        let mut its = Try::new();
        its.shelf.keeps_up(Arc::default());
        let (there, hail, at) = (its.there(), its.number("Hail"), its.at("Hail"));
        let stays = |no: Result<(), No>, name: &str, inside: &Path| {
            let no = no.unwrap_err();
            assert_eq!(no.because(), Some(Because::Failed));
            let said = format!(
                "“Hail” can't go in the Bin, because “{name}” is inside it. In Finder, right-click “Hail”, choose Show Package Contents, and move “{name}” out first."
            );
            assert_eq!(no.for_a_person(), said);
            assert!(saving::is_song(&at) && saving::is_song(inside));
            assert!(!saving::is_in_use(&at));
        };
        // The open one, however deep. Nothing was saved since it was moved, so nobody has heard of that yet.
        for folder in ["samples/Old", ""] {
            let inside = at.join(folder).join("Rain.dawai");
            fs::create_dir_all(inside.parent().unwrap()).unwrap();
            fs::rename(its.at("Rain"), &inside).unwrap();
            assert_ne!(there.open_at(), inside);
            stays(there.bins(hail, never), "Rain", &inside);
            // It can also be moved after that was looked at.
            assert_eq!(there.open_at(), inside);
            stays(
                there.bins_it(hail, which(&at).unwrap(), never),
                "Rain",
                &inside,
            );
            fs::rename(&inside, its.at("Rain")).unwrap();
        }
        // A closed one.
        let inside = at.join("Snow.dawai");
        fs::rename(its.at("Snow"), &inside).unwrap();
        stays(there.bins(hail, never), "Snow", &inside);
        fs::rename(&inside, its.at("Snow")).unwrap();
        // Only a link to one, and one that isn't finished.
        symlink(its.at("Snow"), &inside).unwrap();
        fs::create_dir(at.join(".Mist")).unwrap();
        fs::copy(at.join("song.jsonl"), at.join(".Mist/song.jsonl")).unwrap();
        let went = there.bins(hail, |from| {
            fs::rename(from, its.at("binned")).unwrap();
            Ok(())
        });
        assert!(went.is_ok());
        assert!(!at.exists() && saving::is_song(&its.at("Snow")));
        // The open one is in the Bin itself, and a closed one is where it was.
        let snow = its.number("Snow");
        let bin = its.place.sounds().join(".Trash");
        fs::create_dir(&bin).unwrap();
        fs::rename(its.at("Rain"), bin.join("Rain.dawai")).unwrap();
        fs::rename(its.at("Snow"), its.at("Rain")).unwrap();
        its.known().moved(&its.at("Snow"), &its.at("Rain"));
        assert!(there.bins(snow, |_| Ok(())).is_ok());
    }

    #[test]
    fn a_song_is_shown_where_it_is_and_never_through_a_link() {
        let its = Try::new();
        let there = its.there();
        // The open one too, and one that's damaged.
        fs::remove_file(its.at("Hail").join("song.jsonl")).unwrap();
        for name in ["Rain", "Hail", "Snow"] {
            let mut shown = None;
            let went = there.shows(its.number(name), |at| {
                shown = Some(at.to_path_buf());
                Ok(())
            });
            assert!(went.is_ok());
            assert_eq!(shown, Some(its.at(name)));
        }
        let never = |_: &Path| -> Result<(), String> { panic!("it mustn't be shown") };
        for name in ["Rain", "Snow"] {
            let number = its.number(name);
            fs::rename(its.at(name), its.at("Away")).unwrap();
            assert_eq!(because(there.shows(number, never)), Because::NotThere);
            symlink(its.at("Away"), its.at(name)).unwrap();
            assert_eq!(because(there.shows(number, never)), Because::NotThere);
            fs::remove_file(its.at(name)).unwrap();
            fs::rename(its.at("Away"), its.at(name)).unwrap();
        }
        let why = |at: &Path| Err(format!("no {}", at.display()));
        let no = there.shows(its.number("Snow"), why).unwrap_err();
        assert_eq!(no.for_a_person(), "Finder couldn't show “Snow”.");
        let No::Cant(cant) = no else { panic!() };
        assert!(!cant.why.contains('/'), "{}", cant.why);
    }
}

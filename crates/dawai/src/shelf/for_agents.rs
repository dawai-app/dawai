//! The songs for an agent: besides those in the songs folder also the ones in other folders, by what each folder is called. It
//! opens, makes, copies and renames them by the window's own ways.
//!
//! - **Only what dawai or a person has read already:** the songs folder and the open song's folder, which dawai looks in itself, and
//!   those under Folders in the browser that a person had read. So the Mac never asks anything because of an agent.
//! - **A song is made** beside the open one, in the songs folder, or in one of the others that has a song right in it. People added
//!   the rest for their sounds.
//! - **No path** gets into what's given here. See `listed` in `known.rs`.
use super::{
    NO_FOLDER, SavingAs, There, cant_keep_in, is_gone, last_part, lock, looks_beside, songs_in,
};
use crate::browser::{Browser, InFolders};
use crate::for_a_person::say;
use crate::known::KeepsIn;
use crate::open_song::saves_as;
use crate::owner::Back;
use crate::picked;
use crate::songs::ENDS;
use link::CantPick;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tools::{
    FolderIs, Listed, Missing, No, Other, Refusal, Songs, as_listed, check_new_name, is_same,
};

/// How long a folder's disk may take before the list goes on without it. One that was asleep is awake by then.
const WAITS: Duration = Duration::from_secs(4);

/// How often it looks again when a song got another name while it looked.
const MOST_LOOKS: usize = 3;

/// How often it looks whether a song is saved under its other name, and whether the agent still waits for that.
const LOOKS_ON: Duration = Duration::from_millis(20);

/// The folder for exports, in the songs folder. There are never songs in it.
const EXPORTS: &str = "Exports";

/// The folders that are being looked in, and since when. One whose disk hangs isn't asked again before it has answered, so no
/// more threads are left waiting for it.
static LOOKS: Mutex<BTreeMap<PathBuf, Instant>> = Mutex::new(BTreeMap::new());

pub(crate) struct ForAgents {
    there: There,
    browser: Option<Arc<Browser>>,
    /// What the agent is called.
    name: String,
    /// The way to the song's thread, and which song this is about, of those since dawai started.
    back: (Back, u64),
}

/// What's right in a folder.
struct Inside {
    songs: Vec<PathBuf>,
    /// Whether it has ordinary folders, which can have songs too.
    has_folders: bool,
}

/// What dawai looked in itself.
type Looked = HashMap<PathBuf, Result<Inside, FolderIs>>;

/// A folder that an agent may put a song in.
struct Goes {
    folder: KeepsIn,
    /// A person added it, perhaps only for its sounds.
    is_added: bool,
}

impl Goes {
    fn called(&self) -> String {
        as_listed(&last_part(self.folder.path()))
    }

    /// What a song in it is called in the list.
    fn calls(&self, song: &str) -> String {
        match &self.folder {
            KeepsIn::Songs(_) => song.into(),
            KeepsIn::Chosen(_) => format!("{}/{song}", self.called()),
        }
    }
}

/// `Album/Rain` is Rain in Album.
fn apart(name: &str) -> (Option<&str>, &str) {
    match name.rsplit_once('/') {
        Some((folder, song)) => (Some(folder), song),
        None => (None, name),
    }
}

impl ForAgents {
    pub(crate) fn new(
        there: There,
        browser: Option<Arc<Browser>>,
        name: &str,
        back: (Back, u64),
    ) -> ForAgents {
        ForAgents {
            there,
            browser,
            name: name.into(),
            back,
        }
    }

    fn in_folders(&self) -> InFolders {
        let browser = self.browser.as_ref();
        browser.map_or_else(InFolders::default, |browser| browser.songs_for_agents())
    }

    /// Looks in the songs folder and in the open song's.
    fn looks(&self) -> Looked {
        let open = self.there.open_at();
        let songs = self.there.songs.as_deref();
        let mut folders: Vec<PathBuf> = self.there.songs.iter().cloned().collect();
        folders.extend(open.parent().map(PathBuf::from));
        folders.dedup();
        let asked: Vec<_> = folders
            .into_iter()
            .map(|folder| {
                let is_beside = open.parent() == Some(&*folder);
                let then = (is_beside && self.there.follows.is_some()).then(|| {
                    let (taken, number) = (self.there.taken.clone(), self.there.open);
                    let open = open.clone();
                    move || looks_beside(&taken, number, &open)
                });
                // The songs folder is made with the first song in it.
                let may_be_gone = songs == Some(&*folder);
                let told = looks_in(&folder, may_be_gone, move || {
                    if let Some(looks) = then {
                        looks();
                    }
                });
                (folder, told)
            })
            .collect();
        let until = Instant::now() + WAITS;
        let each = asked.into_iter().map(|(folder, told)| {
            let left = until.saturating_duration_since(Instant::now());
            let told = told.and_then(|told| told.recv_timeout(left).ok());
            (folder, told.unwrap_or(Err(FolderIs::NotAnswering)))
        });
        each.collect()
    }

    /// The same, and no song got another name meanwhile: it would be there by both, or by none.
    fn looks_well(&self) -> Looked {
        // Whoever moves a song has this locked, until the move is known too.
        let moves = || {
            let _places = lock(&self.there.places);
            self.there.known.moves()
        };
        let mut before = moves();
        for _ in 1..MOST_LOOKS {
            let looked = self.looks();
            let after = moves();
            if after == before {
                return looked;
            }
            before = after;
        }
        self.looks()
    }

    fn finds(&self) -> (Vec<Listed>, Vec<Missing>) {
        let There {
            known, open, name, ..
        } = &self.there;
        let songs = self.there.songs.as_deref();
        let looked = self.looks_well();
        let was_looked_in = |at: &Path| {
            let folder = at.parent().and_then(|folder| looked.get(folder));
            folder.is_some_and(Result::is_ok)
        };

        let mut found = vec![];
        for (folder, inside) in &looked {
            let Ok(inside) = inside else { continue };
            // In the songs folder a link to a song elsewhere counts. Anywhere else it leads to what nobody picked.
            let is_ours = songs == Some(&**folder);
            let its = inside.songs.iter();
            let its = its.filter(|at| is_ours || at.parent() == Some(&**folder));
            found.extend(known.numbers(its.cloned()));
        }
        let added = self.in_folders();
        for number in &added.songs {
            // What was read earlier can be gone by now.
            let is_old = known
                .song(*number)
                .is_none_or(|(_, one)| was_looked_in(&one.at()));
            if !is_old {
                found.push(*number);
            }
        }
        // One that somebody has renamed in Finder is there by its new name. If it can't be told, it stays, and opening it says so.
        for (place, one) in known.were_open() {
            if place == *open || !was_looked_in(&one.at()) || !is_gone(&one.at()) {
                found.push(place as u64 + 1);
            }
        }
        let mut seen = HashSet::new();
        found.retain(|number| seen.insert(*number));
        let mut all = known.listed(&found, *open, name);
        all.sort_by_cached_key(|one| (one.name.to_lowercase(), one.name.clone()));

        let mut missing = vec![];
        for (folder, inside) in &looked {
            if let Err(is) = inside {
                let folder = last_part(folder);
                missing.push(Missing {
                    folder,
                    is: *is,
                    is_looked_in: true,
                });
            }
        }
        for (folder, is) in added.folders {
            let is_missing = match (is, looked.get(folder.path())) {
                (FolderIs::Read, _) | (_, Some(Err(_))) => false,
                // What's right in it is listed.
                (_, Some(Ok(inside))) => inside.has_folders,
                (_, None) => true,
            };
            if is_missing {
                let folder = folder.name().into();
                missing.push(Missing {
                    folder,
                    is,
                    is_looked_in: false,
                });
            }
        }
        (all, missing)
    }

    /// The folders that a song may go in, each once. No disk is asked.
    fn all_places(&self) -> Result<Vec<Goes>, No> {
        let known = &self.there.known;
        let songs = self.there.songs.clone();
        let songs = songs.ok_or_else(|| No::Cant(NO_FOLDER.to_string().into()))?;
        let beside = known.beside(&self.there.open_at()).ok_or_else(|| {
            let why = "dawai can't tell which folder the open song is in";
            No::Cant(why.to_string().into())
        })?;
        let ours = [beside, KeepsIn::Songs(songs)].into_iter();
        let ours = ours.map(|folder| Goes {
            folder,
            is_added: false,
        });
        let mut all: Vec<Goes> = ours.collect();
        let added = self.in_folders().with_songs.into_iter();
        all.extend(added.map(|folder| Goes {
            folder: KeepsIn::Chosen(Arc::new(folder)),
            is_added: true,
        }));
        let mut seen = HashSet::new();
        all.retain(|one| seen.insert(one.folder.path().to_path_buf()));
        Ok(all)
    }

    /// Has the open song found, if somebody has just moved it and nothing was saved since. Refused if it's nowhere, and a Bin is
    /// nowhere, or if its disk doesn't answer in time. `folder`: the one it was in.
    fn finds_open(&self, folder: &Path) -> Result<(), No> {
        let Some(open) = self.there.known.place(self.there.open) else {
            return Ok(());
        };
        let told = asks_a_disk(folder, move || open.finds());
        let went = match told.and_then(|told| told.recv_timeout(WAITS).ok()) {
            // It can't be saved there at all, so nobody could find it.
            Some(Err(e)) if e.kind() == ErrorKind::PermissionDenied => return Ok(()),
            Some(went) => went.map(drop).map_err(|e| e.to_string()),
            None => Err("the disk that the open song is on isn't answering".into()),
        };
        went.map_err(|why| No::Cant(why.into()))
    }

    /// The one that's called this, or the open song's.
    fn place_for(&self, folder: Option<&str>) -> Result<Goes, No> {
        // Beside the open one is where that is now. If it's nowhere, there's no such place, and the song goes in no other either.
        let open = self.there.open_at();
        let beside = open.parent().map(|folder| as_listed(&last_part(folder)));
        if folder.is_none_or(|asked| beside.is_some_and(|beside| is_same(&beside, asked))) {
            self.finds_open(open.parent().unwrap_or(&open))?;
        }
        let mut all = self.all_places()?;
        let Some(asked) = folder else {
            return Ok(all.swap_remove(0));
        };
        let mut names: Vec<String> = all.iter().map(Goes::called).collect();
        let fits = |exactly: bool| {
            let fits = names.iter().enumerate();
            let fits = fits.filter(|(_, name)| match exactly {
                true => *name == asked,
                false => is_same(name, asked),
            });
            fits.map(|(nth, _)| nth).collect::<Vec<usize>>()
        };
        let mut which = fits(true);
        if which.is_empty() {
            which = fits(false);
        }
        if let [one] = which[..] {
            return Ok(all.swap_remove(one));
        }
        let leave_out = "Without a folder in its name the song goes beside the one that's open";
        if !which.is_empty() {
            return Err(No::Theirs(Refusal::new(
                format!("More than one folder with songs is called {asked:?}"),
                format!("{leave_out}. In the others only the person can make one"),
            )));
        }
        let added = self.in_folders().folders.into_iter();
        let not_read = added
            .filter(|(folder, is)| {
                *is != FolderIs::Read && is_same(&as_listed(folder.name()), asked)
            })
            .count();
        names.sort();
        names.dedup();
        let more = names.len().saturating_sub(MOST_NAMED);
        names.truncate(MOST_NAMED);
        let names: Vec<String> = names.iter().map(|name| format!("{name:?}")).collect();
        let mut may = names.join(", ");
        if more > 0 {
            may += &format!(" and {more} more");
        }
        let wrong = match not_read {
            0 => format!("dawai knows no folder called {asked:?} that has a song right in it"),
            _ => format!(
                "{asked:?} isn't read, and only the person can have it read: under Folders in the browser of dawai's window"
            ),
        };
        Err(No::Theirs(Refusal::new(
            wrong,
            format!("A new song can go in {may}. {leave_out}"),
        )))
    }

    /// Where that is, if a song may go there now. Its disk is asked each time, as in the window: everything can have changed.
    fn looks_at(&self, goes: &Goes) -> Result<PathBuf, No> {
        let chosen = match &goes.folder {
            KeepsIn::Songs(songs) => return Ok(songs.clone()),
            KeepsIn::Chosen(chosen) => chosen,
        };
        let real = chosen.may_be_written();
        let real = real.map_err(|no| No::Cant(cant_keep_in(chosen.name(), no)))?;
        if goes.is_added && self.there.known.is_dawais_own(&real) {
            let own = picked::Cant::May(CantPick::DawaisOwn);
            return Err(No::Cant(cant_keep_in(chosen.name(), own)));
        }
        if goes.is_added && songs_in(&real).is_ok_and(|songs| songs.is_empty()) {
            return Err(No::Theirs(Refusal::new(
                format!("There's no song in {:?} any more", goes.called()),
                "Without a folder in its name the song goes beside the one that's open",
            )));
        }
        Ok(real)
    }
}

/// How many folders a refusal names.
const MOST_NAMED: usize = 10;

impl Songs for ForAgents {
    fn all(&self) -> Result<Vec<Listed>, String> {
        Ok(self.finds().0)
    }

    fn all_and_missing(&self) -> Result<(Vec<Listed>, Vec<Missing>), String> {
        Ok(self.finds())
    }

    fn opens(&self, at: &Path) -> Result<Other, No> {
        let numbers = self.there.known.numbers([at.to_path_buf()]);
        self.there.opens_number(numbers[0], None, None)
    }

    fn may_be_called(&self, name: &str) -> Result<(), No> {
        check_new_name(apart(name).1, [])
    }

    fn may_make(&self, name: &str, _: &[Listed]) -> Result<String, No> {
        let (folder, song) = apart(name);
        let goes = self.place_for(folder)?;
        let real = self.looks_at(&goes)?;
        let names = self.there.names_in(&real).map_err(No::Cant)?;
        let called = goes.calls(song);
        match check_new_name(song, names.iter().map(String::as_str)) {
            Ok(()) => Ok(called),
            Err(No::Taken(_)) => Err(No::Taken(called)),
            Err(no) => Err(no),
        }
    }

    /// The folder that the person used last stays that.
    fn makes(&self, name: &str) -> Result<Other, No> {
        let (folder, song) = apart(name);
        let real = self.looks_at(&self.place_for(folder)?)?;
        let make = || self.there.made(self.there.place(&real, song)?, song);
        make().map_err(No::Cant)
    }

    fn copies(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Other, No> {
        let (folder, song) = apart(name);
        let real = self.looks_at(&self.place_for(folder)?)?;
        let copied = self.there.copies_to(&real, song, goes_on);
        copied.map_err(|why| No::Cant(why.into()))
    }

    /// Here too the folder that the person used last stays that.
    fn saves_as(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Vec<String>, No> {
        let (folder, song) = apart(name);
        let goes = self.place_for(folder)?;
        let real = self.looks_at(&goes)?;
        if let KeepsIn::Songs(songs) = &goes.folder {
            let made = fs::create_dir_all(songs);
            made.map_err(|e| No::Cant(cant_keep_in(&last_part(songs), e.into())))?;
        }
        let to = self.there.place(&real, song);
        let to = to.map_err(|why| No::Cant(why.into()))?;
        let saving = Arc::new(SavingAs::new(song, |_| {}));
        let (back, run) = &self.back;
        let went = thread::scope(|scope| {
            let does = saving.clone();
            let saves = scope.spawn(move || saves_as(back, *run, does, |_, _| Ok((None, to))));
            // Nobody waits for the answer any more once the agent's time is up.
            while !saves.is_finished() {
                if !goes_on() {
                    saving.stops();
                }
                thread::sleep(LOOKS_ON);
            }
            saves.join()
        });
        let went = went.unwrap_or_else(|_| {
            let why = "there was a fault in dawai".to_string();
            Err(No::Cant(why.into()))
        });
        went.map(|went| went.left_out)
    }

    fn renames(&self, one: &Listed, to: &str) -> Result<String, No> {
        let known = &self.there.known;
        let number = known.numbers([one.at.clone()])[0];
        self.there.renames(number, to)?;
        // It can't be in its history, because it isn't open.
        say(&format!(
            "{} renamed the song “{}”, which isn't open, to “{to}”.",
            self.name, one.name
        ));
        let mut now = known.listed(&[number], self.there.open, &self.there.name);
        Ok(now.pop().map_or_else(|| to.into(), |one| one.name))
    }
}

/// Looks in this folder on a thread of its own, and then does the rest there. Nothing if its disk has hung since before.
fn looks_in(
    folder: &Path,
    may_be_gone: bool,
    then: impl FnOnce() + Send + 'static,
) -> Option<Receiver<Result<Inside, FolderIs>>> {
    let at = folder.to_path_buf();
    asks_a_disk(folder, move || {
        let inside = match inside(&at) {
            Err(FolderIs::Gone) if may_be_gone => Ok(Inside {
                songs: vec![],
                has_folders: false,
            }),
            inside => inside,
        };
        then();
        inside
    })
}

/// Does this on a thread of its own, because this folder's disk may hang. Nothing if it has hung since before.
fn asks_a_disk<T: Send + 'static>(
    folder: &Path,
    asks: impl FnOnce() -> T + Send + 'static,
) -> Option<Receiver<T>> {
    let folder = folder.to_path_buf();
    {
        let mut looks = lock(&LOOKS);
        let since = looks.entry(folder.clone()).or_insert_with(Instant::now);
        if since.elapsed() > WAITS {
            return None;
        }
    }
    let (tell, told) = channel();
    let at = folder.clone();
    let thread = thread::Builder::new().name("looks in a folder".into());
    let begun = thread.spawn(move || {
        // So that nothing that's only online is fetched.
        let _ = mac::only_reads();
        let said = asks();
        lock(&LOOKS).remove(&at);
        let _ = tell.send(said);
    });
    if begun.is_err() {
        lock(&LOOKS).remove(&folder);
    }
    Some(told)
}

fn inside(folder: &Path) -> Result<Inside, FolderIs> {
    let files = match fs::read_dir(folder) {
        Ok(files) => files,
        Err(e) if e.kind() == ErrorKind::NotFound => return Err(FolderIs::Gone),
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return Err(FolderIs::NotAllowed),
        Err(_) => return Err(FolderIs::CantBeRead),
    };
    let mut files = files.filter_map(Result::ok);
    let has_folders = files.any(|file| {
        let name = file.file_name();
        let is_song = Path::new(&name).extension() == Some(OsStr::new(ENDS));
        let is_hidden = name.to_string_lossy().starts_with('.');
        let is_folder = file.file_type().is_ok_and(|its| its.is_dir());
        is_folder && !is_song && !is_hidden && name != EXPORTS
    });
    let songs = songs_in(folder).map_err(|_| FolderIs::CantBeRead)?;
    Ok(Inside { songs, has_folders })
}

#[cfg(test)]
mod tests;

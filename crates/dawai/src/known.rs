//! The songs that dawai knows by number, and the folders that songs are kept in.
//!
//! A window never gets a path. It says a number, and only here is where that is. A number is good until dawai stops. The newest
//! songs and the folder used last are also in [`NEWEST`], in dawai's own folder.
//!
//! **Nothing here looks at a song or a folder on a disk,** but for what a person has just picked in the Mac's own dialog. So a list
//! of the newest songs wakes up no disk, and the Mac asks nobody for anything. What's gone is found out by whoever opens it.
use crate::folder::Folder;
use crate::for_a_person::say;
use crate::kept::Kept;
use crate::picked::{ForSongs, is_in, picked_song};
use crate::songs::folder_name;
use link::{CantPick, PickFor, RecentSong};
use serde_json::{Value, json};
use song::saving::Place;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use tools::{KnownAs, Listed, as_listed};

/// The newest songs and the folder used last, in dawai's own folder. [`LAST`](crate::songs::LAST) stays beside it: it says which
/// song is opened at the start, also to a dawai from before this.
pub(crate) const NEWEST: &str = "newest-songs.json";

/// How many songs are in the list.
const MOST: usize = 10;

/// The number of the songs folder, if dawai has one. Those that were picked come after it.
const SONGS_FOLDER: u64 = 1;

/// Every song that has been open, was picked or was found in a folder since dawai started, and the newest from before, each once.
/// It's only locked for a moment, never while a disk is asked: the song's thread needs it too.
pub struct Known {
    /// The person's home folder. Without it nothing is taken or kept, because nobody could tell what's in it.
    home: Option<PathBuf>,
    /// The person's folder of songs, if dawai was given one.
    songs: Option<PathBuf>,
    /// Where dawai keeps its own files.
    own: PathBuf,
    all: Mutex<All>,
    /// None if nothing is kept. Whoever writes has it.
    kept: Mutex<Option<Kept>>,
    /// Whoever lists songs in folders.
    hears: OnceLock<Hears>,
}

type Hears = Box<dyn Fn(News) + Send + Sync>;

/// What becomes of songs on the disk, by dawai itself. It's told with nothing locked, and never on the song's thread.
pub(crate) enum News<'a> {
    /// A new one is here.
    Made(&'a Path),
    /// One that was here has another name now.
    Moved(&'a Path),
    /// One that was closed can have another name now.
    Closed,
    /// One that was here is in the Bin.
    Binned(&'a Path),
}

#[derive(Default)]
struct All {
    /// A song's number is its place in here and one more. None is ever taken out.
    songs: Vec<One>,
    /// The places in `songs` by where they are, but for those that are gone. The open one is here too, by what its [`Place`] said
    /// last: see [`Known::has_moved`].
    places: HashMap<PathBuf, usize>,
    /// Places in `songs`, the newest first.
    newest: Vec<usize>,
    /// Goes up whenever the folder of a song gets another name.
    moves: u64,
    /// Those that were picked.
    folders: Vec<Arc<ForSongs>>,
    /// The one of those that a person last made a song in. None if that's the songs folder.
    last: Option<usize>,
}

/// A song, as far as it's known without the disk.
#[derive(Clone, Debug)]
pub(crate) struct One {
    at: At,
    /// What it calls itself, while it's being closed. Its folder may not have that name yet.
    closing_as: Option<String>,
    /// Whether it has been open since dawai started. Agents only hear of those, and of what's in the songs folder.
    was_open: bool,
    /// Another song is where this one was, or it's in the Bin. Never the open one: that has its [`Place`], and may be found somewhere else yet.
    pub is_gone: bool,
}

/// Where a song is.
#[derive(Clone, Debug)]
pub(crate) enum At {
    Closed(PathBuf),
    /// Until it's closed only what saves it knows.
    Open(Place),
}

impl From<&Path> for At {
    fn from(at: &Path) -> At {
        At::Closed(at.into())
    }
}

/// What the song at a place can be, for whoever asks.
#[derive(Clone, Copy)]
enum May {
    /// It was only seen there.
    BeOpen,
    /// dawai gave its folder another name. It never does that with the open one.
    BeClosing,
    /// dawai has just opened it.
    OnlyBeClosed,
}

/// A folder that a new song can go in.
pub(crate) enum KeepsIn {
    /// It's made if it isn't there.
    Songs(PathBuf),
    /// One that the person chose. It's never made.
    Chosen(Arc<ForSongs>),
}

impl KeepsIn {
    /// Where it was when it was picked. It's only for dawai itself.
    pub(crate) fn path(&self) -> &Path {
        match self {
            KeepsIn::Songs(songs) => songs,
            KeepsIn::Chosen(folder) => folder.path(),
        }
    }
}

impl One {
    pub fn at(&self) -> PathBuf {
        match &self.at {
            At::Closed(at) => at.clone(),
            At::Open(place) => place.at(),
        }
    }

    /// `is`: what it calls itself, if it's open.
    fn name(&self, is: Option<&str>) -> String {
        let name = is.or(self.closing_as.as_deref());
        let name = name.filter(|name| !name.trim().is_empty());
        name.map_or_else(|| folder_name(&self.at()), String::from)
    }

    /// What the folder is called that it's in.
    fn lies_in(&self) -> String {
        let at = self.at();
        let folder = at.parent().and_then(Path::file_name);
        folder.unwrap_or_default().to_string_lossy().into()
    }
}

impl Known {
    /// `songs`: the person's folder of songs, if dawai was given one. If what was kept can't be read, it begins with nothing and
    /// says so in the log.
    pub(crate) fn kept(songs: Option<PathBuf>, own: &Folder) -> Known {
        let home = std::env::home_dir();
        let (all, kept) = match &home {
            Some(home) => read(own.keeps(NEWEST), home),
            // What's in the file stays as it is.
            None => (All::default(), None),
        };
        Known {
            home,
            songs,
            own: own.path().into(),
            all: Mutex::new(all),
            kept: Mutex::new(kept),
            hears: OnceLock::new(),
        }
    }

    /// Only the first counts.
    pub(crate) fn tells(&self, hears: Hears) {
        let _ = self.hears.set(hears);
    }

    fn says(&self, news: News) {
        if let Some(hears) = self.hears.get() {
            hears(news);
        }
    }

    /// The person's folder of songs, if dawai was given one.
    pub(crate) fn songs_folder(&self) -> Option<&Path> {
        self.songs.as_deref()
    }

    /// The numbers of songs that were found here.
    pub(crate) fn numbers(&self, found: impl IntoIterator<Item = PathBuf>) -> Vec<u64> {
        let mut all = self.all();
        found
            .into_iter()
            .map(|at| number(all.has(at, May::BeOpen)))
            .collect()
    }

    /// What these songs are called by their folders, each with its number. Those in the Bin, and those that another song has taken the
    /// place of, are left out.
    pub(crate) fn names(&self, songs: &[u64]) -> Vec<(u64, String)> {
        let all = self.all();
        let each = songs.iter().filter_map(|number| {
            let place = usize::try_from(number.checked_sub(1)?).ok()?;
            let one = all.songs.get(place).filter(|one| !one.is_gone)?;
            Some((*number, one.name(None)))
        });
        each.collect()
    }

    /// Whether there's a song that's known to be here.
    pub(crate) fn has(&self, at: &Path) -> bool {
        self.all().song_at(at, May::BeOpen).is_some()
    }

    /// dawai has made a song here.
    pub(crate) fn made(&self, at: &Path) {
        self.says(News::Made(at));
    }

    fn all(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What a person picked in the Mac's own dialog: a folder to keep songs in, or a song to open. Gives its number, and what it's
    /// called. It looks at its disk, as long as that takes, before anything is locked.
    pub fn takes(&self, what: PickFor, asked: &Path) -> Result<(u64, String), CantPick> {
        let home = self.home.as_deref().ok_or(CantPick::NotThere)?;
        match what {
            PickFor::Song => {
                let at = picked_song(asked, home)?;
                let name = folder_name(&at);
                Ok((number(self.all().has(at, May::BeOpen)), name))
            }
            PickFor::SaveIn => {
                let folder = ForSongs::picked(asked, home)?;
                let name = folder.name().to_string();
                if self.songs.as_deref() == Some(folder.path()) {
                    return Ok((SONGS_FOLDER, name));
                }
                if self.is_dawais_own(folder.path()) {
                    return Err(CantPick::DawaisOwn);
                }
                let place = self.all().has_folder(Arc::new(folder));
                Ok((folder_number(place), name))
            }
            PickFor::Browse | PickFor::Exports => Err(CantPick::NotThere),
        }
    }

    /// The folder with this number.
    pub(crate) fn folder(&self, number: u64) -> Option<KeepsIn> {
        if number == SONGS_FOLDER {
            return self.songs.clone().map(KeepsIn::Songs);
        }
        let place = number.checked_sub(SONGS_FOLDER + 1)?;
        let place = usize::try_from(place).ok()?;
        self.all().folders.get(place).cloned().map(KeepsIn::Chosen)
    }

    /// The one that a person last made a song in.
    pub(crate) fn last_folder(&self) -> Option<KeepsIn> {
        let all = self.all();
        let chosen = all.last.and_then(|last| all.folders.get(last).cloned());
        let songs = || self.songs.clone().map(KeepsIn::Songs);
        chosen.map(KeepsIn::Chosen).or_else(songs)
    }

    /// A person has made a song in this one.
    pub(crate) fn keeps_in(&self, folder: &KeepsIn) {
        {
            let mut all = self.all();
            all.last = match folder {
                KeepsIn::Songs(_) => None,
                KeepsIn::Chosen(one) => Some(all.has_folder(one.clone())),
            };
        }
        self.save();
    }

    /// The newest songs, and the folder used last with its number. `open`: the place of the open one, and what it calls itself.
    pub(crate) fn recent(
        &self,
        open: usize,
        name: &str,
    ) -> (Vec<RecentSong>, Option<(u64, String)>) {
        let all = self.all();
        let songs = all.newest.iter().map(|place| {
            let one = &all.songs[*place];
            RecentSong {
                number: number(*place),
                name: one.name((*place == open).then_some(name)),
                lies_in: one.lies_in(),
            }
        });
        let chosen = all.last.and_then(|last| {
            let folder = all.folders.get(last)?;
            Some((folder_number(last), folder.name().to_string()))
        });
        let folder = chosen.or_else(|| {
            let songs = self.songs.as_ref()?;
            Some((SONGS_FOLDER, songs.file_name()?.to_string_lossy().into()))
        });
        (songs.collect(), folder)
    }

    /// The song with this number, and its place.
    pub(crate) fn song(&self, number: u64) -> Option<(usize, One)> {
        let place = usize::try_from(number.checked_sub(1)?).ok()?;
        let one = self.all().songs.get(place).cloned();
        one.map(|one| (place, one))
    }

    pub(crate) fn at(&self, place: usize) -> PathBuf {
        self.all().songs[place].at()
    }

    /// Where this song is, for as long as it's open.
    pub(crate) fn place(&self, place: usize) -> Option<Place> {
        match &self.all().songs[place].at {
            At::Open(place) => Some(place.clone()),
            At::Closed(_) => None,
        }
    }

    /// Somebody has moved the folder of the open song, this one, and its [`Place`] has the new one. `places` would know nothing of it.
    pub(crate) fn has_moved(&self, place: usize, from: &Path, to: &Path) {
        self.all().goes(place, from, to);
        self.says(News::Moved(from));
    }

    /// After a "Save as" the open song, this one, is another one in another folder, where its [`Place`] is now. This one is at `before`, still
    /// open until it's closed. Gives the new one's place.
    pub(crate) fn goes_over(&self, open: usize, before: &Place) -> Option<usize> {
        let now = {
            let here = &mut self.all().songs[open].at;
            match std::mem::replace(here, At::Open(before.clone())) {
                At::Open(now) => now,
                closed => {
                    *here = closed;
                    return None;
                }
            }
        };
        Some(self.opens(At::Open(now), None))
    }

    /// What the folder is called that this song is in.
    pub(crate) fn lies_in(&self, place: usize) -> String {
        self.all().songs[place].lies_in()
    }

    /// Those that have been open since dawai started, each with its place.
    pub(crate) fn were_open(&self) -> Vec<(usize, One)> {
        let all = self.all();
        let each = all.songs.iter().cloned().enumerate();
        each.filter(|(_, one)| one.was_open && !one.is_gone)
            .collect()
    }

    /// What an agent knows this song by. `open`: the place of the open one, and what it calls itself.
    pub(crate) fn called(&self, place: usize, open: usize, name: &str) -> String {
        let mut listed = self.as_known(&[number(place)], open, name);
        listed.pop().map(|one| one.name).unwrap_or_default()
    }

    /// The songs with these numbers as an agent knows them: one in the songs folder by its name alone, and any other with what its
    /// own folder is called, such as `Album/Rain`. Two that would still be called the same get their number too. Those in the Bin are
    /// left out: what was read of their folder can still have them.
    pub(crate) fn listed(&self, songs: &[u64], open: usize, name: &str) -> Vec<Listed> {
        let there = self.names(songs).into_iter().map(|(number, _)| number);
        let there: Vec<u64> = there.collect();
        self.as_known(&there, open, name)
    }

    fn as_known(&self, songs: &[u64], open: usize, name: &str) -> Vec<Listed> {
        let (all, newest) = {
            let all = self.all();
            (all.songs.clone(), all.newest.clone())
        };
        let called = |place: usize, one: &One| {
            let is = as_listed(&one.name((place == open).then_some(name)));
            let is_ours = self.songs.is_some() && one.at().parent() == self.songs.as_deref();
            match is_ours {
                true => is,
                false => format!("{}/{is}", as_listed(&one.lies_in())),
            }
        };
        let mut times: HashMap<String, usize> = HashMap::new();
        for (place, one) in all.iter().enumerate().filter(|(_, one)| !one.is_gone) {
            *times.entry(called(place, one)).or_default() += 1;
        }
        let each = songs.iter().filter_map(|number| {
            let place = usize::try_from(number.checked_sub(1)?).ok()?;
            let one = all.get(place)?;
            let name_in_list = called(place, one);
            // In the songs folder only the open one can have another's name, until it's closed.
            let is_twice = name_in_list.contains('/') && times.get(&name_in_list) > Some(&1);
            Some(Listed {
                name: match is_twice {
                    true => format!("{name_in_list} (song {number})"),
                    false => name_in_list,
                },
                at: one.at(),
                is_open: place == open,
                known_as: Some(KnownAs {
                    number: *number,
                    alone: as_listed(&one.name((place == open).then_some(name))),
                    folder: as_listed(&one.lies_in()),
                    is_recent: newest.contains(&place),
                }),
            })
        });
        each.collect()
    }

    /// Goes up whenever the folder of a song gets another name, as far as dawai knows.
    pub(crate) fn moves(&self) -> u64 {
        self.all().moves
    }

    /// The folder that this song is in, to put another beside it. It isn't looked at yet.
    pub(crate) fn beside(&self, at: &Path) -> Option<KeepsIn> {
        let folder = at.parent()?;
        if self.songs.as_deref() == Some(folder) {
            return Some(KeepsIn::Songs(folder.into()));
        }
        let folder = ForSongs::at(folder.into(), self.home.as_deref()?);
        Some(KeepsIn::Chosen(Arc::new(folder)))
    }

    /// This one is open from now on. `instead`: the one that it takes the place of among the newest. Gives its place. Nothing is
    /// written before [`save`](Self::save).
    pub(crate) fn opens(&self, at: impl Into<At>, instead: Option<usize>) -> usize {
        let at = at.into();
        let here = match &at {
            At::Closed(at) => at.clone(),
            At::Open(place) => place.at(),
        };
        let mut all = self.all();
        let place = all.has(here, May::OnlyBeClosed);
        all.songs[place].at = at;
        all.songs[place].was_open = true;
        all.newest
            .retain(|one| *one != place && Some(*one) != instead);
        all.newest.insert(0, place);
        all.newest.truncate(MOST);
        place
    }

    /// It's being closed, and calls itself this.
    pub(crate) fn closes(&self, place: usize, name: &str) {
        self.all().songs[place].closing_as = Some(name.into());
    }

    /// Another has just taken its place, and it isn't closed yet.
    pub(crate) fn is_closing(&self, number: u64) -> bool {
        let Some(place) = number.checked_sub(1) else {
            return false;
        };
        let all = self.all();
        let one = usize::try_from(place)
            .ok()
            .and_then(|place| all.songs.get(place));
        one.is_some_and(|one| one.closing_as.is_some())
    }

    /// It's closed, and its folder is here now, if that's known.
    pub(crate) fn closed(&self, place: usize, now: Option<&Path>) {
        let was = {
            let mut all = self.all();
            let one = &mut all.songs[place];
            let was = one.at();
            let now = now.unwrap_or(&was);
            one.closing_as = None;
            one.at = At::Closed(now.into());
            if now != was {
                all.goes(place, &was, now);
            } else if all.song_at(&was, May::BeOpen) != Some(place) {
                all.loses_its_place(place);
            }
            was
        };
        if now.is_some_and(|now| now != was) {
            self.says(News::Moved(&was));
        }
        self.says(News::Closed);
    }

    /// The folder of a closed song has another name now. It's still the same song.
    pub(crate) fn moved(&self, from: &Path, to: &Path) {
        if from == to {
            return;
        }
        let mut all = self.all();
        if let Some(place) = all.moves(from, to) {
            all.songs[place].at = At::Closed(to.into());
        }
        drop(all);
        self.says(News::Moved(from));
    }

    /// dawai has put this song, which isn't the open one, in the Bin. Somebody who puts it back gets a song with another number.
    pub(crate) fn binned(&self, place: usize, at: &Path) {
        {
            let mut all = self.all();
            if all.song_at(at, May::BeOpen) == Some(place) {
                all.places.remove(at);
            }
            // Also if what comes after its closing isn't done yet, so it still has its [`Place`].
            all.songs[place].is_gone = true;
            all.newest.retain(|other| *other != place);
        }
        self.says(News::Binned(at));
    }

    /// Whether this is in dawai's own folder, and not in the songs folder, which can be in there. It asks the disk.
    pub(crate) fn is_dawais_own(&self, real: &Path) -> bool {
        let songs = self.songs.as_deref();
        is_in(real, &self.own) && !songs.is_some_and(|songs| is_in(real, songs))
    }

    /// Writes down the newest songs and the folder used last, as they are now. Never on the song's thread.
    pub(crate) fn save(&self) {
        // One at a time, and each writes the newest.
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(kept) = &*kept else {
            return;
        };
        let text = self.all().text();
        if let Err(e) = kept.write(&text) {
            say(&format!(
                "the list of the newest songs couldn't be saved: {e}."
            ));
        }
    }
}

/// What was kept, and where the next is kept.
fn read(kept: Kept, home: &Path) -> (All, Option<Kept>) {
    let read = match kept.read() {
        Ok(None) => Ok(All::default()),
        Ok(Some(text)) => All::read(&text, home).map_err(String::from),
        Err(e) => Err(e.to_string()),
    };
    let why = match read {
        Ok(all) => return (all, Some(kept)),
        Err(why) => why,
    };
    let what = format!("the list of the newest songs was damaged ({why})");
    match kept.set_aside() {
        Ok(()) => {
            say(&format!("{what}, so it's now {NEWEST}.damaged."));
            (All::default(), Some(kept))
        }
        // Nothing is written over it then.
        Err(e) => {
            say(&format!("{what}, and it couldn't be set aside: {e}."));
            (All::default(), None)
        }
    }
}

/// The folder of a song got another name before dawai has a [`Known`], so the list on the disk has the old one.
pub(crate) fn has_moved(kept: &Kept, from: &Path, to: &Path) {
    let Ok(Some(text)) = kept.read() else {
        return;
    };
    // A damaged one is set aside when it's read as a whole.
    let Ok(mut all) = serde_json::from_slice::<Value>(&text) else {
        return;
    };
    let songs = all.get_mut("songs").and_then(Value::as_array_mut);
    let (Some(songs), Some(to)) = (songs, to.to_str()) else {
        return;
    };
    for song in songs {
        if song.as_str().map(Path::new) == Some(from) {
            *song = to.into();
        }
    }
    // If that fails, it's listed by its old name, and can't be found there.
    let _ = kept.write(&format!("{all:#}\n"));
}

fn number(place: usize) -> u64 {
    place as u64 + 1
}

fn folder_number(place: usize) -> u64 {
    SONGS_FOLDER + number(place)
}

impl All {
    /// Which song is at this place on the disk, as far as is known. **Nobody else looks in `places` by path:** the open song can have
    /// left its place without anybody knowing yet, and what's there then is another one. Whoever asks says what it can be.
    fn song_at(&self, at: &Path, may: May) -> Option<usize> {
        let place = *self.places.get(at)?;
        let one = &self.songs[place];
        let fits = match (&one.at, may) {
            (At::Closed(_), _) | (_, May::BeOpen) => true,
            (At::Open(_), May::BeClosing) => one.closing_as.is_some(),
            (At::Open(_), May::OnlyBeClosed) => false,
        };
        fits.then_some(place)
    }

    /// The place of the song that's here. If none is known that it can be, it's a new one.
    fn has(&mut self, at: PathBuf, may: May) -> usize {
        if let Some(has) = self.song_at(&at, may) {
            return has;
        }
        let place = self.songs.len();
        self.places.insert(at.clone(), place);
        self.songs.push(One {
            at: At::Closed(at),
            closing_as: None,
            was_open: false,
            is_gone: false,
        });
        place
    }

    /// The closed song that was at `from` is found at `to` from now on. Gives its place, if it's known.
    fn moves(&mut self, from: &Path, to: &Path) -> Option<usize> {
        let goes = self.song_at(from, May::BeClosing);
        match goes {
            Some(place) => self.goes(place, from, to),
            None => {
                self.moves += 1;
                if let Some(gone) = self.places.remove(to) {
                    self.loses_its_place(gone);
                }
            }
        }
        goes
    }

    /// The same for the one in this place. Another song can be at `from` by now: that one stays.
    fn goes(&mut self, place: usize, from: &Path, to: &Path) {
        self.moves += 1;
        if self.song_at(from, May::BeOpen) == Some(place) {
            self.places.remove(from);
        }
        // No folder is ever moved onto a song, so whatever was here had gone.
        let was_here = self.places.insert(to.into(), place);
        if let Some(gone) = was_here.filter(|gone| *gone != place) {
            self.loses_its_place(gone);
        }
    }

    /// Another song is where this one was. What becomes of the open one is seen when it's closed.
    fn loses_its_place(&mut self, place: usize) {
        if let At::Closed(_) = self.songs[place].at {
            self.songs[place].is_gone = true;
            self.newest.retain(|other| *other != place);
        }
    }

    fn has_folder(&mut self, folder: Arc<ForSongs>) -> usize {
        let mut folders = self.folders.iter();
        let has = folders.position(|one| one.path() == folder.path());
        has.unwrap_or_else(|| {
            self.folders.push(folder);
            self.folders.len() - 1
        })
    }

    /// A path that isn't text is left out. On a Mac every path is text.
    fn text(&self) -> String {
        let songs = self.newest.iter();
        let songs: Vec<String> = songs
            .filter_map(|one| self.songs[*one].at().to_str().map(String::from))
            .collect();
        let last = self.last.and_then(|last| self.folders.get(last));
        let save_in = last.and_then(|last| last.path().to_str());
        format!("{:#}\n", json!({"songs": songs, "save_in": save_in}))
    }

    /// Why not has nothing of what's in it.
    fn read(text: &[u8], home: &Path) -> Result<All, &'static str> {
        let read: Value = serde_json::from_slice(text).map_err(|_| "it isn't JSON")?;
        let path = |one: &Value| {
            let path = one.as_str().map(PathBuf::from);
            path.filter(|path| path.is_absolute())
        };
        let mut all = All::default();
        for one in read["songs"].as_array().ok_or("it has no songs")? {
            let place = all.has(
                path(one).ok_or("it doesn't say where a song is")?,
                May::OnlyBeClosed,
            );
            if all.newest.len() < MOST && !all.newest.contains(&place) {
                all.newest.push(place);
            }
        }
        if !read["save_in"].is_null() {
            let folder = path(&read["save_in"]).ok_or("it doesn't say where a folder is")?;
            let folder = Arc::new(ForSongs::at(folder, home));
            all.last = Some(all.has_folder(folder));
        }
        Ok(all)
    }
}

#[cfg(test)]
mod tests;

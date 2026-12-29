//! What's in the folders that a person picked, for the browser in a window: the list of them, what was found in each, and the
//! search. [`library`](crate::library) reads the disk, on threads of its own, and hands over what it found. All else is done on
//! the threads of whoever asks, and never on the one with the song.
//!
//! - Nothing is read by itself: only what a person opens in a window, or looks at again.
//! - Sounds and the folders in a picked one go by numbers, which are never used twice while dawai runs. One that's found again
//!   keeps its number. Where anything is stays in the library.
//! - A search copies the list of what there is, which takes no time, and then goes through it with nothing locked. So reading
//!   goes on meanwhile.
use self::brings::Brings;
use crate::library::{Asked, Folder, Library, News, Open, Sound, State, Why, Within, order};
use crate::picked::{ForExports, Picked, Trouble};
use link::{
    BringsSound, Browses, CantPick, CantRead, FolderIs, FoundSound, FoundSounds, Has, Listed,
    ListedFolder, PickFor, ROWS, WantsSounds,
};
use sound_files::SoundFile;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

mod brings;
mod for_agents;
mod hears;

pub(crate) use hears::{Beginning, CantHear, Kept, Reading, Rests};

/// How many lengths are on their way at once.
const AT_ONCE: usize = 4;
/// While something is read, how often whoever waits for news looks how it goes: a disk that says nothing doesn't say so.
const LOOKS: Duration = Duration::from_millis(250);
/// Those that say how long they are at their start.
const SAY_THEIR_LENGTH: [&str; 5] = ["wav", "wave", "aif", "aiff", "flac"];

/// One for all of dawai, whichever song is open.
pub struct Browser {
    /// What the library hands over comes back through this. If it's gone, nobody wants it any more.
    me: Weak<Browser>,
    picked: Picked,
    library: Library,
    /// Nothing that waits for a disk is done with this locked.
    all: Mutex<All>,
    bell: Condvar,
}

#[derive(Default)]
struct All {
    /// One higher whenever there's something new.
    news: u64,
    /// The last number that was given to a sound, to a folder in a picked one, or to a reading.
    last: u64,
    /// By the numbers of the picked folders. Only those that were opened.
    folders: BTreeMap<u64, Read>,
    /// In seconds. None if it can't be known.
    lengths: HashMap<u64, Option<f64>>,
    /// Those that are being looked up.
    asked: Vec<(u64, Asked)>,
    /// What's on each window's screen, by the number of its connection.
    screens: HashMap<u64, Screen>,
}

struct Read {
    folder: Folder,
    going: Option<Going>,
    /// What was found the last time.
    found: Option<Found>,
    cant: Option<Why>,
}

/// It's being read.
struct Going {
    number: u64,
    asked: Asked,
    found: Found,
    /// What was found the time before, to keep its numbers.
    known: Known,
    /// The folder that the last sounds came from.
    last: Option<(Arc<Within>, Option<Arc<Place>>)>,
}

/// In the order it's shown.
#[derive(Default)]
struct Found {
    /// A piece never changes once it's here.
    pieces: Vec<Arc<Vec<Row>>>,
    has: Has,
}

struct Row {
    number: u64,
    /// None if it's right in the picked folder.
    place: Option<Arc<Place>>,
    sound: Sound,
}

/// A folder in the picked one.
struct Place {
    number: u64,
    name: String,
    /// The names of the folders it's in, from the picked one on, and its own. No window is told.
    way: Vec<String>,
}

#[derive(Default)]
struct Known {
    places: HashMap<Vec<String>, u64>,
    /// By the number of the folder it lies in, and its name.
    sounds: HashMap<(Option<u64>, String), u64>,
}

#[derive(Default)]
struct Screen {
    shows: HashSet<u64>,
    /// Whose length isn't asked for yet, from the top.
    wants: VecDeque<(u64, Sound)>,
    /// What the window isn't told yet.
    news: Vec<(u64, f64)>,
}

impl Known {
    fn of(found: Option<&Found>) -> Known {
        let mut known = Known::default();
        for row in found.into_iter().flat_map(Found::rows) {
            let place = row.place.as_ref();
            if let Some(place) = place
                && !known.places.contains_key(&place.way)
            {
                known.places.insert(place.way.clone(), place.number);
            }
            let its = (place.map(|place| place.number), row.sound.name());
            known.sounds.insert(its, row.number);
        }
        known
    }
}

impl Found {
    fn rows(&self) -> impl Iterator<Item = &Row> {
        self.pieces.iter().flat_map(|piece| piece.iter())
    }
}

impl All {
    fn next(&mut self) -> u64 {
        self.last += 1;
        self.last
    }

    fn forgets_lengths(&mut self, of: Option<&Found>) {
        for row in of.into_iter().flat_map(Found::rows) {
            self.lengths.remove(&row.number);
        }
    }
}

impl Going {
    fn place_of(&mut self, folder: &Arc<Within>, last: &mut u64) -> Option<Arc<Place>> {
        if let Some((its, place)) = &self.last
            && Arc::ptr_eq(its, folder)
        {
            return place.clone();
        }
        let mut way = vec![];
        let mut at = folder;
        while let Some(up) = at.is_in() {
            way.push(at.name());
            at = up;
        }
        way.reverse();
        let place = (!way.is_empty()).then(|| {
            // Taken out, so no two ever have the same.
            let number = self.known.places.remove(&way).unwrap_or_else(|| {
                *last += 1;
                *last
            });
            let name = folder.name();
            Arc::new(Place { number, name, way })
        });
        self.last = Some((folder.clone(), place.clone()));
        place
    }

    fn adds(&mut self, sounds: Vec<Sound>, last: &mut u64) {
        let mut rows = Vec::with_capacity(sounds.len());
        for sound in sounds {
            let place = self.place_of(sound.folder(), last);
            let its = (place.as_ref().map(|place| place.number), sound.name());
            let number = self.known.sounds.remove(&its).unwrap_or_else(|| {
                *last += 1;
                *last
            });
            rows.push(Row {
                number,
                place,
                sound,
            });
        }
        self.found.has.sounds += rows.len();
        self.found.pieces.push(Arc::new(rows));
    }
}

impl Browser {
    pub fn new(picked: Picked, library: Library) -> Arc<Browser> {
        Arc::new_cyclic(|me| Browser {
            me: me.clone(),
            picked,
            library,
            all: Mutex::new(All {
                news: 1,
                ..All::default()
            }),
            bell: Condvar::new(),
        })
    }

    /// A folder that a person picked, as [`Picked::takes`]. Windows hear of it.
    pub fn takes(&self, what: PickFor, folder: &Path) -> Result<(u64, String), CantPick> {
        let taken = self.picked.takes(what, folder)?;
        self.has_news(&mut self.all());
        Ok(taken)
    }

    /// One that was picked for exports, by its number. No disk is touched.
    pub(crate) fn for_exports(&self, number: u64) -> Option<Arc<ForExports>> {
        self.picked.for_exports(number)
    }

    fn all(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn has_news(&self, all: &mut All) {
        all.news += 1;
        self.bell.notify_all();
    }

    /// News of a picked folder that's being read. `going` says which time it is.
    fn comes(&self, folder: u64, going: u64, news: News) {
        let mut all = self.all();
        let all = &mut *all;
        let Some(read) = all.folders.get_mut(&folder) else {
            return; // it was taken out meanwhile
        };
        let Some(its) = read.going.as_mut().filter(|its| its.number == going) else {
            return;
        };
        match news {
            News::Sounds(sounds) => its.adds(sounds, &mut all.last),
            News::CantRead(..) => its.found.has.left_out += 1,
            News::Done(whole) => {
                let mut found = std::mem::take(&mut its.found);
                found.has.links = whole.links;
                found.has.only_the_first = whole.only_the_first;
                found.has.left_out += whole.too_deep;
                let old = read.found.replace(found);
                (read.going, read.cant) = (None, None);
                // The files may have changed.
                all.forgets_lengths(old.as_ref());
            }
            News::Cant(why) => {
                let old = read.found.take();
                (read.going, read.cant) = (None, Some(why));
                all.forgets_lengths(old.as_ref());
            }
        }
        self.has_news(all);
    }

    /// Asks for the lengths that are wanted, a few at a time, so that a window which scrolls on has its new ones soon.
    fn asks_for_lengths(&self, all: &mut All) {
        // Only a fault leaves one behind that's over.
        all.asked.retain(|(_, asked)| asked.state() != State::Over);
        while all.asked.len() < AT_ONCE {
            let mut screens = all.screens.values_mut();
            let Some((number, sound)) = screens.find_map(|screen| screen.wants.pop_front()) else {
                return;
            };
            let is_on_its_way = all.asked.iter().any(|(its, _)| *its == number);
            if is_on_its_way || all.lengths.contains_key(&number) {
                continue;
            }
            let me = self.me.clone();
            let asked = self.library.look_in(&sound, move |open| {
                let length = open.map(length);
                if let Some(me) = me.upgrade() {
                    me.knows_length(number, length);
                }
            });
            all.asked.push((number, asked));
        }
    }

    fn knows_length(&self, number: u64, length: Result<Option<f64>, Why>) {
        let mut all = self.all();
        let all = &mut *all;
        all.asked.retain(|(its, _)| *its != number);
        // Once a disk is back that didn't answer, it can be asked for again.
        if length != Err(Why::NotAnswering) {
            let length = length.ok().flatten();
            all.lengths.insert(number, length);
            if let Some(length) = length {
                for screen in all.screens.values_mut() {
                    if screen.shows.contains(&number) {
                        screen.news.push((number, length));
                    }
                }
                self.has_news(all);
            }
        }
        self.asks_for_lengths(all);
    }

    /// The pieces of these folders as they are now, each with the number of its picked folder, and how many weren't read yet.
    fn pieces(&self, folder: Option<u64>) -> Option<(Vec<Pieces>, usize)> {
        let all = self.all();
        let mut picked = self.picked.all_to_browse();
        if let Some(folder) = folder {
            picked.retain(|(number, _)| *number == folder);
            if picked.is_empty() {
                return None;
            }
        }
        let (mut pieces, mut not_read) = (vec![], 0);
        for (number, _) in picked {
            let Some(read) = all.folders.get(&number) else {
                not_read += 1;
                continue;
            };
            // While it's looked at again, what was there before stays.
            let going = read.going.as_ref().map(|going| &going.found);
            if let Some(found) = read.found.as_ref().or(going) {
                pieces.push((number, found.pieces.clone()));
            }
        }
        Some((pieces, not_read))
    }

    /// The search. It can go through a million names.
    fn looks_for(&self, wants: &WantsSounds) -> Option<FoundSounds> {
        let (folders, not_read) = self.pieces(wants.folder)?;
        let search = Search::new(&wants.text);
        let (mut all, mut sounds) = (0, vec![]);
        for (folder, pieces) in &folders {
            let mut place = (0, String::new());
            for row in pieces.iter().flat_map(|piece| piece.iter()) {
                if !search.finds(row, &mut place) {
                    continue;
                }
                all += 1;
                if all <= wants.from || sounds.len() == ROWS {
                    continue;
                }
                let lies_in = row.place.as_ref();
                sounds.push(FoundSound {
                    number: row.number,
                    name: row.sound.name(),
                    folder: *folder,
                    lies_in: lies_in.map(|place| (place.number, place.name.clone())),
                    is_only_online: row.sound.is_only_online,
                    length: None,
                });
            }
        }
        let known = self.all();
        for sound in &mut sounds {
            sound.length = known.lengths.get(&sound.number).copied().flatten();
        }
        Some(FoundSounds {
            sounds,
            all,
            not_read,
        })
    }

    /// A sound by its number, and the number of the folder that was picked. It can go through a million rows.
    fn sound_of(&self, number: u64) -> Option<(u64, Sound)> {
        let (folders, _) = self.pieces(None)?;
        folders.into_iter().find_map(|(folder, pieces)| {
            let mut rows = pieces.iter().flat_map(|piece| piece.iter());
            let row = rows.find(|row| row.number == number)?;
            Some((folder, row.sound.clone()))
        })
    }
}

type Pieces = (u64, Vec<Arc<Vec<Row>>>);

/// In seconds. None if the file doesn't say so at its start: it isn't read through for this.
fn length(open: Open<'_>) -> Option<f64> {
    let file = SoundFile::of(open.file, |_| ControlFlow::Break(())).ok()?;
    (file.rate > 0).then(|| file.frames as f64 / f64::from(file.rate))
}

fn says_its_length(sound: &Sound) -> bool {
    let name = sound.name();
    let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    !sound.is_only_online && end.is_some_and(|end| SAY_THEIR_LENGTH.contains(&end.as_str()))
}

/// What's looked for, against what a sound and the folder it lies in are called.
struct Search(Vec<String>);

impl Search {
    fn new(text: &str) -> Search {
        let words = text.split_whitespace();
        let words = words.map(|word| order::letters(word).collect::<String>());
        Search(words.filter(|word| !word.is_empty()).collect())
    }

    /// `place`: what the last folder is called, so that it's only worked out once.
    fn finds(&self, row: &Row, place: &mut (u64, String)) -> bool {
        if self.0.is_empty() {
            return true;
        }
        let name: String = order::letters(&row.sound.name()).collect();
        if let Some(its) = &row.place
            && place.0 != its.number
        {
            *place = (its.number, order::letters(&its.name).collect());
        }
        let is_in_place = |word: &str| row.place.is_some() && place.1.contains(word);
        let mut words = self.0.iter();
        words.all(|word| name.contains(word.as_str()) || is_in_place(word))
    }
}

impl Browses for Browser {
    fn folders(&self) -> Listed {
        let mut all = self.all();
        for read in all.folders.values_mut() {
            let going = read.going.as_ref();
            if going.is_some_and(|going| going.asked.state() == State::Over) {
                // It ended and said nothing, which only a fault does. It would seem to go on for ever.
                (read.going, read.found, read.cant) = (None, None, Some(Why::Failed));
            }
        }
        let folders = self.picked.all_to_browse().into_iter();
        let folders = folders.map(|(number, picked)| {
            let read = all.folders.get(&number);
            let found = read.and_then(|read| read.found.as_ref());
            ListedFolder {
                number,
                name: picked.name().into(),
                is: read.map_or(FolderIs::NotRead, how),
                has: found.map(|found| found.has),
            }
        });
        let trouble = self.picked.trouble().map(|trouble| match trouble {
            Trouble::Damaged => (
                "The list of your folders was damaged, so dawai began without it",
                "Add your folders again",
            ),
            Trouble::NotSaved => (
                "The list of your folders couldn't be saved, so your changes to it are gone when dawai starts again",
                "See whether the disk is full",
            ),
        });
        let folders = folders.collect();
        Listed { folders, trouble }
    }

    fn reads(&self, folder: u64, again: bool) -> bool {
        let mut all = self.all();
        let all = &mut *all;
        // With all of it locked, so a folder that's just being taken out isn't read after that.
        let picked = self.picked.all_to_browse();
        let Some((_, picked)) = picked.iter().find(|(number, _)| *number == folder) else {
            return false;
        };
        let going = all.next();
        let read = all.folders.entry(folder).or_insert_with(|| Read {
            folder: Folder::of(picked),
            going: None,
            found: None,
            cant: None,
        });
        if read.going.is_some() || (read.cant == Some(Why::NotAllowed) && !again) {
            return true;
        }
        let me = self.me.clone();
        let asked = self.library.read(&read.folder, move |news| {
            if let Some(me) = me.upgrade() {
                me.comes(folder, going, news);
            }
        });
        // If it's read already, that's the last time, which only a fault has left there.
        if let Ok(asked) = asked {
            read.going = Some(Going {
                number: going,
                asked,
                found: Found::default(),
                known: Known::of(read.found.as_ref()),
                last: None,
            });
        }
        self.has_news(all);
        true
    }

    fn takes_out(&self, folder: u64) -> bool {
        {
            let mut all = self.all();
            if !self.picked.takes_out(folder) {
                return false;
            }
            let read = all.folders.remove(&folder);
            all.forgets_lengths(read.as_ref().and_then(|read| read.found.as_ref()));
        }
        self.picked.save();
        self.has_news(&mut self.all());
        true
    }

    fn finds(&self, wants: &WantsSounds) -> Option<FoundSounds> {
        let _ = mac::gives_way(); // if it's refused it only gives way less
        self.looks_for(wants)
    }

    fn shows(&self, line: u64, sounds: Vec<u64>) {
        let shows: HashSet<u64> = sounds.iter().copied().collect();
        let mut found: HashMap<u64, Sound> = HashMap::new();
        for (_, pieces) in self.pieces(None).into_iter().flat_map(|(all, _)| all) {
            for row in pieces.iter().flat_map(|piece| piece.iter()) {
                if shows.contains(&row.number) && says_its_length(&row.sound) {
                    found.insert(row.number, row.sound.clone());
                }
            }
        }
        let mut all = self.all();
        let all = &mut *all;
        let known = |number: &u64| Some((*number, all.lengths.get(number).copied().flatten()?));
        let news: Vec<(u64, f64)> = sounds.iter().filter_map(known).collect();
        let wants = sounds.iter().filter_map(|number| {
            let sound = found.remove(number)?;
            Some((*number, sound))
        });
        let wants = wants.collect();
        all.screens.insert(line, Screen { shows, wants, news });
        // What has scrolled away isn't wanted any more.
        let screens = &all.screens;
        let is_seen = |number: &u64| screens.values().any(|screen| screen.shows.contains(number));
        all.asked.retain(|(number, _)| is_seen(number));
        self.asks_for_lengths(all);
        self.has_news(all);
    }

    fn lengths(&self, line: u64) -> Vec<(u64, f64)> {
        let mut all = self.all();
        let screen = all.screens.get_mut(&line);
        screen.map_or(vec![], |screen| std::mem::take(&mut screen.news))
    }

    fn waits(&self, seen: u64) -> u64 {
        let mut all = self.all();
        while all.news == seen {
            if all.folders.values().any(|read| read.going.is_some()) {
                let waited = self.bell.wait_timeout(all, LOOKS);
                all = waited.unwrap_or_else(PoisonError::into_inner).0;
                break;
            }
            all = self.bell.wait(all).unwrap_or_else(PoisonError::into_inner);
        }
        all.news
    }

    fn leaves(&self, line: u64) {
        let mut all = self.all();
        all.screens.remove(&line);
        self.has_news(&mut all);
    }

    fn sound(&self, number: u64) -> Option<Box<dyn BringsSound>> {
        let (folder, sound) = self.sound_of(number)?;
        Some(Box::new(Brings::new(self.me.clone(), folder, sound)))
    }
}

fn how(read: &Read) -> FolderIs {
    if let Some(going) = &read.going {
        let so_far = going.found.has.sounds;
        return match going.asked.state() {
            State::Waits => FolderIs::Waiting,
            State::OthersHang => FolderIs::OthersHang,
            State::Reads | State::Over => FolderIs::Reading(so_far),
            State::Quiet => FolderIs::Quiet(so_far),
            State::NotAnswering => FolderIs::NotAnswering,
        };
    }
    match read.cant {
        Some(why) => FolderIs::Cant(match why {
            Why::Gone => CantRead::Gone,
            Why::NotAllowed => CantRead::NotAllowed,
            Why::OnlyOnline => CantRead::OnlyOnline,
            Why::NotAnswering => CantRead::NotAnswering,
            Why::MayNot(why) => CantRead::MayNot(why),
            Why::NotSafe | Why::Failed => CantRead::Failed,
        }),
        None if read.found.is_some() => FolderIs::Read,
        None => FolderIs::NotRead,
    }
}

/// What a person can do about a sound that can't be read, the same whether they want to hear it or use it.
fn what_helps(why: Why) -> &'static str {
    match why {
        Why::Gone => "Look whether its disk is connected, and then look again in its folder",
        Why::NotAllowed => {
            "Allow it in System Settings, under Privacy & Security, Files & Folders, and then try again"
        }
        Why::OnlyOnline => "Download it in Finder, and then try again",
        Why::NotAnswering => "Look whether it's connected, and then try again",
        Why::NotSafe | Why::MayNot(_) | Why::Failed => {
            "Look whether it opens in Finder, and then try again"
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;

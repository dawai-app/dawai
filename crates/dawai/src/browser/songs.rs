//! The songs in the folders that a person looks through. A song has one number in all of dawai, which [`Known`] gives out, so the
//! one that's open is the same here as anywhere. What it's called is asked each time, because its folder can have got another name.
use super::for_agents::added;
use super::{Browser, Found, Place, Read, Search};
use crate::for_a_person::{in_a_word, says_exactly};
use crate::known::{Known, News};
use crate::library::{self, order};
use crate::owner::{Back, Owner};
use crate::picked::ForSongs;
use crate::shelf::There;
use link::{Browses, FoundSong, FoundSongs, NotDone, ROWS};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tools::{FolderIs, No};

/// Finder mustn't come up long after somebody asked, such as once a slow disk answers.
const SHOWS_WITHIN: Duration = Duration::from_secs(10);

type Then = Box<dyn FnOnce(Result<(), NotDone>) + Send>;

pub(super) struct OfSongs {
    pub(super) known: Arc<Known>,
    /// To rename one: which song is open, and what it's called, only the song's thread can say.
    pub(super) back: Back,
}

impl OfSongs {
    pub fn numbers(&self, found: &[library::FoundSong]) -> Vec<u64> {
        self.known.numbers(found.iter().map(|song| song.at()))
    }

    /// These songs as they're called now, by name.
    pub fn by_name(&self, songs: &[u64]) -> Vec<(u64, String)> {
        let mut all = self.known.names(songs);
        all.sort_by(|(a, one), (b, other)| {
            order::compare(OsStr::new(one), OsStr::new(other)).then_with(|| a.cmp(b))
        });
        all
    }
}

impl Found {
    /// The songs of each folder, in the order they're shown: first its own, and then those in the folders in it.
    fn songs(&self) -> Vec<(Option<Arc<Place>>, Vec<u64>)> {
        let (mut all, mut next) = (vec![], vec![(None, &self.top)]);
        while let Some((place, inside)) = next.pop() {
            if !inside.songs.is_empty() {
                all.push((place, inside.songs.clone()));
            }
            let inner = inside.folders.iter().rev();
            let inner = inner.filter_map(|number| self.inner.get(number));
            let inner = inner.filter(|inner| inner.songs > 0);
            next.extend(inner.map(|inner| (Some(inner.place.clone()), &inner.inside)));
        }
        all
    }
}

/// The songs in the folders under Folders, for an agent. It only has what a person had read.
#[derive(Default)]
pub(crate) struct InFolders {
    /// Their numbers, each once.
    pub songs: Vec<u64>,
    /// The folders that have a song right in them.
    pub with_songs: Vec<ForSongs>,
    /// The folders themselves, and how each is.
    pub folders: Vec<(ForSongs, FolderIs)>,
}

impl Browser {
    /// No disk is touched.
    pub(crate) fn songs_for_agents(&self) -> InFolders {
        let mut all = InFolders::default();
        for one in self.folders().folders {
            // While it's looked at again, what was there before is listed.
            let was_read = one.has.is_some();
            let Some(folder) = self.picked.for_songs(one.number, &[]) else {
                continue;
            };
            let is = match added(one).is {
                FolderIs::Waiting | FolderIs::Reading | FolderIs::Quiet if was_read => {
                    FolderIs::Read
                }
                is => is,
            };
            all.folders.push((folder, is));
        }
        let mut seen = HashSet::new();
        let read = self.all();
        for (folder, _) in self.picked.all_to_browse() {
            let Some(found) = read.folders.get(&folder).and_then(Read::shown) else {
                continue;
            };
            for (place, songs) in found.songs() {
                let way = place.as_ref().map_or(&[][..], |place| place.way.as_slice());
                all.with_songs.extend(self.picked.for_songs(folder, way));
                // One that's picked can be in another that's picked.
                all.songs
                    .extend(songs.into_iter().filter(|song| seen.insert(*song)));
            }
        }
        all
    }

    /// From here on it has songs too: these. And the person's folder of songs, if dawai was given one, is there to look through.
    pub fn has_songs(&self, known: Arc<Known>, owner: &Owner) {
        self.lists(known, owner.back());
    }

    pub(super) fn lists(&self, known: Arc<Known>, back: Back) {
        if let Some(songs) = known.songs_folder() {
            self.picked.has_songs_folder(songs);
        }
        let me = self.me.clone();
        known.tells(Box::new(move |news| {
            if let Some(me) = me.upgrade() {
                me.hears_of_a_song(&news);
            }
        }));
        let _ = self.songs.set(OfSongs { known, back });
        self.has_news(&mut self.all());
    }

    /// Only a folder that was read already is read again.
    fn hears_of_a_song(&self, news: &News) {
        let (at, is_read_again) = match news {
            News::Made(at) | News::Binned(at) => (Some(at), true),
            // It can have been found under the old name after it had got the new one.
            News::Moved(at) => {
                let mut songs = self.songs.get().into_iter();
                (Some(at), songs.any(|songs| songs.known.has(at)))
            }
            News::Closed => (None, false),
        };
        let mut all = self.all();
        let all = &mut *all;
        all.named += 1;
        for (number, picked) in self.picked.all_to_browse() {
            if !at.is_some_and(|at| picked.has(at)) {
                continue;
            }
            let Some(read) = all.folders.get_mut(&number) else {
                continue;
            };
            if read.going.is_some() {
                read.again = true;
            } else if is_read_again && read.found.is_some() {
                self.begins(all, number);
            }
        }
        self.has_news(all);
    }

    pub(super) fn looks_for_songs(&self, text: &str) -> FoundSongs {
        let mut went = FoundSongs::default();
        let Some(songs) = self.songs.get() else {
            return went;
        };
        let mut listed = vec![];
        {
            let all = self.all();
            for (folder, _) in self.picked.all_to_browse() {
                let Some(read) = all.folders.get(&folder) else {
                    went.not_read += 1;
                    continue;
                };
                let found = read.shown().map(Found::songs).unwrap_or_default();
                listed.extend(
                    found
                        .into_iter()
                        .map(|(place, songs)| (folder, place, songs)),
                );
            }
        }
        let search = Search::new(text);
        // One that's picked can be in another that's picked.
        let mut seen = HashSet::new();
        for (folder, place, its) in listed {
            let mut last = (0, String::new());
            for (number, name) in songs.by_name(&its) {
                if !search.finds(&name, place.as_deref(), &mut last) || !seen.insert(number) {
                    continue;
                }
                went.all += 1;
                if went.songs.len() < ROWS {
                    went.songs.push(FoundSong {
                        number,
                        name,
                        folder,
                        lies_in: place.as_ref().map(|one| (one.number, one.name.clone())),
                    });
                }
            }
        }
        went
    }

    pub(super) fn gives_name(&self, song: u64, name: String, then: Then) {
        const OPEN: &str = "Use “Rename…” under its name";
        self.does("renames a song", OPEN, then, move |there| {
            there.renames(song, &name)
        });
    }

    pub(super) fn puts_in_the_bin(&self, song: u64, then: Then) {
        self.does(
            "bins a song",
            "Open another one first",
            then,
            move |there| there.bins(song, system::move_to_bin),
        );
    }

    pub(super) fn shows_in_finder(&self, song: u64, then: Then) {
        let asked = Instant::now();
        // It's never refused for being the open one.
        self.does("shows a song", "Try again", then, move |there| {
            there.shows(song, |at| match asked.elapsed() < SHOWS_WITHIN {
                true => system::show_in_finder(at),
                false => Err("the disk took too long".into()),
            })
        });
    }

    /// Does something with a song on a thread of its own. `open`: what a person can do if it's the one that's open.
    fn does(
        &self,
        thread: &str,
        open: &'static str,
        then: Then,
        does: impl FnOnce(There) -> Result<(), No> + Send + 'static,
    ) {
        let Some(songs) = self.songs.get() else {
            return then(Err(NotDone {
                wrong: "That song isn't in the list any more".into(),
                fix: Some("Look again in its folder"),
                why: Some("not_there"),
                field: None,
            }));
        };
        let back = songs.back.clone();
        let thread = thread::Builder::new().name(thread.into());
        // Without a thread `then` is let go, and answers by itself.
        let _ = thread.spawn(move || {
            // So that nothing that's only online is fetched.
            let _ = system::only_reads();
            let there = back.ask(|open| open.there()).and_then(|there| there);
            let went = match there {
                Ok(there) => does(there),
                Err(why) => Err(No::Cant(why.into())),
            };
            then(went.map_err(|no| not_done(&no, open)));
        });
    }
}

fn not_done(no: &No, open: &'static str) -> NotDone {
    if let No::IsOpen(name) = no {
        return NotDone {
            wrong: format!("“{name}” is the song that's open now"),
            fix: Some(open),
            why: Some("open"),
            field: None,
        };
    }
    says_exactly(no);
    let is_about_the_name = no.is_about_the_name();
    NotDone {
        wrong: no.for_a_person(),
        fix: None,
        why: (!is_about_the_name).then(|| in_a_word(no)),
        field: is_about_the_name.then_some("name"),
    }
}

#[cfg(test)]
mod tests;

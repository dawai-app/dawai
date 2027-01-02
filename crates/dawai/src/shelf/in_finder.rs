//! Somebody moves or renames the open song's folder in Finder. `saving` finds out when it next reads or writes there, and goes on in
//! the new place. Here everything else that has to know hears of it, before that's written: which song was open last, the newest
//! songs, and which names are beside it now. Then the song's own thread takes the name, in one step: see
//! `OpenSong::follows_finder`.
//!
//! It's on the thread that saves, or on one that reads samples. Never on the song's.
use super::{Known, Places, Shelf, Taken, lock, lock_by, looks_beside};
use crate::follows::is_called;
use crate::songs::{ENDS, folder_name, is_last, remember};
use song::saving::KeepsUp;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long saving waits to write down where the song is, once for each move. Somebody else can have that file for as long as a disk
/// hangs, and that needn't be the song's. After that it's tried with each later save, without waiting, and this often at most.
const WAITS: Duration = Duration::from_secs(1);

/// What somebody did with the folder since this was last taken.
#[derive(Default)]
pub(crate) struct InFinder {
    pub has_moved: bool,
    /// What it's called, if they gave it another name.
    pub name: Option<String>,
}

struct Hears {
    known: Arc<Known>,
    /// The song's place there.
    open: usize,
    taken: Arc<Mutex<Taken>>,
    places: Arc<Mutex<Places>>,
    /// Without it the folder's name and the song's have nothing to do with each other.
    follows: bool,
    in_finder: Arc<Mutex<InFinder>>,
    /// It isn't written down where the song is, and the person is told.
    not_remembered: Arc<AtomicBool>,
    /// When that was last tried, if it's still to be done.
    tried: Mutex<Option<Instant>>,
}

impl Shelf {
    /// From here on everything follows the open song's folder. `not_remembered`: what that song tells a person.
    pub(crate) fn keeps_up(&mut self, not_remembered: Arc<AtomicBool>) {
        self.in_finder = Arc::default();
        if let Some(place) = self.known.place(self.open) {
            place.is_kept_up_by(Hears {
                known: self.known.clone(),
                open: self.open,
                taken: self.taken.clone(),
                places: self.places.clone(),
                follows: self.follows.is_some(),
                in_finder: self.in_finder.clone(),
                not_remembered,
                tried: Mutex::default(),
            });
        }
    }

    /// What's new of the open song's folder, once. It doesn't wait for a disk.
    pub(crate) fn in_finder(&self) -> InFinder {
        std::mem::take(&mut *lock(&self.in_finder))
    }
}

impl Hears {
    /// `places`: nothing if somebody else has them. `from`: where it was, if that was written down.
    fn remembers(&self, places: Option<MutexGuard<'_, Places>>, from: Option<&Path>) {
        let went = places.is_some_and(|places| {
            // Otherwise another song was open last.
            let is_last = from.map_or(Ok(true), |from| is_last(&places.kept, from));
            let went = is_last.and_then(|is_last| match is_last {
                true => remember(&places.kept, &self.known.at(self.open)),
                false => Ok(()),
            });
            went.is_ok()
        });
        *lock(&self.tried) = (!went).then(Instant::now);
        self.not_remembered.store(!went, Ordering::Relaxed);
    }
}

impl KeepsUp for Hears {
    fn where_is(&self, file: &File) -> io::Result<PathBuf> {
        mac::where_is(file)
    }

    fn has_moved(&self, from: &Path, to: &Path) {
        self.known.has_moved(self.open, from, to);
        // Before the song's thread hears of the name: only what's beside the new place can have it.
        if self.follows {
            looks_beside(&self.taken, self.open, to);
        }
        let is_named = self.follows
            && to.extension().is_some_and(|ends| ends == ENDS)
            && !is_called(to, &folder_name(from));
        {
            let mut in_finder = lock(&self.in_finder);
            in_finder.has_moved = true;
            if is_named {
                in_finder.name = Some(folder_name(to));
            }
        }
        let is_known = !self.not_remembered.load(Ordering::Relaxed);
        let places = lock_by(&self.places, Instant::now() + WAITS);
        self.remembers(places, is_known.then_some(from));
        self.known.save();
    }

    fn writes(&self) {
        let tried = *lock(&self.tried);
        if tried.is_some_and(|tried| tried.elapsed() >= WAITS) {
            self.remembers(lock_by(&self.places, Instant::now()), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder;
    use crate::known::News;
    use crate::library::tests::Place;
    use song::saving::{self, BesideLine, Did, Ending, Found, NewVersion};
    use song::{By, Id, Song, Step, Who};
    use std::collections::BTreeSet;
    use std::fs;
    use std::sync::atomic::AtomicU64;
    use time::Ticks;

    /// It lands where another song was that's in the list too.
    #[test]
    fn the_open_song_keeps_its_number_where_it_is_now_and_files_hears_of_it() {
        let place = Place::new();
        let at = |name: &str| place.sounds().join(format!("{name}.{ENDS}"));
        let [rain, snow] = ["Rain", "Snow"].map(at);
        let mut open = saving::make_from(&rain, Song::new(translator::nodes())).unwrap();
        let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
        let mut shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
        let not_remembered = Arc::new(AtomicBool::new(false));
        shelf.keeps_up(not_remembered.clone());
        let known = shelf.known().clone();
        let heard = Arc::new(Mutex::new(vec![]));
        let (hears, asks) = (heard.clone(), Arc::downgrade(&known));
        known.tells(Box::new(move |news| {
            if let News::Moved(from) = news {
                // Files asks for names then, so nothing may be locked.
                let names = asks.upgrade().unwrap().names(&[1, 2]);
                lock(&hears).push((from.to_path_buf(), names));
            }
        }));
        let both = [rain.clone(), snow.clone()];
        assert_eq!(known.numbers(both.clone()), [1, 2]);

        fs::rename(&rain, &snow).unwrap();
        open.saver.save(&open.song);
        open.samples.add(&b"a take"[..], Ending::Flac).unwrap();
        assert_eq!(open.place.at(), snow);
        let now = vec![(1, "Snow".to_string())];
        assert_eq!(*lock(&heard), [(rain, now)]);
        // What's made in the old place is another song.
        assert_eq!(known.numbers(both), [3, 1]);
        assert_eq!(known.at(0), snow);
        assert!(known.place(0).is_some());
        let InFinder { has_moved, name } = shelf.in_finder();
        assert_eq!((has_moved, name.as_deref()), (true, Some("Snow")));
        assert!(!shelf.in_finder().has_moved);
        assert!(!not_remembered.load(Ordering::Relaxed));
        open.saver.close(&open.song).unwrap();
    }

    /// The open song is in the Bin, and a closed one gets the name it had. Each keeps its own number, also once the open one is out again.
    #[test]
    fn another_song_that_took_its_place_stays_there_when_its_out_of_the_bin() {
        for comes_out in [true, false] {
            let place = Place::new();
            let at = |name: &str| place.sounds().join(format!("{name}.{ENDS}"));
            let [rain, snow, hail] = ["Rain", "Snow", "Hail"].map(at);
            let makes = |at: &Path| saving::make_from(at, Song::new(translator::nodes())).unwrap();
            let (open, other) = (makes(&rain), makes(&snow));
            other.saver.close(&other.song).unwrap();
            let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
            let mut shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
            shelf.keeps_up(Arc::default());
            let known = shelf.known();
            assert_eq!(known.numbers([rain.clone(), snow.clone()]), [1, 2]);
            let is_gone = |number| known.song(number).unwrap().1.is_gone;

            let bin = place.sounds().join(".Trash");
            fs::create_dir(&bin).unwrap();
            fs::rename(&rain, bin.join("Rain")).unwrap();
            open.samples.add(&b"a take"[..], Ending::Flac).unwrap_err();
            shelf.there("Rain", None).renames(2, "Rain").unwrap_err();
            fs::rename(&snow, &rain).unwrap();
            known.moved(&snow, &rain);
            assert!(!is_gone(1) && !is_gone(2));
            assert_eq!(known.numbers([rain.clone()]), [2]);

            if comes_out {
                fs::rename(bin.join("Rain"), &hail).unwrap();
                open.samples.add(&b"a take"[..], Ending::Flac).unwrap();
                assert_eq!(known.numbers([hail.clone(), rain.clone()]), [1, 2]);
            }
            open.saver.close(&open.song).unwrap();
            let now = open.place.at();
            known.closed(0, Some(&now));
            assert_eq!((is_gone(1), is_gone(2)), (!comes_out, false));
            assert_eq!(known.at(1), rain);
            assert_eq!(known.at(0), if comes_out { hail } else { rain });
        }
    }

    /// Somebody can move it between any two things that are done there. None of them fails or takes its files for gone, and
    /// nothing is left behind.
    #[test]
    fn a_song_thats_moved_again_and_again_while_its_saved_loses_nothing() {
        let place = Place::new();
        let [a, b] = ["A", "B"].map(|name| place.sounds().join(name));
        let at = |folder: &Path| folder.join(format!("Rain.{ENDS}"));
        for folder in [&a, &b] {
            fs::create_dir(folder).unwrap();
        }
        let mut open = saving::make_from(&at(&a), Song::new(translator::nodes())).unwrap();
        let own = folder::open(&place.sounds().with_file_name("data")).unwrap();
        let mut shelf = Shelf::new(Some(place.sounds()), open.place.clone(), &own, 0);
        shelf.keeps_up(Arc::default());
        let known = shelf.known();
        let (is_over, moved) = (AtomicBool::new(false), AtomicU64::new(0));
        let takes = std::thread::scope(|all| {
            let moves = all.spawn(|| {
                let (mut from, mut to) = (at(&a), at(&b));
                while !is_over.load(Ordering::Relaxed) {
                    fs::rename(&from, &to).unwrap();
                    let moved = moved.fetch_add(1, Ordering::Relaxed);
                    while open.place.at() != to && !is_over.load(Ordering::Relaxed) {
                        std::thread::yield_now();
                    }
                    // So that it falls into another step each time. On a slow disk everybody needs longer to hear of the one before, and
                    // this takes as long.
                    known.save();
                    std::thread::sleep(Duration::from_micros(1000 + moved * 370 % 6000));
                    std::mem::swap(&mut from, &mut to);
                }
            });
            let samples = open.samples.clone();
            let (song, saver, beside) = (&mut open.song, &mut open.saver, &mut open.beside);
            let went = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut n = 0_i64;
                while n < 150 || (moved.load(Ordering::Relaxed) < 30 && !moves.is_finished()) {
                    let take = format!("take {n}");
                    let take = samples.add(take.as_bytes(), Ending::Flac).unwrap();
                    let found = samples.find(&take).unwrap();
                    assert!(matches!(found, Found::At(_)), "{n}: {found:?}");
                    let step = Step::set(Id::SONG, "end", Ticks::from_quarters(64.0 + n as f64));
                    song.edit(vec![step], By::new(&Who::new("p1"), n, 1))
                        .unwrap();
                    if n % 10 == 9 {
                        beside.add(BesideLine {
                            after: n as u64,
                            date: n,
                            who: Who::new("p1"),
                            name: None,
                            did: Did::SavedRack(format!("Rack {n}")),
                        });
                        saver.save_beside(beside);
                    }
                    saver.save(song);
                    let state = saver.wait();
                    assert_eq!((state.trouble, state.warning), (None, None), "{n}");
                    if n % 50 == 49 {
                        let new = NewVersion {
                            name: None,
                            date: n,
                            who: Who::new("p1"),
                            called: None,
                        };
                        let made = saver.make_version(song, new).recv().unwrap().unwrap();
                        assert_eq!(made.version as i64, n / 50 + 1);
                    }
                    n += 1;
                }
                n as usize
            }));
            is_over.store(true, Ordering::Relaxed);
            moves.join().unwrap();
            went.unwrap_or_else(|why| std::panic::resume_unwind(why))
        });
        open.saver.close(&open.song).unwrap();
        let (now, left) = match at(&a).exists() {
            true => (at(&a), &b),
            false => (at(&b), &a),
        };
        assert_eq!(fs::read_dir(left).unwrap().count(), 0);
        // Each line was added once.
        for (file, least) in [("history.jsonl", takes), ("beside.jsonl", takes / 10)] {
            let text = fs::read_to_string(now.join(file)).unwrap();
            let each: BTreeSet<&str> = text.lines().collect();
            assert_eq!(each.len(), text.lines().count(), "{file}");
            assert!(each.len() >= least, "{file}: {}", each.len());
        }
        let again = saving::open(&now, translator::nodes()).unwrap();
        assert!(again.notes.is_empty());
        assert!(again.song.records().iter().eq(open.song.records().iter()));
        assert!(again.song.since(0).eq(open.song.since(0)));
        assert_eq!(fs::read_dir(now.join("samples")).unwrap().count(), takes);
    }
}

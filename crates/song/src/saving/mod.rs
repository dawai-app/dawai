//! Keeping a song in a folder, and opening it again exactly as it was, with everything that can be undone. "Saving" in
//! plan/song-format.md has the decisions.
//!
//! - [`make`] starts a new song in a new folder, and [`open`] opens one. Each gives the [`Song`], its [`People`], its
//!   [`Samples`] and its [`Saver`].
//! - [`Saver::save`] hands over what's new. It never waits: a thread of its own does the writing, with a copy of the
//!   song of its own.
//! - [`Samples`] keeps the recordings.
//! - `write` is the order things are written in, and `read` makes a song of what a crash can leave.
//! - `text` is what one line looks like, and `disk` is the few things asked of a disk.
//!
//! ```no_run
//! # use song::{*, saving::*};
//! # use std::{path::Path, sync::Arc};
//! # fn example(folder: &Path, nodes: Arc<Nodes>, by: By) -> Result<(), Box<dyn std::error::Error>> {
//! let Opened { mut song, mut people, samples, mut saver, notes } = open(folder, nodes)?;
//! people.person(&by.who, "Anna")?;
//! song.edit(vec![Step::set(Id::SONG, "name", "Morning")], by)?;
//! saver.save(&song, &people); // after anything that may have changed either
//! if let Some(trouble) = saver.state().trouble {
//!     // The person is told, for as long as it lasts.
//! }
//! saver.close(&song, &people)?;
//! # Ok(())
//! # }
//! ```
use crate::aside::{Aside, Counts, LONGEST_WAIT, LOT, Numbers};
use crate::folders::{self, NotTaken};
use crate::{Change, Nodes, People, Song};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

mod disk;
mod read;
mod samples;
mod text;
mod write;

#[doc(hidden)]
pub mod testing;

pub use disk::Disk;
pub use samples::{Ending, Found, Samples};
use write::Writer;

const SONG: &str = "song.jsonl";
const HISTORY: &str = "history.jsonl";
const NUMBERS: &str = "numbers.json";
const PEOPLE: &str = "people.json";
/// A folder.
const SAMPLES: &str = "samples";
/// Whoever holds the system's lock on this is using the song. It stays behind, and there's nothing in it.
const IN_USE: &str = "in-use";

/// Of the files. A file with a higher one is from a newer dawai, and isn't opened.
const VERSION: u64 = 1;

/// The history has everything that's done at once. The song's own file only makes opening it quick, so it's written this
/// often at most, and when it's closed.
const SONG_EVERY: Duration = Duration::from_secs(60);

/// How long until something that failed is tried again.
const AGAIN: Duration = Duration::from_secs(1);

/// A song that's open.
#[derive(Debug)]
pub struct Opened {
    pub song: Song,
    pub people: People,
    pub samples: Samples,
    pub saver: Saver,
    /// What was wrong with it, for the person who opened it. Mostly there's nothing.
    pub notes: Vec<String>,
}

/// Starts a new song in a folder that isn't there yet.
pub fn make(folder: &Path, nodes: Arc<Nodes>) -> Result<Opened, String> {
    let couldnt = |e: io::Error| format!("the song {} couldn't be made: {e}", folder.display());
    let real = folders::ours(folder)?;
    let there = || format!("there's already something at {}", folder.display());
    if real.symlink_metadata().is_ok() {
        return Err(there());
    }
    let (Some(parent), Some(name)) = (real.parent(), real.file_name()) else {
        return Err(there());
    };
    // The names of folders that are new too have to be on disk.
    let above = parent.ancestors().take_while(|folder| !folder.exists());
    let above: Vec<&Path> = above.filter_map(Path::parent).collect();
    fs::create_dir_all(parent).map_err(couldnt)?;
    // It gets its name once everything is in it, so there's never half a song.
    let half = parent.join(format!(
        ".{}.{}.new",
        name.to_string_lossy(),
        std::process::id()
    ));
    fs::create_dir(&half).map_err(couldnt)?;
    let mut song = Song::new(nodes);
    let made = fill(&half, &real, &song);
    let (writer, on_disk) = made.map_err(|e| {
        // Only what was just made here.
        let _ = fs::remove_dir_all(&half);
        match e.kind() {
            ErrorKind::DirectoryNotEmpty | ErrorKind::AlreadyExists => there(),
            _ => couldnt(e),
        }
    })?;
    let samples = Samples::new(writer.disk.another());
    let saver = Saver::start(writer, Ok(on_disk), &mut song).map_err(couldnt)?;
    // It's there now, so this is no reason to say that it isn't.
    let synced = above.into_iter().chain([parent]).try_for_each(sync_names);
    let notes = synced.err().map(|e| {
        format!(
            "The song is made, but its folder could still be lost if the Mac loses power now ({e})."
        )
    });
    let notes = notes.into_iter().collect();
    Ok(Opened {
        song,
        people: People::default(),
        samples,
        saver,
        notes,
    })
}

fn fill(half: &Path, real: &Path, song: &Song) -> io::Result<(Writer<disk::Folder>, Numbers)> {
    let in_use = match folders::take(&half.join(IN_USE)) {
        Ok(file) | Err(NotTaken::CantLock(file, _)) => file,
        Err(NotTaken::Failed(e)) => return Err(e),
        Err(NotTaken::InUse | NotTaken::IsALink) => return Err(ErrorKind::AlreadyExists.into()),
    };
    let disk = disk::Folder::new(half.into(), Some(in_use));
    let aside = song.given().plus(LOT);
    let mut writer = Writer::make(disk, song.records().clone(), aside)?;
    fs::rename(half, real)?;
    writer.disk.is_now(real.into());
    Ok((writer, aside))
}

/// When this returns, what's in the folder is still called that after a crash.
fn sync_names(folder: &Path) -> io::Result<()> {
    fs::File::open(folder)?.sync_all()
}

/// Opens the song in this folder. Refused, with the reason, if there's none, if it's open already, if it's from a newer
/// dawai, or if the song itself can't be read. Then nothing in the folder has changed.
pub fn open(folder: &Path, nodes: Arc<Nodes>) -> Result<Opened, String> {
    let couldnt = |why: &str| format!("the song {} can't be opened: {why}", folder.display());
    let real: PathBuf = folders::ours(folder)?;
    if !real.join(SONG).is_file() {
        return Err(couldnt(&format!("there's no {SONG} in it")));
    }
    let mut note = None;
    // Before anything is read, so nobody is writing it.
    let in_use = match folders::take(&real.join(IN_USE)) {
        Ok(file) => Some(file),
        Err(NotTaken::InUse) => {
            return Err(couldnt("it's already open, maybe in another dawai"));
        }
        Err(NotTaken::IsALink) => {
            return Err(couldnt(&format!(
                "{IN_USE} is a link, and should be a file. Remove it"
            )));
        }
        Err(NotTaken::CantLock(file, e)) => {
            note = Some(format!(
                "This disk can't say who has a song open ({e}). Don't open it in two dawais at once: one would lose changes."
            ));
            Some(file)
        }
        Err(NotTaken::Failed(e)) => match e.kind() {
            // It's told below, as what stops it from being saved.
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => None,
            _ => return Err(couldnt(&e.to_string())),
        },
    };
    let begun = begin(disk::Folder::new(real, in_use), nodes, note.is_none());
    let mut begun = begun.map_err(|why| couldnt(&why))?;
    let people = begun.writer.people().clone();
    let samples = Samples::new(begun.writer.disk.another());
    let saver = Saver::start(begun.writer, begun.on_disk, &mut begun.song);
    let saver = saver.map_err(|e| couldnt(&e.to_string()))?;
    begun.notes.extend(note);
    Ok(Opened {
        song: begun.song,
        people,
        samples,
        saver,
        notes: begun.notes,
    })
}

/// A song that has been read, and its files put right.
struct Begun<D> {
    song: Song,
    writer: Writer<D>,
    notes: Vec<String>,
    /// How far the counts are taken, or why they couldn't be. The song opens all the same, and it's tried again.
    on_disk: io::Result<Numbers>,
}

/// `alone` if it's certain that nobody else has it open.
fn begin<D: Disk>(mut disk: D, nodes: Arc<Nodes>, alone: bool) -> Result<Begun<D>, String> {
    let read = read::read(&mut disk, nodes)?;
    let mut writer = Writer::new(disk, read.start);
    let aside = read.song.given().plus(LOT);
    let mended = writer.mend().and_then(|()| writer.write_people());
    if mended.is_ok() && read.whole && alone {
        // If it fails, only some room is wasted until the next time.
        let _ = samples::clean(&mut writer.disk, &read.song);
    }
    let on_disk = mended.and_then(|()| writer.set_aside(aside));
    Ok(Begun {
        song: read.song,
        writer,
        notes: read.notes,
        on_disk: on_disk.map(|()| aside),
    })
}

/// How far saving is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The last change that's on disk.
    pub saved: u64,
    /// What stops the rest from being saved, for as long as something does. It's tried again every second, and nothing is
    /// lost while the song stays open.
    pub trouble: Option<String>,
}

/// Saves one song, on a thread of its own. When this goes, what it was given is saved first.
#[derive(Debug)]
pub struct Saver {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    /// The last change that was handed over.
    handed: u64,
    /// The edition of the people that was, and the last of theirs that can't wait.
    people: u64,
    urgent: u64,
}

/// What was handed over by then. It can be waited for anywhere, so whoever has the song doesn't have to.
#[derive(Clone, Debug)]
pub struct Handed {
    shared: Arc<Shared>,
    change: u64,
    people: u64,
}

#[derive(Debug, Default)]
struct Shared {
    counts: Arc<Counts>,
    work: Mutex<Work>,
    /// There's something to do.
    asked: Condvar,
    /// Something was done, or couldn't be.
    done: Condvar,
}

#[derive(Debug, Default)]
struct Work {
    /// Handed over, and not yet taken.
    changes: Vec<Arc<Change>>,
    people: Option<People>,
    /// There's someone new, or a new name.
    people_cant_wait: bool,
    /// The edition of the people that's on disk.
    people_saved: u64,
    /// Numbers have to be set aside.
    numbers: bool,
    closing: Option<Closing>,
    state: State,
    /// What was handed over can't be put on disk for now.
    stuck: bool,
}

#[derive(Clone, Copy, Debug)]
struct Closing {
    /// The last numbers given out, if there won't be any more. The next time it's opened, they go on from there.
    given: Option<Numbers>,
}

impl Saver {
    fn start(
        writer: Writer<impl Disk + 'static>,
        on_disk: io::Result<Numbers>,
        song: &mut Song,
    ) -> io::Result<Saver> {
        let there = on_disk.as_ref().copied().unwrap_or_default();
        let wanted = on_disk.as_ref().map_or(song.given().plus(LOT), |all| *all);
        let counts = Arc::new(Counts::new(there, wanted));
        let shared = Arc::new(Shared {
            counts: counts.clone(),
            ..Shared::default()
        });
        let handed = writer.last();
        let people = writer.people().edition();
        {
            let mut work = shared.work();
            (work.state.saved, work.people_saved) = (writer.saved(), writer.people_saved());
        }
        if let Err(e) = &on_disk {
            shared.failed(e);
        }
        let its = shared.clone();
        let thread = thread::Builder::new().name("saving".into());
        let thread = thread.spawn(move || {
            let _ends = Ends(&its);
            keep_saving(writer, &its);
        })?;
        let asks = shared.clone();
        let ask = move || {
            asks.work().numbers = true;
            asks.asked.notify_one();
        };
        song.set_aside(Aside::new(counts, Arc::new(ask)));
        Ok(Saver {
            shared,
            thread: Some(thread),
            handed,
            people,
            urgent: people,
        })
    }

    /// Hands over every change since the last time, and the people. It costs next to nothing, also when there's nothing
    /// new, and never waits for the disk. Call it with the song and the people that this came with.
    ///
    /// Someone new and a new name are written at once, before their change. How far an agent has seen is written with the
    /// song's own file, so after a crash it may be told something twice.
    pub fn save(&mut self, song: &Song, people: &People) {
        let mut new = song.shared_since(self.handed).cloned().peekable();
        if new.peek().is_none() && people.edition() == self.people {
            return;
        }
        let mut work = self.shared.work();
        work.changes.extend(new);
        self.handed = work.changes.last().map_or(self.handed, |c| c.number);
        if people.edition() != self.people {
            work.people_cant_wait |= people.is_urgent_after(self.people);
            work.people = Some(people.clone());
            (self.people, self.urgent) = (people.edition(), people.urgent());
        }
        self.shared.asked.notify_one();
    }

    pub fn state(&self) -> State {
        self.shared.work().state.clone()
    }

    /// Waits until everything handed over is on disk, or something stops that. How far agents have seen isn't waited for.
    pub fn wait(&self) -> State {
        self.handed().until(None);
        self.state()
    }

    /// What has been handed over until now, to be waited for somewhere else. A new agent has to be on disk before its
    /// first look is answered.
    pub fn handed(&self) -> Handed {
        Handed {
            shared: self.shared.clone(),
            change: self.handed,
            people: self.urgent,
        }
    }

    /// Saves everything, and lets go of the folder. If that fails the reason says so, but the song can't be saved any more
    /// after this. To let someone make room first, look at what [`Saver::wait`] says before.
    pub fn close(mut self, song: &Song, people: &People) -> Result<(), String> {
        self.save(song, people);
        let state = self.finish(Some(song.given()));
        match state.trouble {
            None => Ok(()),
            Some(trouble) if state.saved < self.handed => Err(format!(
                "What was done after change {} isn't saved. {trouble}",
                state.saved
            )),
            Some(trouble) => Err(trouble),
        }
    }

    fn finish(&mut self, given: Option<Numbers>) -> State {
        self.shared.work().closing = Some(Closing { given });
        self.shared.asked.notify_one();
        if let Some(thread) = self.thread.take() {
            // If a mistake stopped it, that has been told.
            let _ = thread.join();
        }
        self.shared.counts.go_without();
        self.shared.work().state.clone()
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.finish(None);
        }
    }
}

impl Handed {
    /// Waits until it's on disk, a second at most, and not at all while the disk is failing. Then whoever's there is
    /// told that nothing is being saved. Says whether it's there.
    pub fn wait(&self) -> bool {
        self.until(Some(Instant::now() + LONGEST_WAIT))
    }

    fn until(&self, latest: Option<Instant>) -> bool {
        let mut work = self.shared.work();
        loop {
            if work.state.saved >= self.change && work.people_saved >= self.people {
                return true;
            }
            let left = latest.map(|latest| latest.saturating_duration_since(Instant::now()));
            if work.stuck || left == Some(Duration::ZERO) {
                return false;
            }
            let done = &self.shared.done;
            work = match left {
                Some(left) => {
                    let waited = done.wait_timeout(work, left);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
                None => done.wait(work).unwrap_or_else(PoisonError::into_inner),
            };
        }
    }
}

/// Goes when the thread ends. If that's because of a mistake, nobody may go on waiting for it, or think that it saves.
struct Ends<'a>(&'a Shared);

impl Drop for Ends<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            let why =
                "Saving has stopped, because of a mistake in dawai. Nothing more is being saved.";
            self.0.stuck(why.into());
            self.0.counts.go_without();
        }
    }
}

impl Shared {
    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn failed(&self, why: &io::Error) {
        let trouble = format!(
            "The song can't be saved: {why}. It stays open, and what was saved before is still there."
        );
        self.stuck(trouble);
    }

    fn stuck(&self, trouble: String) {
        let mut work = self.work();
        (work.state.trouble, work.stuck) = (Some(trouble), true);
        drop(work);
        self.done.notify_all();
    }
}

/// What the thread does until the song is closed.
fn keep_saving(mut writer: Writer<impl Disk>, shared: &Shared) {
    let mut changes: Vec<Arc<Change>> = vec![];
    // When the oldest change that isn't in the song's own file was done.
    let mut behind = writer.song_is_behind().then(Instant::now);
    let mut song: io::Result<()> = Ok(());
    let mut again: Option<Instant> = shared.work().state.trouble.is_some().then(Instant::now);
    loop {
        let closing = {
            let mut work = shared.work();
            loop {
                let now = Instant::now();
                let new = again.is_none()
                    && (work.numbers || work.people_cant_wait || !work.changes.is_empty());
                let next = again.or(behind.map(|since| since + SONG_EVERY));
                if work.closing.is_some() || new || next.is_some_and(|next| next <= now) {
                    break;
                }
                let long = Duration::from_secs(3600);
                let wait = next.map_or(long, |next| next - now);
                let waited = shared.asked.wait_timeout(work, wait);
                work = waited.unwrap_or_else(PoisonError::into_inner).0;
            }
            changes.append(&mut work.changes);
            (work.numbers, work.people_cant_wait) = (false, false);
            if let Some(people) = work.people.take() {
                writer.set_people(people);
            }
            work.closing
        };
        let numbers = match shared.counts.to_set_aside() {
            Some(numbers) => {
                let done = writer.set_aside(numbers);
                done.map(|()| shared.counts.are_on_disk(numbers))
            }
            None => Ok(()),
        };
        let people = match writer.people_cant_wait() || closing.is_some() {
            true => writer.write_people(),
            false => Ok(()),
        };
        let result = (|| {
            writer.add(&changes)?;
            changes.clear();
            // Changes are tried even if one of these failed: they matter more.
            numbers.and(people)
        })();
        if writer.song_is_behind() {
            let since = *behind.get_or_insert_with(Instant::now);
            if result.is_ok() && (closing.is_some() || since.elapsed() >= SONG_EVERY) {
                song = writer.write_song();
                // If this fails, an agent may be told something twice.
                let _ = writer.write_people();
                // If it failed, it isn't tried before another minute: it's large, and what's been done is safe.
                behind = song.is_err().then(Instant::now);
            }
        }
        let result = result.and_then(|()| match closing.and_then(|closing| closing.given) {
            Some(given) => writer.set_aside(given),
            None => Ok(()),
        });
        {
            let mut work = shared.work();
            (work.state.saved, work.people_saved) = (writer.saved(), writer.people_saved());
        }
        match result {
            Ok(()) => {
                again = None;
                shared.counts.works_again();
                let mut work = shared.work();
                work.stuck = false;
                work.state.trouble = song.as_ref().err().map(|e| {
                    format!(
                        "The disk may be nearly full: {SONG} can't be written ({e}). Everything that was done is still saved, in {HISTORY}."
                    )
                });
            }
            Err(e) => {
                again = Some(Instant::now() + AGAIN);
                shared.failed(&e);
                shared.counts.go_without();
            }
        }
        shared.done.notify_all();
        if closing.is_some() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{By, Id, Step, Who};
    use std::sync::atomic::{AtomicBool, Ordering};

    /// It keeps nothing, and fails for as long as it's told to.
    struct Fails(Arc<AtomicBool>);

    impl Fails {
        fn step(&self) -> io::Result<()> {
            match self.0.load(Ordering::SeqCst) {
                true => Err(io::Error::other("the disk said no")),
                false => Ok(()),
            }
        }
    }

    impl Disk for Fails {
        fn read(&mut self, _: &str) -> io::Result<Option<Vec<u8>>> {
            Ok(None)
        }
        fn write(&mut self, _: &str, _: &[u8]) -> io::Result<()> {
            self.step()
        }
        fn add(&mut self, _: &str, _: u64, _: &[u8]) -> io::Result<()> {
            self.step()
        }
        fn sync(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn rename(&mut self, _: &str, _: &str) -> io::Result<()> {
            self.step()
        }
        fn remove(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn sync_names(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn make_folder(&mut self, _: &str) -> io::Result<()> {
            self.step()
        }
        fn names(&mut self, _: &str) -> io::Result<Vec<String>> {
            Ok(vec![])
        }
        fn age(&mut self, _: &str) -> io::Result<Duration> {
            Ok(Duration::ZERO)
        }
    }

    /// While the disk fails nothing waits for it. Once it works, numbers that aren't set aside are waited for again.
    #[test]
    fn numbers_are_waited_for_again_after_trouble() {
        let fails = Arc::new(AtomicBool::new(false));
        let mut song = Song::new(Arc::new(Nodes::new(vec![])));
        let numbers = song.given().plus(LOT);
        let disk = Fails(fails.clone());
        let writer = Writer::make(disk, song.records().clone(), numbers).unwrap();
        let mut saver = Saver::start(writer, Ok(numbers), &mut song).unwrap();
        fails.store(true, Ordering::SeqCst);
        let step = Step::set(Id::SONG, "name", "One");
        let by = By::new(&Who::new("p1"), 0, 1);
        song.edit(vec![step], by).unwrap();
        saver.save(&song, &People::default());
        assert!(saver.wait().trouble.is_some());
        assert!(!saver.shared.counts.waits());
        fails.store(false, Ordering::SeqCst);
        while saver.state().trouble.is_some() {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(saver.shared.counts.waits());
    }

    /// A new agent's first look waits for this. It isn't held up by a disk that fails.
    #[test]
    fn someone_new_can_be_waited_for() {
        let fails = Arc::new(AtomicBool::new(false));
        let mut song = Song::new(Arc::new(Nodes::new(vec![])));
        let numbers = song.given().plus(LOT);
        let writer = Writer::make(Fails(fails.clone()), song.records().clone(), numbers).unwrap();
        let mut saver = Saver::start(writer, Ok(numbers), &mut song).unwrap();
        let mut people = People::default();
        let one = Who::new("a1");
        people.agent(&one, "Juniper", 1).unwrap();
        saver.save(&song, &people);
        // However slow the disk is.
        assert!(saver.handed().until(None));
        // What it has seen can wait.
        people.has_seen(&one, 5);
        saver.save(&song, &people);
        assert!(saver.handed().wait());
        fails.store(true, Ordering::SeqCst);
        people.rename_agent(&one, "Moss").unwrap();
        saver.save(&song, &people);
        let handed = saver.handed();
        assert!(!handed.until(None));
        fails.store(false, Ordering::SeqCst);
        while !handed.wait() {
            thread::sleep(Duration::from_millis(5));
        }
    }

    struct Breaks;

    impl Disk for Breaks {
        fn read(&mut self, _: &str) -> io::Result<Option<Vec<u8>>> {
            Ok(None)
        }
        fn write(&mut self, _: &str, _: &[u8]) -> io::Result<()> {
            Ok(())
        }
        fn add(&mut self, _: &str, _: u64, _: &[u8]) -> io::Result<()> {
            panic!("the test asked for this")
        }
        fn sync(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn rename(&mut self, _: &str, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn remove(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn sync_names(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn make_folder(&mut self, _: &str) -> io::Result<()> {
            Ok(())
        }
        fn names(&mut self, _: &str) -> io::Result<Vec<String>> {
            Ok(vec![])
        }
        fn age(&mut self, _: &str) -> io::Result<Duration> {
            Ok(Duration::ZERO)
        }
    }

    /// A mistake of ours ends the thread. That's told, and nobody waits for ever.
    #[test]
    fn a_mistake_that_stops_saving_is_told() {
        let mut song = Song::new(Arc::new(Nodes::new(vec![])));
        let numbers = song.given().plus(LOT);
        let writer = Writer::make(Breaks, song.records().clone(), numbers).unwrap();
        let mut saver = Saver::start(writer, Ok(numbers), &mut song).unwrap();
        let step = Step::set(Id::SONG, "name", "One");
        let by = By::new(&Who::new("p1"), 0, 1);
        song.edit(vec![step], by).unwrap();
        saver.save(&song, &People::default());
        let trouble = saver.wait().trouble.expect("it says so");
        assert!(trouble.contains("Nothing more is being saved"), "{trouble}");
        let why = saver.close(&song, &People::default()).unwrap_err();
        assert!(why.contains("isn't saved"), "{why}");
    }
}

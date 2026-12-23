//! Keeping a song in a folder, and opening it again exactly as it was, with everything that can be undone. "Saving" in
//! plan/song-format.md has the decisions.
//!
//! - [`make`] and [`make_from`] start a song in a new folder, and [`open`] opens one. Each gives the [`Song`] and its [`Saver`].
//! - [`Saver::save`] hands over what's new. It never waits: a thread of its own does the writing, with a copy of the
//!   song of its own.
//! - `write` is the order things are written in, and `read` makes a song of what a crash can leave.
//! - `text` is what one line looks like, and `disk` is the few things asked of a disk.
//!
//! ```no_run
//! # use song::{*, saving::*};
//! # use std::{path::Path, sync::Arc};
//! # fn example(folder: &Path, nodes: Arc<Nodes>, by: By) -> Result<(), Box<dyn std::error::Error>> {
//! let Opened { mut song, mut saver, notes } = open(folder, nodes)?;
//! song.edit(vec![Step::set(Id::SONG, "name", "Morning")], by)?;
//! saver.save(&song); // after anything that may have changed it
//! if let Some(trouble) = saver.state().trouble {
//!     // The person is told, for as long as it lasts.
//! }
//! saver.close(&song)?;
//! # Ok(())
//! # }
//! ```
use crate::aside::{Aside, Counts, LOT, Numbers};
use crate::folders::{self, NotTaken};
use crate::{Change, Nodes, Song};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

mod disk;
mod read;
pub mod text;
mod write;

#[doc(hidden)]
pub mod testing;

pub use disk::Disk;
use write::Writer;

const SONG: &str = "song.jsonl";
const HISTORY: &str = "history.jsonl";
const NUMBERS: &str = "numbers.json";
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
    pub saver: Saver,
    /// What was wrong with it, for the person who opened it. Mostly there's nothing.
    pub notes: Vec<String>,
}

/// Starts a new song in a folder that isn't there yet.
pub fn make(folder: &Path, nodes: Arc<Nodes>) -> Result<Opened, String> {
    make_from(folder, Song::new(nodes))
}

/// The same with a song that's already made, such as one to start from. How it was made isn't kept: its history is empty,
/// so nobody can undo a part of it.
pub fn make_from(folder: &Path, song: Song) -> Result<Opened, String> {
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
    let mut song = song.without_history();
    let made = fill(&half, &real, &song);
    let (writer, on_disk) = made.map_err(|e| {
        // Only what was just made here.
        let _ = fs::remove_dir_all(&half);
        match e.kind() {
            ErrorKind::DirectoryNotEmpty | ErrorKind::AlreadyExists => there(),
            _ => couldnt(e),
        }
    })?;
    let saver = Saver::start(writer, Ok(on_disk), &mut song).map_err(couldnt)?;
    // It's there now, so this is no reason to say that it isn't.
    let synced = above.into_iter().chain([parent]).try_for_each(sync_names);
    let notes = synced.err().map(|e| {
        format!(
            "The song is made, but its folder could still be lost if the Mac loses power now ({e})."
        )
    });
    let notes = notes.into_iter().collect();
    Ok(Opened { song, saver, notes })
}

fn fill(half: &Path, real: &Path, song: &Song) -> io::Result<(Writer<disk::Folder>, Numbers)> {
    let in_use = match folders::take(&half.join(IN_USE)) {
        Ok(file) | Err(NotTaken::CantLock(file, _)) => file,
        Err(NotTaken::Failed(e)) => return Err(e),
        Err(NotTaken::InUse | NotTaken::IsALink) => return Err(ErrorKind::AlreadyExists.into()),
    };
    let disk = disk::Folder::new(half.into(), Some(in_use));
    let given = song.given();
    let aside = given.plus(LOT);
    let mut writer = Writer::make(disk, song.records().clone(), given.changes, aside)?;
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
    let begun = begin(disk::Folder::new(real, in_use), nodes);
    let mut begun = begun.map_err(|why| couldnt(&why))?;
    let saver = Saver::start(begun.writer, begun.on_disk, &mut begun.song);
    let saver = saver.map_err(|e| couldnt(&e.to_string()))?;
    begun.notes.extend(note);
    Ok(Opened {
        song: begun.song,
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

fn begin<D: Disk>(mut disk: D, nodes: Arc<Nodes>) -> Result<Begun<D>, String> {
    let read = read::read(&mut disk, nodes)?;
    let mut writer = Writer::new(disk, read.start);
    let aside = read.song.given().plus(LOT);
    let on_disk = writer.mend().and_then(|()| writer.set_aside(aside));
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
        shared.work().state.saved = writer.saved();
        if let Err(e) = &on_disk {
            shared.failed(e);
        }
        let its = shared.clone();
        let thread = thread::Builder::new().name("saving".into());
        let thread = thread.spawn(move || keep_saving(writer, &its))?;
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
        })
    }

    /// Hands over every change since the last time. It costs next to nothing, also when there's none, and never waits
    /// for the disk. Call it with the song that this came with.
    pub fn save(&mut self, song: &Song) {
        let mut new = song.shared_since(self.handed).cloned().peekable();
        if new.peek().is_none() {
            return;
        }
        let mut work = self.shared.work();
        work.changes.extend(new);
        self.handed = work.changes.last().map_or(self.handed, |c| c.number);
        self.shared.asked.notify_one();
    }

    pub fn state(&self) -> State {
        let mut state = self.shared.work().state.clone();
        if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
            let why =
                "Saving has stopped, because of a mistake in dawai. Nothing more is being saved.";
            state.trouble = Some(why.into());
        }
        state
    }

    /// Waits until everything handed over is on disk, or something stops that.
    pub fn wait(&self) -> State {
        let mut work = self.shared.work();
        while work.state.saved < self.handed && !work.stuck {
            // It looks up now and then, in case the thread has gone.
            let waited = self.shared.done.wait_timeout(work, AGAIN);
            drop(waited.unwrap_or_else(PoisonError::into_inner));
            if self.thread.as_ref().is_some_and(JoinHandle::is_finished) {
                return self.state();
            }
            work = self.shared.work();
        }
        work.state.clone()
    }

    /// Saves everything, and lets go of the folder. If that fails the reason says so, but the song can't be saved any more
    /// after this. To let someone make room first, look at what [`Saver::wait`] says before.
    pub fn close(mut self, song: &Song) -> Result<(), String> {
        self.save(song);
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
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            self.shared
                .failed(&io::Error::other("a mistake in dawai stopped it"));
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

impl Shared {
    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn failed(&self, why: &io::Error) {
        let trouble = format!(
            "The song can't be saved: {why}. It stays open, and what was saved before is still there."
        );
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
                let new = again.is_none() && (work.numbers || !work.changes.is_empty());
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
            work.numbers = false;
            work.closing
        };
        let numbers = match shared.counts.to_set_aside() {
            Some(numbers) => {
                let done = writer.set_aside(numbers);
                done.map(|()| shared.counts.are_on_disk(numbers))
            }
            None => Ok(()),
        };
        let result = (|| {
            writer.add(&changes)?;
            changes.clear();
            // Changes are tried even if this failed: they matter more.
            numbers
        })();
        if writer.song_is_behind() {
            let since = *behind.get_or_insert_with(Instant::now);
            if result.is_ok() && (closing.is_some() || since.elapsed() >= SONG_EVERY) {
                song = writer.write_song();
                // If it failed, it isn't tried before another minute: it's large, and what's been done is safe.
                behind = song.is_err().then(Instant::now);
            }
        }
        let result = result.and_then(|()| match closing.and_then(|closing| closing.given) {
            Some(given) => writer.set_aside(given),
            None => Ok(()),
        });
        shared.work().state.saved = writer.saved();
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
                // First, so nobody who hears of it waits for this disk any more.
                shared.counts.go_without();
                shared.failed(&e);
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
        fn sync_names(&mut self) -> io::Result<()> {
            self.step()
        }
    }

    /// While the disk fails nothing waits for it. Once it works, numbers that aren't set aside are waited for again.
    #[test]
    fn numbers_are_waited_for_again_after_trouble() {
        let fails = Arc::new(AtomicBool::new(false));
        let mut song = Song::new(Arc::new(Nodes::new(vec![])));
        let numbers = song.given().plus(LOT);
        let disk = Fails(fails.clone());
        let writer = Writer::make(disk, song.records().clone(), 0, numbers).unwrap();
        let mut saver = Saver::start(writer, Ok(numbers), &mut song).unwrap();
        fails.store(true, Ordering::SeqCst);
        let step = Step::set(Id::SONG, "name", "One");
        let by = By::new(&Who::new("p1"), 0, 1);
        song.edit(vec![step], by).unwrap();
        saver.save(&song);
        assert!(saver.wait().trouble.is_some());
        assert!(!saver.shared.counts.waits());
        fails.store(false, Ordering::SeqCst);
        while saver.state().trouble.is_some() {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(saver.shared.counts.waits());
    }
}

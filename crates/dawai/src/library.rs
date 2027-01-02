//! Reads the folders a person picked in their Mac's dialog, for the sounds and songs in them. **It only reads there.** It lists a
//! folder, looks at what's in it, and opens a sound to read. There's nothing here that writes, and no path comes out of here: not in
//! what it gives, nor in an error, nor in the log. Only where a song is goes to `known.rs`, which gives it its number. A song is
//! known by its folder's name alone, and nothing in it is looked at before somebody asks: see `inside.rs`. `plan/drafts/window-f/folders.md` says why.
//!
//! - Every reading has a thread of its own, set by [`system::only_reads`] before it touches the disk: then macOS fetches nothing
//!   that's only online, and leaves the time a file was last read. If macOS refuses that, nothing is read.
//! - Nobody waits for such a thread. A disk may hang: [`Asked::state`] says so, the thread is left to it, and another reads the
//!   other folders. There are never more than [`THREADS`].
//! - Links aren't followed, so nothing goes round and nothing leads out of the folder.
//! - A folder here is made from one that was picked to look through, and from nothing else.
use crate::picked::{Cant, ToBrowse};
use crate::songs::ENDS;
use link::CantPick;
use song::folders::{self, NotOpened};
use std::collections::{BTreeMap, VecDeque};
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use system::{OnlyReads, Refused};

mod inside;
pub mod order;

pub use inside::{Inside, SongFolder, ToRead};

/// The most sounds that are listed of one picked folder.
pub const MOST_SOUNDS: usize = 50_000;
/// And the most songs.
pub const MOST_SONGS: usize = 10_000;
/// How many folders inside each other are looked through, below the picked one.
pub const DEEPEST: usize = 20;
/// The most threads there are, so also the most that a disk can hold up.
pub const THREADS: usize = 4;
/// After so long without a sign, macOS may be asking the person something.
const QUIET: Duration = Duration::from_secs(2);
/// And after so long the disk isn't answering.
const HANGS: Duration = Duration::from_secs(10);
/// How often it's looked whether one hangs, while anything is read.
const LOOKS: Duration = Duration::from_millis(250);
/// Names are handed over when there are so many, or after so long.
const PIECE: usize = 500;
const PIECE_TAKES: Duration = Duration::from_millis(100);

const SOUNDS: &[&str] = &["wav", "wave", "aif", "aiff", "flac", "mp3", "m4a"];

/// Folders that the Mac shows as one thing, by how their names end.
#[rustfmt::skip]
const ONE_THING: &[&str] = &[
    "app", "appex", "aplibrary", "band", "bundle", "component", "dawai", "docset", "download", "dvdmedia", "fcpbundle",
    "framework", "imovielibrary", "key", "kext", "logicx", "migratedphotolibrary", "musiclibrary", "numbers", "pages",
    "photolibrary", "photoslibrary", "pkg", "plugin", "prefpane", "rtfd", "saver", "sparsebundle", "tvlibrary", "vst",
    "vst3", "xcodeproj", "xcworkspace", "xpc",
];

/// A folder a person picked to look through. Where it is stays in here. One for exports is another type, so nothing is ever
/// written where only reading was meant.
#[derive(Clone)]
pub struct Folder(Arc<Picked>);

struct Picked {
    /// Nothing, if it only stands for songs that are in none.
    picked: Option<Arc<ToBrowse>>,
    /// Someone reads it, or is stuck in it.
    is_read: AtomicBool,
}

impl Folder {
    /// Nothing is looked at yet. Whether it may be read is looked at each time it is, on the thread that reads it.
    pub fn of(picked: &Arc<ToBrowse>) -> Folder {
        let (picked, is_read) = (Some(picked.clone()), AtomicBool::new(false));
        Folder(Arc::new(Picked { picked, is_read }))
    }

    fn is(&self, other: &Folder) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The picked folder, or one in it.
pub struct Within {
    name: OsString,
    is_in: IsIn,
}

enum IsIn {
    /// It's the picked one, and really here: no link in it.
    Disk(PathBuf, Folder),
    Folder(Arc<Within>),
}

impl Within {
    pub fn name(&self) -> String {
        self.name.to_string_lossy().into()
    }

    /// The folder it's in. None for the picked one.
    pub fn is_in(&self) -> Option<&Arc<Within>> {
        match &self.is_in {
            IsIn::Disk(..) => None,
            IsIn::Folder(up) => Some(up),
        }
    }

    fn picked(&self) -> &Folder {
        match &self.is_in {
            IsIn::Disk(_, picked) => picked,
            IsIn::Folder(up) => up.picked(),
        }
    }

    fn at(&self) -> PathBuf {
        match &self.is_in {
            IsIn::Disk(at, _) => at.clone(),
            IsIn::Folder(up) => up.at().join(&self.name),
        }
    }
}

/// A sound file that was found. Only its name was looked at, and not what's in it.
#[derive(Clone)]
pub struct Sound {
    name: OsString,
    folder: Arc<Within>,
    /// It was, when it was found.
    pub is_only_online: bool,
}

impl Sound {
    pub fn name(&self) -> String {
        self.name.to_string_lossy().into()
    }

    pub fn folder(&self) -> &Arc<Within> {
        &self.folder
    }
}

/// The folder of a song that was found. Only its name was looked at, and it may be damaged.
pub struct FoundSong {
    name: OsString,
    folder: Arc<Within>,
}

impl FoundSong {
    pub fn folder(&self) -> &Arc<Within> {
        &self.folder
    }

    /// Only for [`Known`](crate::known::Known), which never tells anybody.
    pub(crate) fn at(&self) -> PathBuf {
        self.folder.at().join(&self.name)
    }
}

/// What comes while a folder is read.
pub enum News {
    /// More songs, all right in one folder. They come before its sounds.
    Songs(Vec<FoundSong>),
    /// More sounds. The picked folder's own come first, and then folder by folder: each has its own sounds by name, and then the
    /// folders in it. Names go in the order Finder has them.
    Sounds(Vec<Sound>),
    /// This folder in it can't be read, or no further. The others go on.
    CantRead(Arc<Within>, Why),
    /// That's all.
    Done(Whole),
    /// The picked folder can't be read, or no further. Nothing comes after this.
    Cant(Why),
}

/// What there is to say of a folder that was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Whole {
    pub sounds: usize,
    pub songs: usize,
    /// Links that were left out, whatever they lead to.
    pub links: usize,
    /// There are more than [`MOST_SOUNDS`] or [`MOST_SONGS`], and the rest wasn't looked at.
    pub only_the_first: bool,
    /// Folders that weren't looked in, because they're more than [`DEEPEST`] deep.
    pub too_deep: usize,
}

/// Why something can't be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It isn't there now, or something else is.
    Gone,
    NotAllowed,
    OnlyOnline,
    /// The disk gave up by itself. One that says nothing at all is in [`Asked::state`].
    NotAnswering,
    /// macOS wouldn't promise to fetch nothing, so nothing was read.
    NotSafe,
    /// It's a place that dawai doesn't look through, though it was picked: something else is there now.
    MayNot(CantPick),
    /// It's a recording in a song, and something else is in it now.
    Changed,
    /// Anything else. The log has the number.
    Failed,
}

/// Someone is reading this folder already, or is stuck in it.
#[derive(Debug, PartialEq, Eq)]
pub struct IsRead;

/// How something that was asked goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// It hasn't begun, because others are read first.
    Waits,
    /// It hasn't begun, and can't: as many threads as there may be are stuck. It goes on by itself once one isn't.
    OthersHang,
    Reads,
    /// No sign for 2 seconds. macOS may be asking the person something.
    Quiet,
    /// No sign for 10 seconds. If the disk comes back, it goes on by itself.
    NotAnswering,
    Over,
}

/// Something that was asked for. Without this nobody wants it any more: it stops at the next sign from the disk.
#[must_use]
pub struct Asked {
    folder: Folder,
    life: Arc<Life>,
    shared: Arc<Shared>,
}

impl Asked {
    /// It never waits for the disk.
    pub fn state(&self) -> State {
        let all = self.shared.all();
        let now = (self.shared.now)();
        let (is, since) = {
            let doing = self.life.doing();
            (doing.is, doing.since)
        };
        let quiet = now.saturating_duration_since(since);
        match is {
            Is::Waiting if all.is_stuck(&self.folder, now) => State::NotAnswering,
            Is::Waiting if all.is_full() && all.running.iter().all(|one| one.life.hangs(now)) => {
                State::OthersHang
            }
            Is::Waiting => State::Waits,
            Is::Reading if quiet >= HANGS => State::NotAnswering,
            Is::Reading if quiet >= QUIET => State::Quiet,
            Is::Reading => State::Reads,
            Is::Over => State::Over,
        }
    }
}

impl Drop for Asked {
    fn drop(&mut self) {
        self.life.is_wanted.store(false, Relaxed);
    }
}

/// A file that's open to read.
pub struct Open<'a> {
    /// It refuses a write. Read it on the thread it's given on, and nowhere else: only there does macOS fetch nothing and leave
    /// the time it was last read.
    pub file: File,
    here: &'a Here<'a>,
}

impl Open<'_> {
    /// To be asked while it's read, a few times a second: whether anyone still wants it. It also says that the disk answers.
    pub fn goes_on(&self) -> bool {
        self.here.life.sign(Step::Reads, (self.here.shared.now)());
        self.here.life.is_wanted()
    }

    /// How long it is now.
    pub fn bytes(&self) -> Result<u64, Why> {
        let looked = self.here.does(Step::Reads, |_| self.file.metadata());
        Ok(looked.map_err(|e| self.failed(&e))?.len())
    }

    /// The next of it, and how much that is. 0 at its end.
    pub fn read(&mut self, into: &mut [u8]) -> Result<usize, Why> {
        loop {
            let file = &mut self.file;
            match self.here.does(Step::Reads, |disk| disk.read(file, into)) {
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                read => return read.map_err(|e| self.failed(&e)),
            }
        }
    }

    /// Why it can't be read on. The log says so too.
    pub fn failed(&self, e: &io::Error) -> Why {
        self.here.not_a_file(Fault::of(Step::Reads, e))
    }
}

/// Reads folders, and opens what's in them. Nothing asked here waits for a disk.
pub struct Library(Arc<Shared>);

impl Library {
    /// It touches no disk yet.
    pub fn start() -> Result<Library, String> {
        Library::with(Shared {
            all: Mutex::default(),
            bell: Condvar::new(),
            disk: Box::new(Real),
            now: Box::new(Instant::now),
            sets: Box::new(system::only_reads),
            // Nobody has to be listening.
            log: Box::new(|line| {
                let _ = writeln!(io::stderr(), "dawai: {line}");
            }),
        })
    }

    fn with(shared: Shared) -> Result<Library, String> {
        let shared = Arc::new(shared);
        let starts = shared.clone();
        let thread = thread::Builder::new().name("folders".into());
        let started = thread.spawn(move || starts.starts_threads());
        started.map_err(|e| format!("it couldn't start the thread for folders: {e}"))?;
        Ok(Library(shared))
    }

    /// Reads all of this folder. `tells` is told on the reading thread, and may not wait for anything. Only one folder is read at
    /// a time, but for those that hang.
    pub fn read(
        &self,
        folder: &Folder,
        mut tells: impl FnMut(News) + Send + 'static,
    ) -> Result<Asked, IsRead> {
        if folder.0.is_read.swap(true, Relaxed) {
            return Err(IsRead);
        }
        let is_read = IsReadNow(folder.0.clone());
        Ok(self.ask(Sort::Reads, folder, move |here| {
            let picked = Folder(is_read.0.clone());
            let went = here.and_then(|here| here.reads(&picked, &mut tells));
            // Before it's told, so whoever hears it can ask again at once.
            drop(is_read);
            match went {
                Ok(Some(whole)) => tells(News::Done(whole)),
                Ok(None) => {}
                Err(why) => tells(News::Cant(why)),
            }
        }))
    }

    /// Opens this file and does something with it, on a thread that may hang. It goes beside a folder that's being read. While
    /// something hangs in the same picked folder, it isn't opened: `then` hears at once that the disk isn't answering. That's on
    /// the thread that starts all others, so it may not wait for anything then.
    pub fn open(
        &self,
        sound: impl Into<ToRead>,
        then: impl FnOnce(Result<Open<'_>, Why>) + Send + 'static,
    ) -> Asked {
        self.opens(Sort::Opens, sound, then)
    }

    /// The same, only to look something up in it. It goes beside [`open`](Self::open), so a sound that someone wants to hear never
    /// waits for this.
    pub fn look_in(
        &self,
        sound: impl Into<ToRead>,
        then: impl FnOnce(Result<Open<'_>, Why>) + Send + 'static,
    ) -> Asked {
        self.opens(Sort::LooksIn, sound, then)
    }

    /// The same, to copy it into a song. It neither waits for one that's being heard nor holds one up.
    pub fn bring(
        &self,
        sound: impl Into<ToRead>,
        then: impl FnOnce(Result<Open<'_>, Why>) + Send + 'static,
    ) -> Asked {
        self.opens(Sort::Brings, sound, then)
    }

    fn opens(
        &self,
        sort: Sort,
        sound: impl Into<ToRead>,
        then: impl FnOnce(Result<Open<'_>, Why>) + Send + 'static,
    ) -> Asked {
        let sound: ToRead = sound.into();
        let folder = sound.folder().clone();
        self.ask(sort, &folder, move |here| match here {
            Ok(here) if !here.life.is_wanted() => {}
            Ok(here) => {
                let file = match &sound {
                    ToRead::Found(sound) => here.opens(sound),
                    ToRead::Recording(song, file) => here.opens_recording(song, file),
                };
                then(file.map(|file| Open { file, here }));
            }
            Err(why) => then(Err(why)),
        })
    }

    fn ask(
        &self,
        sort: Sort,
        folder: &Folder,
        does: impl FnOnce(Result<&Here, Why>) + Send + 'static,
    ) -> Asked {
        let (shared, folder) = (self.0.clone(), folder.clone());
        let life = Arc::new(Life {
            is_wanted: AtomicBool::new(true),
            doing: Mutex::new(Doing {
                is: Is::Waiting,
                step: Step::Finds,
                since: (shared.now)(),
                is_said: false,
            }),
        });
        shared.all().queue.push_back(Job {
            at: Running {
                sort,
                folder: folder.clone(),
                life: life.clone(),
            },
            does: Box::new(does),
        });
        shared.bell.notify_all();
        Asked {
            folder,
            life,
            shared,
        }
    }
}

impl Drop for Library {
    /// It waits for nobody: a thread that's stuck is left behind.
    fn drop(&mut self) {
        let left = {
            let mut all = self.0.all();
            all.is_closed = true;
            std::mem::take(&mut all.queue)
        };
        self.0.bell.notify_all();
        drop(left);
    }
}

/// As long as it's there, nobody else reads this folder.
struct IsReadNow(Arc<Picked>);

impl Drop for IsReadNow {
    fn drop(&mut self) {
        self.0.is_read.store(false, Relaxed);
    }
}

/// One of each goes at a time, not counting those that hang.
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Reads,
    Opens,
    LooksIn,
    Brings,
    Inside,
}

type Does = Box<dyn FnOnce(Result<&Here, Why>) + Send>;

struct Job {
    at: Running,
    does: Does,
}

#[derive(Clone)]
struct Running {
    sort: Sort,
    /// The picked one that it's in.
    folder: Folder,
    life: Arc<Life>,
}

/// How a job goes, for whoever asks from outside.
struct Life {
    is_wanted: AtomicBool,
    doing: Mutex<Doing>,
}

struct Doing {
    is: Is,
    step: Step,
    /// The last sign.
    since: Instant,
    /// The log has it that it hangs.
    is_said: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Is {
    Waiting,
    Reading,
    Over,
}

/// What the log says went wrong.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    Finds,
    Looks,
    Lists,
    Opens,
    Reads,
}

impl fmt::Display for Step {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(match self {
            Step::Finds => "finding where it is",
            Step::Looks => "looking at it",
            Step::Lists => "listing it",
            Step::Opens => "opening it",
            Step::Reads => "reading it",
        })
    }
}

impl Life {
    fn doing(&self) -> MutexGuard<'_, Doing> {
        self.doing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_wanted(&self) -> bool {
        self.is_wanted.load(Relaxed)
    }

    fn sign(&self, step: Step, now: Instant) {
        let mut doing = self.doing();
        (doing.step, doing.since, doing.is_said) = (step, now, false);
    }

    fn hangs(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.doing().since) >= HANGS
    }

    /// The step it hangs at, once.
    fn is_news(&self, now: Instant) -> Option<Step> {
        let hangs = self.hangs(now);
        let mut doing = self.doing();
        let is_new = hangs && !doing.is_said;
        doing.is_said |= is_new;
        is_new.then_some(doing.step)
    }
}

struct Shared {
    all: Mutex<All>,
    /// Something was asked, or a thread is done.
    bell: Condvar,
    disk: Box<dyn Disk>,
    now: Box<dyn Fn() -> Instant + Send + Sync>,
    sets: Box<dyn Fn() -> Result<OnlyReads, Refused> + Send + Sync>,
    log: Box<dyn Fn(&str) + Send + Sync>,
}

#[derive(Default)]
struct All {
    queue: VecDeque<Job>,
    running: Vec<Running>,
    is_closed: bool,
}

impl All {
    fn is_full(&self) -> bool {
        self.running.len() >= THREADS
    }

    /// Something hangs in this picked folder. Whatever else touched it now would only take another thread with it.
    fn is_stuck(&self, folder: &Folder, now: Instant) -> bool {
        let mut running = self.running.iter();
        running.any(|one| one.folder.is(folder) && one.life.hangs(now))
    }

    /// Files that were asked for in a folder that's stuck. A folder itself waits until it isn't.
    fn give_up(&mut self, now: Instant) -> Vec<Job> {
        let all = std::mem::take(&mut self.queue).into_iter();
        let is_over = |job: &Job| job.at.sort != Sort::Reads && self.is_stuck(&job.at.folder, now);
        let (over, stay): (Vec<Job>, Vec<Job>) = all.partition(is_over);
        self.queue = stay.into();
        over
    }

    /// The next one that may begin.
    fn next(&mut self, now: Instant) -> Option<Job> {
        if self.is_full() {
            return None;
        }
        let goes = |sort| {
            let mut running = self.running.iter();
            running.any(|one| one.sort == sort && !one.life.hangs(now))
        };
        let begins = |job: &Job| !goes(job.at.sort) && !self.is_stuck(&job.at.folder, now);
        let next = self.queue.iter().position(begins)?;
        self.queue.remove(next)
    }
}

impl Shared {
    fn all(&self) -> MutexGuard<'_, All> {
        self.all.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives every job a thread when it's its turn. This one never touches a disk, so it can't hang.
    fn starts_threads(self: &Arc<Shared>) {
        let mut all = self.all();
        while !all.is_closed {
            let now = (self.now)();
            let over = all.give_up(now);
            if !over.is_empty() {
                drop(all);
                for job in over {
                    if job.at.life.is_wanted() {
                        (job.does)(Err(Why::NotAnswering));
                    }
                    job.at.life.doing().is = Is::Over;
                }
                all = self.all();
                continue;
            }
            if let Some(job) = all.next(now) {
                job.at.life.sign(Step::Finds, now);
                job.at.life.doing().is = Is::Reading;
                all.running.push(job.at.clone());
                drop(all);
                self.start_one(job);
                all = self.all();
                continue;
            }
            let running = all.running.iter();
            let stuck: Vec<Step> = running.filter_map(|one| one.life.is_news(now)).collect();
            if !stuck.is_empty() {
                drop(all);
                for step in stuck {
                    let long = HANGS.as_secs();
                    (self.log)(&format!(
                        "a folder from the browser: no answer from the disk for {long} seconds, at {step}."
                    ));
                }
                all = self.all();
                continue;
            }
            all = match all.running.is_empty() {
                true => self.bell.wait(all).unwrap_or_else(PoisonError::into_inner),
                false => {
                    let waited = self.bell.wait_timeout(all, LOOKS);
                    waited.unwrap_or_else(PoisonError::into_inner).0
                }
            };
        }
    }

    fn start_one(self: &Arc<Shared>, job: Job) {
        let Job { at, does } = job;
        let life = at.life;
        // So that it can still be told if there's no thread for it.
        let does = Arc::new(Mutex::new(Some(does)));
        let takes = |does: &Mutex<Option<Does>>| {
            let mut does = does.lock().unwrap_or_else(PoisonError::into_inner);
            does.take()
        };
        let ends = Ends(self.clone(), life.clone());
        let (shared, its) = (self.clone(), does.clone());
        let work = move || {
            let _ends = ends;
            let Some(does) = takes(&its) else { return };
            let _ = system::gives_way(); // if it's refused it only gives way less
            match (shared.sets)() {
                Ok(only) => does(Ok(&Here {
                    shared: &shared,
                    life: &life,
                    _only: &only,
                })),
                Err(refused) => {
                    (shared.log)(&format!("no folder is read for the browser: {refused}."));
                    does(Err(Why::NotSafe));
                }
            }
        };
        let thread = thread::Builder::new().name("reads a folder".into());
        if let Err(e) = thread.spawn(work) {
            let number = said(e.raw_os_error());
            (self.log)(&format!(
                "no thread for a folder from the browser: {number}."
            ));
            if let Some(does) = takes(&does) {
                does(Err(Why::Failed));
            }
        }
    }
}

/// Makes room for the next one, also if a fault ended this thread.
struct Ends(Arc<Shared>, Arc<Life>);

impl Drop for Ends {
    fn drop(&mut self) {
        let Ends(shared, life) = self;
        life.doing().is = Is::Over;
        let mut all = shared.all();
        all.running.retain(|one| !Arc::ptr_eq(&one.life, life));
        drop(all);
        shared.bell.notify_all();
    }
}

/// What a thread that's set to only read has to do it with.
struct Here<'a> {
    shared: &'a Shared,
    life: &'a Life,
    /// Nothing is read without it.
    _only: &'a OnlyReads,
}

/// Something that couldn't be done. It has no path in it, so none can come out.
#[derive(Clone, Copy)]
struct Fault {
    step: Step,
    why: Why,
    number: Option<i32>,
}

impl Fault {
    fn not_picked(cant: Cant) -> Fault {
        match cant {
            Cant::Disk(e) => Fault::of(Step::Finds, &e),
            Cant::May(CantPick::NotThere) => Fault::new(Step::Finds, Why::Gone),
            Cant::May(why) => Fault::new(Step::Finds, Why::MayNot(why)),
        }
    }

    fn not_opened(not: NotOpened) -> Fault {
        match not {
            NotOpened::Failed(e) => Fault::of(Step::Opens, &e),
            NotOpened::OnlyOnline => Fault::new(Step::Opens, Why::OnlyOnline),
            NotOpened::NotThere | NotOpened::NotAFile | NotOpened::NotWhole => {
                Fault::new(Step::Opens, Why::Gone)
            }
        }
    }

    fn new(step: Step, why: Why) -> Fault {
        let number = None;
        Fault { step, why, number }
    }

    fn of(step: Step, e: &io::Error) -> Fault {
        /// `ENXIO` and `ENODEV`: the disk was unplugged.
        const UNPLUGGED: [i32; 2] = [6, 19];
        let number = e.raw_os_error();
        let why = match e.kind() {
            _ if number.is_some_and(|number| UNPLUGGED.contains(&number)) => Why::Gone,
            ErrorKind::NotFound | ErrorKind::NotADirectory => Why::Gone,
            ErrorKind::PermissionDenied => Why::NotAllowed,
            // What a thread gets that never fetches.
            ErrorKind::Deadlock => Why::OnlyOnline,
            ErrorKind::TimedOut
            | ErrorKind::NotConnected
            | ErrorKind::NetworkDown
            | ErrorKind::NetworkUnreachable
            | ErrorKind::HostUnreachable
            | ErrorKind::StaleNetworkFileHandle => Why::NotAnswering,
            _ => Why::Failed,
        };
        Fault { step, why, number }
    }
}

fn said(number: Option<i32>) -> String {
    match number {
        Some(number) => format!("number {number} from the system"),
        None => "no number from the system".into(),
    }
}

/// How often each went wrong in one reading, so that a thousand folders that aren't allowed are one line in the log.
#[derive(Default)]
struct Faults(BTreeMap<(Step, Option<i32>), usize>);

impl Faults {
    fn add(&mut self, fault: Fault) {
        *self.0.entry((fault.step, fault.number)).or_default() += 1;
    }

    fn say(&self, what: &str, log: &dyn Fn(&str)) {
        for ((step, number), times) in &self.0 {
            let number = said(*number);
            log(&format!(
                "{what} couldn't be read: {step} failed {times} times, with {number}."
            ));
        }
    }
}

/// What's in a folder that's being read, and handed over piece by piece.
struct Found<'a> {
    tells: &'a mut dyn FnMut(News),
    piece: Vec<Sound>,
    /// When the last piece was handed over.
    last: Instant,
    whole: Whole,
    /// Folders that weren't looked in yet, the last one first, and how deep each is.
    next: Vec<(Arc<Within>, usize)>,
    faults: Faults,
}

impl Found<'_> {
    fn hand_over(&mut self, now: Instant) {
        self.last = now;
        if !self.piece.is_empty() {
            (self.tells)(News::Sounds(std::mem::take(&mut self.piece)));
        }
    }
}

impl Here<'_> {
    /// Does something on the disk. Before and after it is a sign.
    fn does<T>(&self, step: Step, run: impl FnOnce(&dyn Disk) -> T) -> T {
        self.life.sign(step, (self.shared.now)());
        let went = run(&*self.shared.disk);
        self.life.sign(step, (self.shared.now)());
        went
    }

    fn finds(&self, path: &Path) -> Result<PathBuf, Fault> {
        let real = self.does(Step::Finds, |disk| disk.real(path));
        real.map_err(|e| Fault::of(Step::Finds, &e))
    }

    fn looks(&self, at: &Path) -> Result<Look, Fault> {
        let look = self.does(Step::Looks, |disk| disk.look(at));
        look.map_err(|e| Fault::of(Step::Looks, &e))
    }

    fn opens(&self, sound: &Sound) -> Result<File, Why> {
        let at = sound.folder.at().join(&sound.name);
        let open = self.does(Step::Opens, |disk| disk.open(&at));
        open.map_err(|not| self.not_a_file(Fault::not_opened(not)))
    }

    /// Says in the log that a file couldn't be read, and gives why.
    fn not_a_file(&self, fault: Fault) -> Why {
        let mut faults = Faults::default();
        faults.add(fault);
        faults.say("a file from the browser", &*self.shared.log);
        fault.why
    }

    /// The picked folder and all that's in it. None if nobody wants it any more.
    fn reads(&self, picked: &Folder, tells: &mut dyn FnMut(News)) -> Result<Option<Whole>, Why> {
        let mut found = Found {
            tells,
            piece: vec![],
            last: (self.shared.now)(),
            whole: Whole::default(),
            next: vec![],
            faults: Faults::default(),
        };
        let went = self.goes_through(picked, &mut found);
        if let Err(fault) = went {
            found.faults.add(fault);
        }
        let log = &*self.shared.log;
        found.faults.say("a folder from the browser", log);
        if !self.life.is_wanted() {
            return Ok(None);
        }
        found.hand_over((self.shared.now)());
        match went {
            Ok(()) => Ok(Some(found.whole)),
            Err(fault) => Err(fault.why),
        }
    }

    fn goes_through(&self, picked: &Folder, found: &mut Found) -> Result<(), Fault> {
        if !self.life.is_wanted() {
            return Ok(());
        }
        let its = picked.0.picked.as_ref();
        let its = its.ok_or(Fault::new(Step::Finds, Why::Gone))?;
        let real = self.does(Step::Finds, |disk| disk.may_be_read(its));
        let real = real.map_err(Fault::not_picked)?;
        let first = Within {
            name: real.file_name().unwrap_or_default().into(),
            is_in: IsIn::Disk(real.clone(), picked.clone()),
        };
        found.next.push((Arc::new(first), 0));
        while let Some((folder, deep)) = found.next.pop() {
            let went = self.one_folder(&folder, deep, found);
            if !self.life.is_wanted() || found.whole.only_the_first {
                break;
            }
            let Err(fault) = went else { continue };
            if deep == 0 {
                return Err(fault);
            }
            if fault.why == Why::Gone {
                self.looks(&real)?; // or the whole disk went
            }
            found.faults.add(fault);
            (found.tells)(News::CantRead(folder, fault.why));
        }
        Ok(())
    }

    /// What's in this folder itself.
    fn one_folder(
        &self,
        folder: &Arc<Within>,
        deep: usize,
        found: &mut Found,
    ) -> Result<(), Fault> {
        let at = folder.at();
        let look = self.looks(&at)?;
        if look.is != What::Folder {
            return Err(Fault::new(Step::Looks, Why::Gone));
        }
        if look.is_only_online {
            return Err(Fault::new(Step::Looks, Why::OnlyOnline));
        }
        let cant = |e: io::Error| Fault::of(Step::Lists, &e);
        let list = self.does(Step::Lists, |disk| disk.list(&at));
        let mut list = list.map_err(cant)?;
        // A link can have been put in its place in between, and would lead elsewhere.
        if self.finds(&at)? != at || self.looks(&at)?.which != look.which {
            return Err(Fault::new(Step::Looks, Why::Gone));
        }
        // All names first, so they can be put in order.
        let (mut songs, mut sounds, mut folders) = (vec![], vec![], vec![]);
        let mut are_too_many = false;
        while let Some(one) = self.does(Step::Lists, |_| list.next()) {
            if !self.life.is_wanted() {
                return Ok(());
            }
            let (name, is) = one.map_err(cant)?;
            if name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            match is {
                What::Link => found.whole.links += 1,
                What::File if ends_in(&name, SOUNDS) => sounds.push(name),
                // As it's written for every song, or it couldn't get another name later.
                What::Folder
                    if Path::new(&name)
                        .extension()
                        .is_some_and(|ends| ends == ENDS) =>
                {
                    songs.push(name);
                }
                What::Folder if !ends_in(&name, ONE_THING) => folders.push(name),
                _ => {}
            }
            // So that a folder with millions doesn't take the memory for all of them.
            if sounds.len() >= 2 * MOST_SOUNDS {
                order::sort(&mut sounds);
                sounds.truncate(MOST_SOUNDS);
                are_too_many = true;
            }
            if songs.len() > 2 * MOST_SONGS {
                break;
            }
        }
        if !self.finds_songs(folder, songs, found) {
            return Ok(());
        }
        order::sort(&mut sounds);
        for name in sounds {
            if !self.life.is_wanted() {
                return Ok(());
            }
            self.finds_sound(folder, name, found);
            if found.whole.only_the_first {
                return Ok(());
            }
            let now = (self.shared.now)();
            let long = now.saturating_duration_since(found.last);
            if found.piece.len() >= PIECE || long >= PIECE_TAKES {
                found.hand_over(now);
            }
        }
        // The next folder can take long to answer, such as while macOS asks about it.
        found.hand_over((self.shared.now)());
        if are_too_many {
            found.whole.only_the_first = true;
            return Ok(());
        }
        order::sort(&mut folders);
        let mut inside = vec![];
        for name in folders {
            if !self.life.is_wanted() {
                return Ok(());
            }
            inside.extend(self.finds_folder(folder, deep, name, found));
        }
        found.next.extend(inside.into_iter().rev());
        Ok(())
    }

    /// Hands over the songs right in this folder. Whether to go on after that.
    fn finds_songs(&self, folder: &Arc<Within>, names: Vec<OsString>, found: &mut Found) -> bool {
        let mut songs = vec![];
        for name in names {
            if !self.life.is_wanted() {
                return false;
            }
            match self.looks(&folder.at().join(&name)) {
                Ok(look) if look.is_hidden || look.is != What::Folder => {}
                Ok(_) if found.whole.songs == MOST_SONGS => {
                    found.whole.only_the_first = true;
                    break;
                }
                Ok(_) => {
                    found.whole.songs += 1;
                    songs.push(FoundSong {
                        name,
                        folder: folder.clone(),
                    });
                }
                // It went meanwhile.
                Err(fault) if fault.why == Why::Gone => {}
                Err(fault) => found.faults.add(fault),
            }
        }
        if !songs.is_empty() {
            (found.tells)(News::Songs(songs));
        }
        !found.whole.only_the_first
    }

    fn finds_sound(&self, folder: &Arc<Within>, name: OsString, found: &mut Found) {
        let look = match self.looks(&folder.at().join(&name)) {
            Ok(look) => look,
            Err(fault) => {
                // Unless it only went meanwhile.
                if fault.why != Why::Gone {
                    found.faults.add(fault);
                }
                return;
            }
        };
        if look.is_hidden || look.is != What::File {
            return;
        }
        if found.whole.sounds == MOST_SOUNDS {
            found.whole.only_the_first = true;
            return;
        }
        found.whole.sounds += 1;
        found.piece.push(Sound {
            name,
            folder: folder.clone(),
            is_only_online: look.is_only_online,
        });
    }

    /// The folder and how deep it is, if it's to be looked through.
    fn finds_folder(
        &self,
        folder: &Arc<Within>,
        deep: usize,
        name: OsString,
        found: &mut Found,
    ) -> Option<(Arc<Within>, usize)> {
        let look = self.looks(&folder.at().join(&name));
        let is_in = IsIn::Folder(folder.clone());
        let one = Arc::new(Within { name, is_in });
        match look {
            Ok(look) if look.is_hidden || look.is != What::Folder => None,
            Ok(_) if deep == DEEPEST => {
                found.whole.too_deep += 1;
                None
            }
            Ok(_) => Some((one, deep + 1)),
            // It went meanwhile.
            Err(fault) if fault.why == Why::Gone => None,
            Err(fault) => {
                found.faults.add(fault);
                (found.tells)(News::CantRead(one, fault.why));
                None
            }
        }
    }
}

fn ends_in(name: &OsStr, ends: &[&str]) -> bool {
    let its = Path::new(name).extension();
    its.is_some_and(|its| ends.iter().any(|end| its.eq_ignore_ascii_case(end)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Folder,
    File,
    Link,
    Other,
}

impl From<fs::FileType> for What {
    fn from(is: fs::FileType) -> What {
        match is {
            _ if is.is_symlink() => What::Link,
            _ if is.is_dir() => What::Folder,
            _ if is.is_file() => What::File,
            _ => What::Other,
        }
    }
}

struct Look {
    is: What,
    is_only_online: bool,
    is_hidden: bool,
    /// Which one it is, whatever its path.
    which: (u64, u64),
    /// How long it is.
    bytes: u64,
}

type List = Box<dyn Iterator<Item = io::Result<(OsString, What)>>>;

/// All that's ever done on a disk here. A test puts another in its place.
trait Disk: Send + Sync {
    /// Where a picked folder really is, if it's still one that may be looked through.
    fn may_be_read(&self, picked: &ToBrowse) -> Result<PathBuf, Cant>;
    /// Where it really is, with every link worked out.
    fn real(&self, path: &Path) -> io::Result<PathBuf>;
    /// A link is looked at itself.
    fn look(&self, at: &Path) -> io::Result<Look>;
    /// Whether that's really where it is, and it isn't the other app's.
    fn is_ours(&self, at: &Path) -> bool {
        folders::ours(at).is_ok_and(|real| real == at)
    }
    fn list(&self, at: &Path) -> io::Result<List>;
    /// Only to read.
    fn open(&self, at: &Path) -> Result<File, NotOpened>;
    fn read(&self, file: &mut File, into: &mut [u8]) -> io::Result<usize> {
        file.read(into)
    }
}

struct Real;

impl Disk for Real {
    fn may_be_read(&self, picked: &ToBrowse) -> Result<PathBuf, Cant> {
        picked.may_be_read()
    }

    fn real(&self, path: &Path) -> io::Result<PathBuf> {
        folders::really(path)
    }

    fn look(&self, at: &Path) -> io::Result<Look> {
        let seen = fs::symlink_metadata(at)?;
        Ok(Look {
            is: seen.file_type().into(),
            is_only_online: folders::is_only_online(&seen),
            is_hidden: is_hidden(&seen),
            which: (seen.dev(), seen.ino()),
            bytes: seen.len(),
        })
    }

    fn list(&self, at: &Path) -> io::Result<List> {
        let list = fs::read_dir(at)?;
        Ok(Box::new(list.map(|one| {
            let one = one?;
            Ok((one.file_name(), one.file_type()?.into()))
        })))
    }

    fn open(&self, at: &Path) -> Result<File, NotOpened> {
        folders::open_found(at)
    }
}

/// The Finder doesn't show it.
#[cfg(target_os = "macos")]
fn is_hidden(seen: &fs::Metadata) -> bool {
    /// `UF_HIDDEN` in the Mac's own `sys/stat.h`.
    const HIDDEN: u32 = 0x8000;
    std::os::macos::fs::MetadataExt::st_flags(seen) & HIDDEN != 0
}

#[cfg(not(target_os = "macos"))]
fn is_hidden(_: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
pub(crate) mod tests;

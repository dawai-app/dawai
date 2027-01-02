//! Real files in a made-up folder, and a pretend disk for what a real one doesn't do when it's asked: hang, say no, or have
//! 50,000 files. The clock is the test's own, so nothing here waits for time to pass.
use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicU32, AtomicUsize};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::SystemTime;

/// Only so that a test that's wrong ends.
const LONG: Duration = Duration::from_secs(30);

/// A folder of the test's own, gone again after it.
pub struct Place(PathBuf);

impl Place {
    pub fn new() -> Place {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Relaxed);
        let name = format!("library-{}-{next}", std::process::id());
        // The system's own folder for such things can be behind a link.
        let at = fs::canonicalize(std::env::temp_dir()).unwrap().join(name);
        fs::create_dir_all(at.join("Sounds")).unwrap();
        Place(at)
    }

    pub fn sounds(&self) -> PathBuf {
        self.0.join("Sounds")
    }

    pub fn puts(&self, name: &str) {
        let at = self.sounds().join(name);
        fs::create_dir_all(at.parent().unwrap()).unwrap();
        fs::write(&at, format!("this is {name}")).unwrap();
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// What came of reading a folder.
#[derive(Default)]
struct Came {
    sounds: Vec<Sound>,
    pieces: usize,
    cant: Vec<(String, Why)>,
    end: Option<Result<Whole, Why>>,
}

impl Came {
    /// `Kit/kick.wav`, from the picked folder on.
    fn names(&self) -> Vec<String> {
        let mut all: Vec<String> = self.sounds.iter().map(called).collect();
        all.sort();
        all
    }
}

fn called(sound: &Sound) -> String {
    let mut name = sound.name();
    let mut folder = sound.folder();
    while let Some(up) = folder.is_in() {
        name = format!("{}/{name}", folder.name());
        folder = up;
    }
    name
}

/// All that comes until it's over.
fn all_of(news: &Receiver<News>) -> Came {
    let mut came = Came::default();
    loop {
        match news.recv_timeout(LONG) {
            Ok(News::Songs(_)) => {}
            Ok(News::Sounds(sounds)) => {
                came.pieces += 1;
                came.sounds.extend(sounds);
            }
            Ok(News::CantRead(folder, why)) => came.cant.push((folder.name(), why)),
            Ok(News::Done(whole)) => came.end = Some(Ok(whole)),
            Ok(News::Cant(why)) => came.end = Some(Err(why)),
            Err(RecvTimeoutError::Disconnected) => return came,
            Err(RecvTimeoutError::Timeout) => panic!("nothing came"),
        }
    }
}

/// One that was picked, with nobody's home near it.
fn picked(path: &Path) -> Folder {
    Folder::of(&Arc::new(ToBrowse::of(path, Path::new("/usr"))))
}

fn read(library: &Library, folder: &Folder) -> (Asked, Receiver<News>) {
    let (tells, news) = channel();
    let asked = library.read(folder, move |one| drop(tells.send(one)));
    (asked.unwrap(), news)
}

fn reads(library: &Library, folder: &Path) -> Came {
    let (_asked, news) = read(library, &picked(folder));
    all_of(&news)
}

/// Opens it, and gives what's in it, or why not.
fn content(library: &Library, sound: &Sound) -> Result<String, Why> {
    let (tells, told) = channel();
    let _asked = library.open(sound, move |open| {
        let went = open.map(|mut open| {
            // What it opens refuses a write.
            assert!(open.file.write(b"x").is_err() && open.file.set_len(0).is_err());
            assert!(open.goes_on());
            io::read_to_string(open.file).unwrap()
        });
        tells.send(went).unwrap();
    });
    told.recv_timeout(LONG).unwrap()
}

/// Everything in a folder, by its path: what's in it, its rights and when it was changed. Beside that, when it was last read.
pub type Tree = (Vec<(PathBuf, Vec<u8>, u32, SystemTime)>, Vec<SystemTime>);

/// Looking changes when something was last read, so that's put back here.
pub fn tree(at: &Path) -> Tree {
    let mut to_go = vec![at.to_path_buf()];
    let (mut all, mut read) = (vec![], vec![]);
    while let Some(at) = to_go.pop() {
        let seen = fs::symlink_metadata(&at).unwrap();
        let mut content = vec![];
        if seen.is_symlink() {
            content = fs::read_link(&at)
                .unwrap()
                .into_os_string()
                .into_encoded_bytes();
        } else if seen.is_dir() {
            let inside = fs::read_dir(&at).unwrap();
            let mut inside: Vec<PathBuf> = inside.map(|one| one.unwrap().path()).collect();
            inside.sort();
            to_go.extend(inside);
            was_read(&at, seen.accessed().unwrap());
        } else {
            content = fs::read(&at).unwrap();
            was_read(&at, seen.accessed().unwrap());
        }
        let mode = seen.permissions().mode();
        all.push((at, content, mode, seen.modified().unwrap()));
        read.push(seen.accessed().unwrap());
    }
    (all, read)
}

fn was_read(at: &Path, when: SystemTime) {
    let times = fs::FileTimes::new().set_accessed(when);
    File::open(at).unwrap().set_times(times).unwrap();
}

#[test]
fn it_finds_the_sounds_and_changes_nothing() {
    let place = Place::new();
    for name in [
        "a.wav",
        "B.AIFF",
        "Kit/kick.flac",
        "Kit/Deep/hat.Mp3",
        "Kit/Deep/voice.m4a",
        "Kit/notes.txt",
        ".hidden.wav",
        ".git/in.wav",
        "Song.dawai/samples/in.wav",
        "Photos.photoslibrary/in.wav",
    ] {
        place.puts(name);
    }
    fs::write(place.0.join("outside.wav"), "outside").unwrap();
    symlink("../outside.wav", place.sounds().join("link.wav")).unwrap();
    symlink("..", place.sounds().join("Kit/round")).unwrap();
    let folder = fs::create_dir(place.sounds().join("folder.wav"));
    folder.unwrap();
    // Some disks only write that something was read if it wasn't since the last change.
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    for (at, ..) in tree(&place.0).0 {
        if !at.is_symlink() {
            was_read(&at, long_ago);
        }
    }
    let before = tree(&place.0);

    let library = Library::start().unwrap();
    let came = reads(&library, &place.sounds());
    let names = [
        "B.AIFF",
        "Kit/Deep/hat.Mp3",
        "Kit/Deep/voice.m4a",
        "Kit/kick.flac",
        "a.wav",
    ];
    assert_eq!(came.names(), names);
    let whole = Whole {
        sounds: 5,
        songs: 1,
        links: 2,
        ..Whole::default()
    };
    assert_eq!((came.end, came.cant), (Some(Ok(whole)), vec![]));
    for sound in &came.sounds {
        let name = called(sound);
        assert_eq!(content(&library, sound), Ok(format!("this is {name}")));
    }

    let after = tree(&place.0);
    assert_eq!(after.0, before.0);
    // Only macOS can be told to leave this alone.
    if cfg!(target_os = "macos") {
        assert_eq!(after.1, before.1, "it changed when something was last read");
        let one = place.sounds().join("a.wav");
        fs::read(&one).unwrap();
        let now = fs::metadata(&one).unwrap().accessed().unwrap();
        assert_ne!(
            now, long_ago,
            "this disk never changes it, so this shows nothing"
        );
    }
}

#[test]
fn they_come_in_the_order_they_are_shown() {
    let place = Place::new();
    let right = [
        "Kick 2.wav",
        "kick 10.wav",
        "Voice.wav",
        "Drums 2/b.wav",
        "Drums 2/Old/a.wav",
        "Drums 10/a.wav",
        "voices/1.wav",
    ];
    for name in right.iter().rev() {
        place.puts(name);
    }
    let came = reads(&Library::start().unwrap(), &place.sounds());
    let names: Vec<String> = came.sounds.iter().map(called).collect();
    assert_eq!(names, right);
}

#[test]
fn what_has_become_a_link_leads_nowhere() {
    let place = Place::new();
    place.puts("Kit/kick.wav");
    let library = Library::start().unwrap();
    let came = reads(&library, &place.sounds());
    fs::rename(place.sounds().join("Kit"), place.0.join("Kit")).unwrap();
    symlink("../Kit", place.sounds().join("Kit")).unwrap();
    assert_eq!(content(&library, &came.sounds[0]), Err(Why::Gone));
    // The picked one too: nobody picked what it leads to now.
    fs::rename(place.sounds(), place.0.join("Moved")).unwrap();
    symlink("Moved", place.sounds()).unwrap();
    assert_eq!(reads(&library, &place.sounds()).end, Some(Err(Why::Gone)));
    fs::remove_file(place.sounds()).unwrap();
    fs::rename(place.0.join("Moved"), place.sounds()).unwrap();
    fs::remove_dir_all(place.sounds()).unwrap();
    assert_eq!(reads(&library, &place.sounds()).end, Some(Err(Why::Gone)));
}

/// A disk where everything can happen. What's where goes by the name: `/many` has 60,000 sounds, `/deep` a folder in a folder
/// and so on, `/top` has a sound and a folder that's stuck, `/no` isn't allowed, and `/stuck…` doesn't answer until it's let go.
/// The files of `/half` don't either, and `/fault` ends whoever lists it. The one of `/halfway` is a real file, and the disk hangs
/// while it's read. Anything else has one sound.
#[derive(Clone, Default)]
pub struct Pretend(Arc<Pretends>);

#[derive(Default)]
struct Pretends {
    asked: AtomicUsize,
    /// How many are stuck in it now.
    stuck: AtomicUsize,
    lets_go: Mutex<bool>,
    bell: Condvar,
    /// What's in `/halfway`, and how often it was read.
    halfway: Mutex<PathBuf>,
    reads: AtomicUsize,
}

impl Pretend {
    pub fn asked(&self) -> usize {
        self.0.asked.load(Relaxed)
    }

    pub fn stuck(&self) -> usize {
        self.0.stuck.load(Relaxed)
    }

    fn hangs(&self) {
        self.0.stuck.fetch_add(1, Relaxed);
        let lets_go = self.0.lets_go.lock().unwrap();
        drop(
            self.0
                .bell
                .wait_while(lets_go, |lets_go| !*lets_go)
                .unwrap(),
        );
        self.0.stuck.fetch_sub(1, Relaxed);
    }

    fn touched(&self, at: &Path) -> io::Result<()> {
        self.0.asked.fetch_add(1, Relaxed);
        let name = at.to_str().unwrap();
        if name.contains("/stuck") {
            self.hangs();
        }
        match name.contains("/no") {
            true => Err(io::Error::from_raw_os_error(1)),
            false => Ok(()),
        }
    }

    pub fn has_halfway(&self, real: &Path) {
        *self.0.halfway.lock().unwrap() = real.into();
    }

    pub fn lets_go(&self) {
        *self.0.lets_go.lock().unwrap() = true;
        self.0.bell.notify_all();
    }
}

impl Disk for Pretend {
    fn may_be_read(&self, picked: &ToBrowse) -> Result<PathBuf, Cant> {
        self.touched(picked.path())?;
        Ok(picked.path().into())
    }

    fn real(&self, path: &Path) -> io::Result<PathBuf> {
        self.touched(path)?;
        Ok(path.into())
    }

    fn look(&self, at: &Path) -> io::Result<Look> {
        self.touched(at)?;
        let is_file = at.extension().is_some();
        Ok(Look {
            is: if is_file { What::File } else { What::Folder },
            is_only_online: at.to_str().unwrap().contains("online"),
            is_hidden: false,
            which: (1, 1),
            bytes: 1,
        })
    }

    fn list(&self, at: &Path) -> io::Result<List> {
        self.touched(at)?;
        let file = |n: usize| Ok((format!("secret {n}.wav").into(), What::File));
        let folder = |name: &str| Ok((name.into(), What::Folder));
        Ok(match at.to_str().unwrap() {
            "/fault" => panic!("only a test"),
            "/top" => Box::new([folder("stuck"), file(1)].into_iter()),
            "/many" => Box::new((0..60_000).map(file)),
            "/mixed" => {
                Box::new([folder("no 1"), folder("no 2"), folder("online"), file(1)].into_iter())
            }
            deep if deep.starts_with("/deep") => Box::new([folder("in"), file(1)].into_iter()),
            _ => Box::new([file(1)].into_iter()),
        })
    }

    fn open(&self, at: &Path) -> Result<File, NotOpened> {
        self.touched(at).map_err(NotOpened::Failed)?;
        if at.starts_with("/half") {
            self.hangs();
        }
        if at.starts_with("/halfway") {
            let real = self.0.halfway.lock().unwrap().clone();
            return File::open(real).map_err(NotOpened::Failed);
        }
        Err(NotOpened::OnlyOnline)
    }

    fn read(&self, file: &mut File, into: &mut [u8]) -> io::Result<usize> {
        if self.0.reads.fetch_add(1, Relaxed) == 3 {
            self.hangs();
        }
        file.read(into)
    }
}

/// A library on a pretend disk, with a clock of its own, and what it wrote in the log.
pub struct Try {
    pub library: Library,
    pub disk: Pretend,
    later: Arc<Mutex<Duration>>,
    log: Arc<Mutex<Vec<String>>>,
}

impl Try {
    pub fn new() -> Try {
        Try::with(system::only_reads)
    }

    fn with(sets: fn() -> Result<OnlyReads, Refused>) -> Try {
        let disk = Pretend::default();
        let (later, log) = (
            Arc::<Mutex<Duration>>::default(),
            Arc::<Mutex<Vec<String>>>::default(),
        );
        let (clock, writes, began) = (later.clone(), log.clone(), Instant::now());
        let library = Library::with(Shared {
            all: Mutex::default(),
            bell: Condvar::new(),
            disk: Box::new(disk.clone()),
            now: Box::new(move || began + *clock.lock().unwrap()),
            sets: Box::new(sets),
            log: Box::new(move |line| writes.lock().unwrap().push(line.into())),
        });
        let library = library.unwrap();
        Try {
            library,
            disk,
            later,
            log,
        }
    }

    pub fn passes(&self, seconds: u64) {
        *self.later.lock().unwrap() += Duration::from_secs(seconds);
        self.library.0.bell.notify_all();
    }

    pub fn log(&self) -> String {
        self.log.lock().unwrap().join("\n")
    }
}

/// For what another thread is about to do.
pub fn until(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < LONG, "never: {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn of_very_many_the_first_are_listed_in_pieces() {
    let tries = Try::new();
    let came = reads(&tries.library, Path::new("/many"));
    let whole = came.end.unwrap().unwrap();
    assert_eq!((whole.sounds, whole.only_the_first), (MOST_SOUNDS, true));
    assert_eq!(came.sounds.len(), MOST_SOUNDS);
    assert_eq!(came.pieces, MOST_SOUNDS / PIECE);
}

#[test]
fn it_looks_only_so_deep() {
    let tries = Try::new();
    let came = reads(&tries.library, Path::new("/deep"));
    let whole = came.end.unwrap().unwrap();
    assert_eq!((whole.sounds, whole.too_deep), (DEEPEST + 1, 1));
}

#[test]
fn what_cant_be_read_says_why_and_the_log_has_no_name() {
    let tries = Try::new();
    let came = reads(&tries.library, Path::new("/no"));
    assert_eq!(came.end, Some(Err(Why::NotAllowed)));
    assert_eq!(
        reads(&tries.library, Path::new("/online")).end,
        Some(Err(Why::OnlyOnline))
    );
    let log = tries.log();
    assert!(
        log.contains("finding where it is failed 1 times, with number 1 from the system"),
        "{log}"
    );

    let came = reads(&tries.library, Path::new("/mixed"));
    let cant = [
        ("no 1", Why::NotAllowed),
        ("no 2", Why::NotAllowed),
        ("online", Why::OnlyOnline),
    ];
    assert_eq!(came.cant, cant.map(|(name, why)| (name.to_string(), why)));
    assert_eq!(came.names(), ["secret 1.wav"]);
    assert_eq!(
        content(&tries.library, &came.sounds[0]),
        Err(Why::OnlyOnline)
    );
    let log = tries.log();
    assert!(
        log.contains("looking at it failed 2 times, with number 1 from the system"),
        "{log}"
    );
    for secret in ["secret", "mixed", "/no", "no 1", "/"] {
        assert!(!log.contains(secret), "{secret} is in the log: {log}");
    }
}

#[test]
fn if_macos_refuses_nothing_is_read() {
    let tries = Try::with(|| {
        let what = "never fetch what's only online";
        let number = Some(22);
        Err(Refused { what, number })
    });
    let came = reads(&tries.library, Path::new("/one"));
    assert_eq!(came.end, Some(Err(Why::NotSafe)));
    assert!(came.sounds.is_empty());
    assert_eq!(tries.disk.0.asked.load(Relaxed), 0);
    assert!(tries.log().contains("number 22"), "{}", tries.log());
}

#[test]
fn a_disk_that_hangs_holds_up_nobody() {
    let tries = Try::new();
    let stuck = picked(Path::new("/stuck 0"));
    let (asked, news) = read(&tries.library, &stuck);
    until("it's stuck", || tries.disk.0.stuck.load(Relaxed) == 1);
    let (next, next_news) = read(&tries.library, &picked(Path::new("/good")));
    assert_eq!((asked.state(), next.state()), (State::Reads, State::Waits));
    tries.passes(3);
    assert_eq!((asked.state(), next.state()), (State::Quiet, State::Waits));
    // After ten seconds another thread takes the others.
    tries.passes(8);
    assert_eq!(asked.state(), State::NotAnswering);
    assert_eq!(all_of(&next_news).names(), ["secret 1.wav"]);
    until("it's over", || next.state() == State::Over);
    assert!(
        tries.library.read(&stuck, |_| {}).is_err(),
        "it's tried again"
    );
    until("the log has it", || {
        tries
            .log()
            .contains("for 10 seconds, at finding where it is")
    });

    // Four at most.
    let more = [1, 2, 3].map(|n| {
        let more = read(&tries.library, &picked(Path::new(&format!("/stuck {n}"))));
        until("it's stuck too", || {
            tries.disk.0.stuck.load(Relaxed) == n + 1
        });
        tries.passes(11);
        more
    });
    let (last, last_news) = read(&tries.library, &picked(Path::new("/good")));
    assert_eq!(last.state(), State::OthersHang);
    assert_eq!(tries.library.0.all().running.len(), THREADS);

    // It comes back, and all of it goes on.
    tries.disk.lets_go();
    assert_eq!(all_of(&last_news).names(), ["secret 1.wav"]);
    assert_eq!(all_of(&news).names(), ["secret 1.wav"]);
    for (_asked, news) in &more {
        assert_eq!(all_of(news).names(), ["secret 1.wav"]);
    }
    let (_again, news) = read(&tries.library, &stuck);
    assert!(all_of(&news).end.unwrap().is_ok());
}

#[test]
fn what_was_found_shows_while_the_next_folder_hangs() {
    let tries = Try::new();
    let (_asked, news) = read(&tries.library, &picked(Path::new("/top")));
    let first = news.recv_timeout(LONG);
    assert!(matches!(first, Ok(News::Sounds(sounds)) if sounds.len() == 1));
    tries.disk.lets_go();
}

#[test]
fn files_in_a_stuck_folder_take_one_thread_and_no_more() {
    let tries = Try::new();
    let one = |folder: &str| reads(&tries.library, Path::new(folder)).sounds.remove(0);
    let (half, good) = (one("/half"), one("/good"));
    let opens = |sound: &Sound| {
        let (tells, told) = channel();
        let says = move |open: Result<Open, Why>| drop(tells.send(open.err()));
        (tries.library.open(sound, says), told)
    };
    let (_first, first) = opens(&half);
    until("it's stuck", || tries.disk.stuck() == 1);
    let ((_a, second), (_b, other)) = (opens(&half), opens(&good));
    // Someone wants to know how long that one is, which doesn't wait for a sound that's opened.
    let (tells, looked) = channel();
    let looks = move |open: Result<Open, Why>| drop(tells.send(open.err()));
    let _looks = tries.library.look_in(&good, looks);
    assert_eq!(looked.recv_timeout(LONG), Ok(Some(Why::OnlyOnline)));
    // Or that one would seem to hang too, if the clock moves on while it's just ending.
    until("only one is left", || {
        tries.library.0.all().running.len() == 1
    });
    tries.passes(11);
    assert_eq!(second.recv_timeout(LONG), Ok(Some(Why::NotAnswering)));
    assert_eq!(other.recv_timeout(LONG), Ok(Some(Why::OnlyOnline)));
    let (_third, third) = opens(&half);
    assert_eq!(third.recv_timeout(LONG), Ok(Some(Why::NotAnswering)));
    assert_eq!(tries.disk.stuck(), 1);
    // To read the folder itself waits, and goes on once the disk is back.
    let (again, news) = read(&tries.library, half.folder().picked());
    assert_eq!(again.state(), State::NotAnswering);
    tries.disk.lets_go();
    assert_eq!(first.recv_timeout(LONG), Ok(Some(Why::OnlyOnline)));
    assert!(all_of(&news).end.unwrap().is_ok());
}

#[test]
fn letting_go_of_it_all_waits_for_no_disk() {
    let tries = Try::new();
    let (asked, news) = read(&tries.library, &picked(Path::new("/stuck")));
    until("it's stuck", || tries.disk.0.stuck.load(Relaxed) == 1);
    let disk = tries.disk.clone();
    drop(asked);
    drop(tries);
    assert_eq!(disk.0.stuck.load(Relaxed), 1, "it had come back");
    // Nobody wants it any more, so nothing comes of it when the disk is back.
    disk.lets_go();
    let came = all_of(&news);
    assert!(came.sounds.is_empty() && came.end.is_none());
}

/// Whoever adds a line that touches a disk in another way has to say so here.
#[test]
fn it_only_lists_looks_and_opens() {
    let own = concat!(include_str!("../library.rs"), include_str!("inside.rs"));
    let uses = |what: &str| -> Vec<&str> {
        let after = own.split(what).skip(1);
        let mut all: Vec<&str> = after
            .map(|rest| {
                rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                    .next()
                    .unwrap()
            })
            .collect();
        all.sort();
        all.dedup();
        all
    };
    assert_eq!(
        uses("fs::"),
        [
            "",
            "File",
            "FileType",
            "Metadata",
            "MetadataExt",
            "read_dir",
            "symlink_metadata"
        ]
    );
    assert_eq!(
        uses("folders::"),
        [
            "",
            "NotOpened",
            "is_only_online",
            "open_found",
            "ours",
            "really"
        ]
    );
    assert_eq!(uses("File::"), Vec::<&str>::new());
    assert!(!own.contains("OpenOptions") && !own.contains("Command"));
}

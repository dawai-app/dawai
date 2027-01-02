use super::*;
use song::{By, Id, Song, Step, Value, Who};
use sound_files::NewWav;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicU32;
use std::thread::sleep;

/// A folder of recordings, a song that uses some of them, and what reads them.
struct Desk {
    folder: PathBuf,
    song: Song,
    reader: Reader,
    memory: Memory,
}

const RATE: u32 = 48_000;

fn finds(folder: &Path) -> impl Fn(&str) -> Result<Option<PathBuf>, String> + Send + use<> {
    let folder = folder.to_path_buf();
    move |file| match file {
        "other.wav" => Err("This isn't the recording the song had.".into()),
        file => Ok(Some(folder.join(file)).filter(|path| path.exists())),
    }
}

fn find_in(folder: &Path) -> Find {
    Find::once(finds(folder))
}

impl Desk {
    fn new(limit: u64) -> Desk {
        Desk::with(limit, find_in)
    }

    fn with(limit: u64, find: impl FnOnce(&Path) -> Find) -> Desk {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("dawai-recordings-{}-{n}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        fs::create_dir_all(&folder).unwrap();
        let memory = Memory::new(limit);
        let reader = Reader::start(memory.clone(), find(&folder)).unwrap();
        Desk {
            folder,
            song: Song::new(translator::nodes()),
            reader,
            memory,
        }
    }

    /// A file with this many frames, each side of its own.
    fn file(&self, name: &str, frames: usize) {
        let mut wav = NewWav::create(&self.folder.join(name), RATE).unwrap();
        wav.add(&vec![[0.5, -0.25]; frames]).unwrap();
        wav.finish().unwrap();
    }

    fn edit(&mut self, steps: Vec<Step>) {
        let by = By::new(&Who::new("p1"), 0, 1);
        self.song.edit(steps, by).unwrap();
        self.reader.needs(&self.used());
    }

    fn used(&self) -> Vec<String> {
        let song = self.song.records();
        used(song, song, BTreeSet::new())
    }

    fn sample(&mut self, file: &str, frames: i64) -> Id {
        let sample = self.song.new_id(Kind::Sample);
        let fields = [
            ("name", Value::from(format!("{sample} of it").as_str())),
            ("file", file.into()),
            ("rate", i64::from(RATE).into()),
            ("frames", frames.into()),
            ("channels", 2i64.into()),
        ];
        self.edit(vec![Step::make(sample, fields)]);
        sample
    }

    /// Waits for this many to be done, whatever came of them, and gives those that were read.
    fn arrive(&mut self, done: usize) -> Vec<Arrived> {
        let mut all = vec![];
        for _ in 0..done {
            let one = self.reader.read.recv().unwrap();
            all.extend(self.reader.is_done(one).and_then(Result::ok));
        }
        all
    }

    fn state(&self, file: &str) -> &State {
        &self.reader.states()[file]
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// What stands there looks the same before and after, so nobody would look again.
#[test]
fn one_thats_moved_between_finding_and_opening_it_arrives() {
    let moves = |folder: &Path| {
        let (folder, asked) = (folder.to_path_buf(), AtomicU32::new(0));
        Find::once(move |file| {
            let lies_in = match asked.fetch_add(1, Ordering::Relaxed) {
                0 => folder.join("before"),
                _ => folder.clone(),
            };
            Ok(Some(lies_in.join(file)))
        })
    };
    let mut desk = Desk::with(1 << 30, moves);
    desk.file("kick.wav", 1000);
    desk.sample("kick.wav", 1000);
    assert_eq!(desk.arrive(1).len(), 1);
    assert_eq!(*desk.state("kick.wav"), State::Loaded);
    // One that's nowhere is still missing.
    desk.sample("gone.wav", 1000);
    assert_eq!(desk.arrive(1).len(), 0);
    assert_eq!(*desk.state("gone.wav"), State::Missing);
}

#[test]
fn a_recording_arrives_and_what_cannot_be_had_says_why() {
    let mut desk = Desk::new(1 << 30);
    desk.file("kick.wav", 1000);
    fs::write(desk.folder.join("notes.wav"), "this is text").unwrap();
    desk.sample("kick.wav", 1000);
    desk.sample("gone.wav", 1000);
    desk.sample("notes.wav", 1000);
    desk.sample("other.wav", 1000);
    // The same file is read once, and an edit about something else asks for nothing.
    desk.sample("kick.wav", 1000);
    let arrived = desk.arrive(4);
    let [kick] = &arrived[..] else {
        panic!("{} arrived", arrived.len());
    };
    assert_eq!((kick.file.as_str(), kick.rate), ("kick.wav", RATE));
    assert_eq!(kick.sound[..], [[0.5, -0.25]; 1000]);
    assert_eq!(*desk.state("kick.wav"), State::Loaded);
    assert_eq!(*desk.state("gone.wav"), State::Missing);
    let why = desk.state("notes.wav").to_string();
    assert!(
        why.starts_with("can't be read: This isn't a sound file"),
        "{why}"
    );
    let why = desk.state("other.wav").to_string();
    assert_eq!(why, "can't be read: This isn't the recording the song had.");
    assert_eq!(desk.memory.used(), 8000);
    // Each of the four was asked for once, so there's nothing more to come.
    assert!(!desk.reader.is_reading());
}

/// A file that takes as long as it likes to be found.
#[test]
fn nothing_waits_for_a_slow_one() {
    let (go, waits) = channel::<()>();
    let mut desk = Desk::with(1 << 30, |folder| {
        let find = finds(folder);
        Find::once(move |file| {
            waits.recv().unwrap();
            find(file)
        })
    });
    desk.file("kick.wav", 10);
    desk.file("snare.wav", 10);
    desk.sample("kick.wav", 10);
    desk.sample("snare.wav", 10);
    // If any of this waited for it, the test would never end.
    assert!(desk.reader.arrived().is_empty());
    assert_eq!(*desk.state("kick.wav"), State::Loading);
    go.send(()).unwrap();
    assert_eq!(desk.arrive(1)[0].file, "kick.wav");
    assert_eq!(*desk.state("snare.wav"), State::Loading);
    go.send(()).unwrap();
    assert_eq!(desk.arrive(1)[0].file, "snare.wav");
}

#[test]
fn one_that_does_not_fit_leaves_room_for_the_rest() {
    // Room for 1,000 frames.
    let mut desk = Desk::new(8000);
    desk.file("one.wav", 600);
    desk.file("long.wav", 401);
    desk.file("two.wav", 400);
    desk.sample("one.wav", 600);
    desk.sample("long.wav", 401);
    desk.sample("two.wav", 400);
    let arrived = desk.arrive(3);
    let names: Vec<&str> = arrived.iter().map(|one| one.file.as_str()).collect();
    assert_eq!(names, ["one.wav", "two.wav"]);
    let doesnt = State::DoesntFit(Full {
        needs: 401 * 8,
        used: 600 * 8,
        limit: 8000,
    });
    assert_eq!(*desk.state("long.wav"), doesnt);
    assert_eq!(desk.memory.used(), 8000);
}

/// Nobody has to ask again. It's told only once that it doesn't fit.
#[test]
fn one_that_did_not_fit_comes_once_there_is_room() {
    let often = Duration::from_millis(2);
    let mut desk = Desk::with(8000, |folder| find_in(folder).looking_every(often, often));
    for (file, frames) in [("one.wav", 600), ("two.wav", 500)] {
        desk.file(file, frames as usize);
        desk.sample(file, frames);
    }
    let one = desk.arrive(2).remove(0);
    assert!(matches!(desk.state("two.wav"), State::DoesntFit(_)));
    sleep(often * 10);
    assert!(desk.reader.arrived().is_empty());
    desk.memory.sets_aside("one.wav", RATE, one.sound);
    let arrived = desk.arrive(1);
    assert_eq!(arrived[0].file, "two.wav");
    assert_eq!(*desk.state("two.wav"), State::Loaded);
    assert_eq!(desk.memory.used(), 4000);
}

/// They're parts of their recording, and no copies.
#[test]
fn slices_take_no_memory() {
    for (limit, fits) in [(8000, true), (7999, false)] {
        let mut desk = Desk::new(limit);
        desk.file("break.wav", 1000);
        let sample = desk.sample("break.wav", 1000);
        let steps = desk.song.cut(sample, &[0, 500, 750]);
        desk.edit(steps);
        assert_eq!(desk.arrive(1).len(), usize::from(fits), "{limit}");
        assert_eq!(desk.memory.used(), if fits { 8000 } else { 0 });
    }
}

#[test]
fn one_that_is_cut_short_gives_its_memory_back() {
    let mut desk = Desk::new(1 << 30);
    desk.file("whole.wav", 10_000);
    let bytes = fs::read(desk.folder.join("whole.wav")).unwrap();
    fs::write(desk.folder.join("half.wav"), &bytes[..bytes.len() / 2]).unwrap();
    desk.sample("half.wav", 10_000);
    assert!(desk.arrive(1).is_empty());
    let why = desk.state("half.wav");
    assert!(matches!(why, State::CantBeRead(_)), "{why}");
    assert_eq!(desk.memory.used(), 0);
}

#[test]
fn the_thread_ends_when_nobody_wants_anything_more() {
    let (kept, gone) = channel::<()>();
    let desk = Desk::with(1 << 30, |_| {
        Find::once(move |_| {
            let _ = &kept;
            Ok(None)
        })
    });
    drop(desk);
    // Its end of this goes with the thread.
    assert!(gone.recv().is_err());
}

/// Closing a song while a long file is being read: only the piece it's at is finished.
#[test]
fn it_stops_in_the_middle_of_a_file() {
    let desk = Desk::new(1 << 30);
    desk.file("long.wav", 200_000);
    let stops = AtomicBool::new(true);
    let find = find_in(&desk.folder);
    let done = read_one("long.wav", &find.find, &desk.memory, &stops, &mut false);
    assert!(matches!(done, Err(State::CantBeRead(_))));
    assert_eq!(desk.memory.used(), 0);
}

#[test]
fn they_are_read_in_the_order_of_the_song() {
    let mut desk = Desk::new(1 << 30);
    let names = ["c.wav", "a.wav", "b.wav"];
    for name in names {
        desk.file(name, 10);
        desk.sample(name, 10);
    }
    let arrived = desk.arrive(3);
    let got: Vec<&str> = arrived.iter().map(|one| one.file.as_str()).collect();
    assert_eq!(got, names);
    // Asked for all at once, as when a song is opened.
    assert_eq!(desk.used(), names);
}

#[test]
fn one_that_came_from_elsewhere_is_not_read() {
    let (go, waits) = channel::<()>();
    let mut desk = Desk::with(1 << 30, |_| {
        Find::once(move |_| {
            waits.recv().unwrap();
            Ok(None)
        })
    });
    desk.reader.is_here("kick.wav");
    desk.sample("kick.wav", 10);
    assert!(!desk.reader.is_reading());
    // This one comes while it's being looked for, and then isn't found.
    desk.sample("snare.wav", 10);
    desk.reader.is_here("snare.wav");
    go.send(()).unwrap();
    assert!(desk.arrive(1).is_empty());
    assert_eq!(*desk.state("snare.wav"), State::Loaded);
}

#[test]
fn what_is_wrong_is_said_in_words() {
    let doesnt = State::DoesntFit(Full {
        needs: 120_400_000,
        used: 900_000_000,
        limit: 1_000_000_000,
    });
    assert_eq!(
        doesnt.to_string(),
        "doesn't fit in memory: it needs 121 MB, and the other samples use 900 of 1000 MB"
    );
}

/// How often it has looked, and how often it has read.
#[derive(Clone, Default)]
struct Counts {
    looks: Arc<AtomicU32>,
    finds: Arc<AtomicU32>,
}

fn of(count: &AtomicU32) -> u32 {
    count.load(Ordering::SeqCst)
}

/// Waits until it has looked this many times more.
fn looks_on(counts: &Counts, more: u32) {
    let (since, from) = (Instant::now(), of(&counts.looks));
    while of(&counts.looks) < from + more {
        assert!(since.elapsed() < Duration::from_secs(20), "it never looks");
        sleep(Duration::from_millis(1));
    }
}

/// Only a file of 1,000 frames is the one the song had. It looks again at once.
fn looking() -> (Desk, Counts) {
    let counts = Counts::default();
    let its = counts.clone();
    let desk = Desk::with(1 << 30, |folder| {
        let (find, its_folder) = (finds(folder), folder.to_path_buf());
        let (looks, reads) = (its.looks, its.finds);
        let find = move |file: &str| {
            reads.fetch_add(1, Ordering::SeqCst);
            let found = find(file)?;
            let is_other =
                |path: &PathBuf| SoundFile::open(path).is_ok_and(|sound| sound.frames != 1000);
            match found {
                Some(path) if is_other(&path) => Err("It's another.".into()),
                found => Ok(found),
            }
        };
        let glance = move |file: &str| {
            looks.fetch_add(1, Ordering::SeqCst);
            Glance::at([its_folder.join(file)])
        };
        let often = Duration::from_millis(1);
        Find::new(find, glance).looking_every(often, often)
    });
    (desk, counts)
}

impl Desk {
    /// The file is all there at once under its name.
    fn puts(&self, name: &str, frames: usize) {
        self.file("aside.wav", frames);
        fs::rename(self.folder.join("aside.wav"), self.folder.join(name)).unwrap();
    }
}

#[test]
fn a_missing_one_arrives_once_it_is_there_and_is_only_read_when_something_changed() {
    let (mut desk, counts) = looking();
    desk.puts("snare.wav", 1000);
    desk.sample("snare.wav", 1000);
    desk.arrive(1);
    // Nothing is missing, so it looked once and doesn't look again.
    sleep(Duration::from_millis(20));
    assert_eq!((of(&counts.looks), of(&counts.finds)), (1, 1));

    desk.sample("kick.wav", 1000);
    assert!(desk.arrive(1).is_empty());
    looks_on(&counts, 5);
    assert_eq!(of(&counts.finds), 2);
    assert!(desk.reader.arrived().is_empty() && !desk.reader.is_reading());

    // Another is read once, and that's told once.
    desk.puts("kick.wav", 10);
    assert!(desk.arrive(1).is_empty());
    let why = State::CantBeRead("It's another.".into());
    assert_eq!(*desk.state("kick.wav"), why);
    looks_on(&counts, 5);
    assert_eq!(of(&counts.finds), 3);
    // Yet another is read too, but there's nothing new to tell.
    desk.puts("kick.wav", 20);
    looks_on(&counts, 5);
    assert_eq!(of(&counts.finds), 4);
    assert!(desk.reader.read.try_recv().is_err());

    desk.puts("kick.wav", 1000);
    assert_eq!(desk.arrive(1)[0].file, "kick.wav");
    assert_eq!(*desk.state("kick.wav"), State::Loaded);
    let looked = of(&counts.looks);
    sleep(Duration::from_millis(20));
    assert_eq!(of(&counts.looks), looked);
}

/// Each look finds a little more of it.
#[test]
fn one_that_is_still_being_copied_is_not_read() {
    let finds_count = Arc::new(AtomicU32::new(0));
    let count = finds_count.clone();
    let mut desk = Desk::with(1 << 30, |folder| {
        let (find, folder) = (finds(folder), folder.to_path_buf());
        let looks = AtomicU32::new(0);
        let find = move |file: &str| {
            count.fetch_add(1, Ordering::SeqCst);
            find(file)
        };
        let glance = move |file: &str| {
            let n = looks.fetch_add(1, Ordering::SeqCst);
            let path = folder.join(file);
            match n {
                0 => {}
                1..20 => fs::write(&path, vec![0; n as usize]).unwrap(),
                20 => fs::rename(folder.join("whole.wav"), &path).unwrap(),
                _ => {}
            }
            Glance::at([path])
        };
        let often = Duration::from_millis(1);
        Find::new(find, glance).looking_every(often, often)
    });
    desk.file("whole.wav", 1000);
    desk.sample("kick.wav", 1000);
    assert!(desk.arrive(1).is_empty());
    assert_eq!(desk.arrive(1)[0].sound.len(), 1000);
    assert_eq!(of(&finds_count), 2);
}

#[test]
fn what_nobody_needs_is_not_looked_for() {
    let (mut desk, counts) = looking();
    let kick = desk.sample("kick.wav", 1000);
    desk.sample("snare.wav", 1000);
    desk.arrive(2);
    looks_on(&counts, 5);
    desk.edit(vec![Step::Remove(kick)]);
    // This one came from elsewhere.
    desk.reader.is_here("snare.wav");
    // Once this has been answered, those two have been heard as well.
    desk.puts("hat.wav", 1000);
    desk.sample("hat.wav", 1000);
    desk.arrive(1);
    let looked = of(&counts.looks);
    sleep(Duration::from_millis(20));
    assert_eq!(of(&counts.looks), looked);
}

/// It's just being read once more when the song stops needing it. What comes of that is told too late, and mustn't count for
/// the sample when it's back.
#[test]
fn what_is_told_too_late_does_not_count() {
    let (go, waits) = channel::<()>();
    let (began, begins) = channel::<()>();
    let mut desk = Desk::with(1 << 30, |folder| {
        let (find, folder) = (finds(folder), folder.to_path_buf());
        let find = move |file: &str| {
            began.send(()).unwrap();
            waits.recv().unwrap();
            find(file)
        };
        let glance = move |file: &str| Glance::at([folder.join(file)]);
        let often = Duration::from_millis(1);
        Find::new(find, glance).looking_every(often, often)
    });
    let sample = desk.sample("kick.wav", 1000);
    go.send(()).unwrap();
    desk.arrive(1);
    begins.recv().unwrap();
    fs::write(desk.folder.join("kick.wav"), "text").unwrap();
    begins.recv().unwrap();
    desk.edit(vec![Step::Remove(sample)]);
    go.send(()).unwrap();
    assert!(desk.arrive(1).is_empty());
    assert!(!desk.reader.states().contains_key("kick.wav"));

    desk.puts("kick.wav", 1000);
    desk.sample("kick.wav", 1000);
    assert!(desk.reader.is_reading());
    go.send(()).unwrap();
    assert_eq!(desk.arrive(1)[0].file, "kick.wav");
}

/// It looks without a pause, and still what's asked for comes first.
#[test]
fn what_is_asked_for_comes_before_another_look() {
    let mut desk = Desk::with(1 << 30, |folder| {
        let (find, folder) = (finds(folder), folder.to_path_buf());
        let glance = move |file: &str| Glance::at([folder.join(file)]);
        Find::new(find, glance).looking_every(Duration::ZERO, Duration::ZERO)
    });
    for name in ["a.wav", "b.wav", "c.wav"] {
        desk.sample(name, 10);
    }
    desk.arrive(3);
    desk.file("kick.wav", 10);
    desk.sample("kick.wav", 10);
    assert_eq!(desk.arrive(1)[0].file, "kick.wav");
}

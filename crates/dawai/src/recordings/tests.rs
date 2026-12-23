use super::*;
use song::{By, Id, Song, Step, Value, Who};
use sound_files::NewWav;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicU32;

/// A folder of recordings, a song that uses some of them, and what reads them.
struct Desk {
    folder: PathBuf,
    song: Song,
    reader: Reader,
    woken: Receiver<()>,
}

const RATE: u32 = 48_000;

fn find_in(folder: &Path) -> Find {
    let folder = folder.to_path_buf();
    Box::new(move |file| match file {
        "other.wav" => Err("This isn't the recording the song had.".into()),
        file => Ok(Some(folder.join(file)).filter(|path| path.exists())),
    })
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
        let (wake, woken) = channel();
        let wake = move || {
            let _ = wake.send(());
        };
        let reader = Reader::start(limit, find(&folder), wake).unwrap();
        Desk {
            folder,
            song: Song::new(translator::nodes()),
            reader,
            woken,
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
        self.reader.needs(self.song.records());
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
        for _ in 0..done {
            self.woken.recv().unwrap();
        }
        self.reader.arrived()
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
    assert_eq!(desk.reader.used(), 8000);
    assert!(desk.woken.try_recv().is_err(), "one was read twice");
}

/// A file that takes as long as it likes to be found.
#[test]
fn nothing_waits_for_a_slow_one() {
    let (go, waits) = channel::<()>();
    let mut desk = Desk::with(1 << 30, |folder| {
        let find = find_in(folder);
        Box::new(move |file| {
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
    let doesnt = State::DoesntFit {
        needs: 401 * 8,
        used: 600 * 8,
        limit: 8000,
    };
    assert_eq!(*desk.state("long.wav"), doesnt);
    assert_eq!(desk.reader.used(), 8000);
}

#[test]
fn slices_take_memory_too() {
    // Its last 500 frames are in slices, and each of the two runs on for 48.
    let whole = 1000 * 8 + (500 + 2 * 48) * 8;
    for (limit, fits) in [(whole, true), (whole - 1, false)] {
        let mut desk = Desk::new(limit);
        let sample = desk.sample("break.wav", 1000);
        desk.arrive(1);
        assert_eq!(*desk.state("break.wav"), State::Missing);
        let steps = desk.song.cut(sample, &[500, 750]);
        desk.edit(steps);
        desk.edit(vec![Step::set(sample, "file", "gone.wav")]);
        desk.arrive(1);
        // Now it's there. It's asked for again because it wasn't wanted for a while.
        desk.file("break.wav", 1000);
        desk.edit(vec![Step::set(sample, "file", "break.wav")]);
        assert_eq!(desk.arrive(1).len(), usize::from(fits), "{limit}");
        assert_eq!(desk.reader.used(), if fits { whole } else { 0 });
        // More slices of what's loaded are never refused.
        let steps = desk.song.cut(sample, &[0, 500, 750]);
        desk.edit(steps);
        if fits {
            assert!(desk.reader.used() > limit);
            assert_eq!(*desk.state("break.wav"), State::Loaded);
        }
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
    assert_eq!(desk.reader.used(), 0);
}

#[test]
fn the_thread_ends_when_nobody_wants_anything_more() {
    let mut desk = Desk::new(1 << 30);
    let woken = std::mem::replace(&mut desk.woken, channel().1);
    drop(desk);
    // Its end of this goes with the thread.
    assert!(woken.recv().is_err());
}

#[test]
fn what_is_wrong_is_said_in_words() {
    let doesnt = State::DoesntFit {
        needs: 120_400_000,
        used: 900_000_000,
        limit: 1_000_000_000,
    };
    assert_eq!(
        doesnt.to_string(),
        "doesn't fit in memory: it needs 121 MB, and the other recordings use 900 of 1000 MB"
    );
}

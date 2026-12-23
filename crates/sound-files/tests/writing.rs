//! WAVs we write, read again by the other half of this crate.
use sound_files::{Kind, NewWav, SoundFile};
use std::fs;
use std::io::ErrorKind;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder that's gone again after the test.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("sound-files-writing-{}-{next}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Scratch(path)
    }

    fn names(&self) -> Vec<String> {
        let all = fs::read_dir(&self.0).unwrap();
        let name = |found: std::io::Result<fs::DirEntry>| found.unwrap().file_name();
        all.map(|found| name(found).into_string().unwrap())
            .collect()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(path: &Path) -> (u32, usize, Box<[[f32; 2]]>) {
    let file = SoundFile::open(path).unwrap();
    assert_eq!(file.kind, Kind::Wav);
    let (rate, channels) = (file.rate, file.channels);
    let sound = file.read(|_| ControlFlow::Continue(())).unwrap();
    (rate, channels, sound)
}

/// The smallest step in 24 bits.
const SMALLEST: f32 = 1.0 / 8_388_608.0;

/// Every value here can be said exactly in 24 bits.
fn exact(i: usize) -> [f32; 2] {
    let left = (i * 7_919) % (1 << 24);
    [left, (1 << 24) - 1 - left].map(|x| (x as f32 - 8_388_608.0) / 8_388_608.0)
}

#[test]
fn what_is_written_in_pieces_is_read_back_exactly() {
    let folder = Scratch::new();
    let sound: Vec<[f32; 2]> = (0..20_000).map(exact).collect();
    for (rate, piece) in [(48_000, 512), (44_100, 1), (96_000, 20_000), (48_000, 777)] {
        let path = folder.0.join(format!("{rate}-{piece}.wav"));
        let mut wav = NewWav::create(&path, rate).unwrap();
        for piece in sound.chunks(piece) {
            wav.add(piece).unwrap();
        }
        wav.finish().unwrap();
        assert_eq!(read(&path), (rate, 2, sound.clone().into()));
        // 24 bits: three bytes for each side.
        let bytes = fs::metadata(&path).unwrap().len();
        assert!((120_000..121_000).contains(&bytes), "{bytes}");
    }
}

#[test]
fn what_is_too_loud_is_held_and_what_is_no_number_is_silent() {
    let folder = Scratch::new();
    let path = folder.0.join("loud.wav");
    let mut wav = NewWav::create(&path, 48_000).unwrap();
    let (nan, all) = (f32::NAN, f32::INFINITY);
    wav.add(&[
        [1.0, -1.0],
        [3.5, -3.5],
        [all, -all],
        [nan, 0.0],
        [-0.0, 0.5],
        [0.6 * SMALLEST, -0.6 * SMALLEST],
    ])
    .unwrap();
    wav.finish().unwrap();
    let most = 8_388_607.0 / 8_388_608.0;
    let held = [most, -1.0];
    // What's in between goes to the nearest.
    let small = [SMALLEST, -SMALLEST];
    let want = [held, held, held, [0.0, 0.0], [0.0, 0.5], small];
    assert_eq!(read(&path).2[..], want);
}

#[test]
fn half_a_file_never_has_the_name_of_a_whole_one() {
    let folder = Scratch::new();
    let path = folder.0.join("song.wav");
    let mut wav = NewWav::create(&path, 48_000).unwrap();
    wav.add(&[[0.5; 2]; 100_000]).unwrap();
    assert!(!path.exists());
    assert!(!folder.names().iter().any(|name| name.ends_with(".wav")));
    // It's never finished, as when a render fails.
    drop(wav);
    assert!(folder.names().is_empty());

    let mut wav = NewWav::create(&path, 48_000).unwrap();
    wav.add(&[[0.5; 2]; 10]).unwrap();
    wav.finish().unwrap();
    assert_eq!(folder.names(), ["song.wav"]);
}

#[test]
fn a_file_that_is_already_there_is_never_written_over() {
    let folder = Scratch::new();
    let path = folder.0.join("song.wav");
    let refused = |wav: std::io::Result<()>| wav.unwrap_err().kind() == ErrorKind::AlreadyExists;
    fs::write(&path, "mine").unwrap();
    assert!(refused(NewWav::create(&path, 48_000).map(drop)));
    fs::remove_file(&path).unwrap();

    // Nor one that came while it was being written.
    let wav = NewWav::create(&path, 48_000).unwrap();
    fs::write(&path, "mine").unwrap();
    assert!(refused(wav.finish()));
    assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
    assert_eq!(folder.names(), ["song.wav"]);
    // Nor a link, wherever it leads.
    let link = folder.0.join("link.wav");
    std::os::unix::fs::symlink("nowhere", &link).unwrap();
    assert!(refused(NewWav::create(&link, 48_000).map(drop)));

    let nowhere = folder.0.join("not-there/song.wav");
    let missing = NewWav::create(&nowhere, 48_000).map(drop).unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
}

#[test]
fn two_of_the_same_name_at_once_do_not_spoil_each_other() {
    let folder = Scratch::new();
    let path = folder.0.join("song.wav");
    let [mut one, mut two] = [0, 1].map(|_| NewWav::create(&path, 48_000).unwrap());
    one.add(&[[0.25; 2]; 100]).unwrap();
    two.add(&[[0.75; 2]; 100]).unwrap();
    one.finish().unwrap();
    assert!(two.finish().is_err());
    assert_eq!(read(&path).2[..], [[0.25; 2]; 100]);
}

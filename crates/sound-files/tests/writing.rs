//! WAVs we write, read again by the other half of this crate.
use sound_files::{Format, Kind, NewWav, SoundFile};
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

const EVERY: [Format; 3] = [Format::Int24, Format::Float32, Format::Int16];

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
    for format in EVERY {
        let folder = Scratch::new();
        let path = folder.0.join("song.wav");
        let mut wav = NewWav::create_as(format, &path, 48_000).unwrap();
        wav.add(&[[0.5; 2]; 100_000]).unwrap();
        assert!(!path.exists());
        assert!(!folder.names().iter().any(|name| name.ends_with(".wav")));
        // It's never finished, as when a render fails.
        drop(wav);
        assert!(folder.names().is_empty());

        let mut wav = NewWav::create_as(format, &path, 48_000).unwrap();
        wav.add(&[[0.5; 2]; 10]).unwrap();
        wav.finish().unwrap();
        assert_eq!(folder.names(), ["song.wav"]);
    }
}

#[test]
fn a_file_that_is_already_there_is_never_written_over() {
    for format in EVERY {
        let folder = Scratch::new();
        let path = folder.0.join("song.wav");
        let refused =
            |wav: std::io::Result<()>| wav.unwrap_err().kind() == ErrorKind::AlreadyExists;
        fs::write(&path, "mine").unwrap();
        assert!(refused(NewWav::create_as(format, &path, 48_000).map(drop)));
        fs::remove_file(&path).unwrap();

        // Nor one that came while it was being written.
        let wav = NewWav::create_as(format, &path, 48_000).unwrap();
        fs::write(&path, "mine").unwrap();
        assert!(refused(wav.finish().map(drop)));
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        assert_eq!(folder.names(), ["song.wav"]);
        // Nor a link, wherever it leads.
        let link = folder.0.join("link.wav");
        std::os::unix::fs::symlink("nowhere", &link).unwrap();
        assert!(refused(NewWav::create_as(format, &link, 48_000).map(drop)));

        let nowhere = folder.0.join("not-there/song.wav");
        let missing = NewWav::create_as(format, &nowhere, 48_000)
            .map(drop)
            .unwrap_err();
        assert_eq!(missing.kind(), ErrorKind::NotFound);
    }
}

#[test]
fn two_of_the_same_name_at_once_do_not_spoil_each_other() {
    for format in EVERY {
        let folder = Scratch::new();
        let path = folder.0.join("song.wav");
        let [mut one, mut two] = [0, 1].map(|_| NewWav::create_as(format, &path, 48_000).unwrap());
        one.add(&[[0.25; 2]; 100]).unwrap();
        two.add(&[[0.75; 2]; 100]).unwrap();
        one.finish().unwrap();
        assert!(two.finish().is_err());
        let back = read(&path).2;
        assert_eq!(back.len(), 100);
        // In 16 bits a little noise is on it.
        let near = |x: &f32| (x - 0.25).abs() <= 2.0 / 32_768.0;
        assert!(back.as_flattened().iter().all(near));
    }
}

/// Values that 24 bits can't say: far over 0 dB, the smallest there are, and everything between.
fn floats() -> Vec<[f32; 2]> {
    let odd = [
        [1.0, -1.0],
        [1.0 + f32::EPSILON, -8.5],
        [f32::MAX, f32::MIN],
        [f32::MIN_POSITIVE, -f32::MIN_POSITIVE],
        // The smallest number there is.
        [f32::from_bits(1), -0.0],
        [0.1, 1.0 / 3.0],
    ];
    let more = (0..20_000).map(|i| {
        let x = (i as f32 * 0.37).sin() * 3.0;
        [x, x * x * 1e-7]
    });
    odd.into_iter().chain(more).collect()
}

fn bits(sound: &[[f32; 2]]) -> Vec<[u32; 2]> {
    let bits = sound.iter().map(|frame| frame.map(f32::to_bits));
    bits.collect()
}

#[test]
fn in_32_bit_float_every_value_comes_back_bit_for_bit() {
    let folder = Scratch::new();
    let sound = floats();
    let mut files = vec![];
    for piece in [1, 32, 5_000] {
        let path = folder.0.join(format!("{piece}.wav"));
        let mut wav = NewWav::create_as(Format::Float32, &path, 44_100).unwrap();
        for piece in sound.chunks(piece) {
            wav.add(piece).unwrap();
        }
        // Much of it is over 0 dB, but nothing is held.
        assert_eq!(wav.finish().unwrap(), 0);
        let (rate, channels, back) = read(&path);
        assert_eq!((rate, channels), (44_100, 2));
        assert!(bits(&back) == bits(&sound), "pieces of {piece}");
        files.push(fs::read(&path).unwrap());
    }
    assert!(files[0] == files[1] && files[1] == files[2]);
}

/// What the file says about itself, and its sound, without our reader: as the format is written down.
#[test]
fn a_32_bit_float_file_is_what_other_programs_expect() {
    let folder = Scratch::new();
    let path = folder.0.join("float.wav");
    let sound = floats();
    let mut wav = NewWav::create_as(Format::Float32, &path, 48_000).unwrap();
    wav.add(&sound).unwrap();
    wav.finish().unwrap();
    let file = fs::read(&path).unwrap();
    let two = |at: usize| u16::from_le_bytes(file[at..at + 2].try_into().unwrap());
    let four = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
    assert_eq!((&file[..4], &file[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
    assert_eq!(four(4) as usize, file.len() - 8);
    // Each part has a name, how long it is, and then what's in it.
    let (mut at, mut about, mut data) = (12, None, None);
    while at < file.len() {
        let inside = at + 8;
        match &file[at..at + 4] {
            b"fmt " => about = Some(inside),
            b"data" => data = Some((inside, four(at + 4) as usize)),
            _ => {}
        }
        at = inside + four(at + 4) as usize;
    }
    let about = about.unwrap();
    // The longer way to say it has what kind of numbers they are further on. 3 is floats.
    let kind = match two(about) {
        0xfffe => two(about + 24),
        kind => kind,
    };
    assert_eq!((kind, two(about + 2), four(about + 4)), (3, 2, 48_000));
    assert_eq!((four(about + 8), two(about + 12)), (48_000 * 8, 8));
    assert_eq!(two(about + 14), 32);
    let (from, long) = data.unwrap();
    assert_eq!(long, sound.len() * 8);
    let there = file[from..from + long].chunks_exact(4);
    let there = there.map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    assert!(there.eq(sound.as_flattened().iter().map(|x| x.to_bits())));
}

#[test]
fn in_32_bit_float_what_is_no_number_or_infinite_is_silent() {
    let folder = Scratch::new();
    let path = folder.0.join("odd.wav");
    let mut wav = NewWav::create_as(Format::Float32, &path, 48_000).unwrap();
    let (nan, all) = (f32::NAN, f32::INFINITY);
    wav.add(&[[nan, 0.5], [all, -0.5], [0.25, -all]]).unwrap();
    assert_eq!(wav.finish().unwrap(), 0);
    let back = fs::read(&path).unwrap();
    let values = back[back.len() - 24..].chunks_exact(4);
    let values: Vec<f32> = values
        .map(|x| f32::from_le_bytes(x.try_into().unwrap()))
        .collect();
    assert_eq!(values, [0.0, 0.5, 0.0, -0.5, 0.25, 0.0]);
}

#[test]
fn in_whole_numbers_it_says_how_many_moments_were_over() {
    let folder = Scratch::new();
    let just = 1.0 + f32::EPSILON;
    let sound = [
        // Exactly 0 dB isn't over.
        [1.0, -1.0],
        [just, 0.0],
        [0.0, -just],
        // Both sides at once are one moment.
        [2.0, -2.0],
        [f32::INFINITY, 0.0],
        [f32::NAN, 0.0],
        [0.5, 0.5],
    ];
    for (format, piece) in [Format::Int24, Format::Int16]
        .into_iter()
        .flat_map(|format| [1, 7].map(|piece| (format, piece)))
    {
        let path = folder.0.join(format!("{format:?}-{piece}.wav"));
        let mut wav = NewWav::create_as(format, &path, 48_000).unwrap();
        for piece in sound.chunks(piece) {
            wav.add(piece).unwrap();
        }
        assert_eq!(wav.finish().unwrap(), 4);
    }
}

/// One step of 16 bits.
const STEP: f32 = 1.0 / 32_768.0;

fn write_16(path: &Path, sound: &[[f32; 2]], piece: usize) {
    let mut wav = NewWav::create_as(Format::Int16, path, 48_000).unwrap();
    for piece in sound.chunks(piece) {
        wav.add(piece).unwrap();
    }
    wav.finish().unwrap();
}

#[test]
fn in_16_bit_the_same_sound_makes_the_same_file() {
    let folder = Scratch::new();
    let sound: Vec<[f32; 2]> = (0..20_000)
        .map(|i| {
            let x = (i as f32 * 0.05).sin() * 0.7;
            [x, -x * 0.5]
        })
        .collect();
    let files = [32, 5_000].map(|piece| {
        let path = folder.0.join(format!("{piece}.wav"));
        write_16(&path, &sound, piece);
        let (rate, channels, back) = read(&path);
        assert_eq!((rate, channels, back.len()), (48_000, 2, sound.len()));
        let off = back.as_flattened().iter().zip(sound.as_flattened());
        assert!(off.into_iter().all(|(a, b)| (a - b).abs() <= 2.0 * STEP));
        fs::read(&path).unwrap()
    });
    assert!(files[0] == files[1]);
}

#[test]
fn dither_keeps_what_is_smaller_than_a_step() {
    let folder = Scratch::new();
    let path = folder.0.join("small.wav");
    write_16(&path, &[[0.3 * STEP; 2]; 48_000], 512);
    let back = read(&path).2;
    let steps = |side: usize| back.iter().map(move |frame| f64::from(frame[side] / STEP));
    let mean = |all: f64| all / back.len() as f64;
    for side in [0, 1] {
        let average = mean(steps(side).sum());
        assert!((average - 0.3).abs() < 0.02, "{average}");
    }
    // The two sides have nothing to do with each other.
    let together = steps(0).zip(steps(1)).map(|(l, r)| (l - 0.3) * (r - 0.3));
    let together = mean(together.sum());
    assert!(together.abs() < 0.02, "{together}");
}

#[test]
fn in_16_bit_what_is_too_loud_is_held_at_its_own_end() {
    let folder = Scratch::new();
    let path = folder.0.join("loud.wav");
    write_16(&path, &[[3.5, -3.5], [f32::INFINITY, f32::NEG_INFINITY]], 2);
    for [left, right] in read(&path).2.iter() {
        assert!((left - 1.0).abs() <= 2.0 * STEP, "{left}");
        assert!((right + 1.0).abs() <= 2.0 * STEP, "{right}");
    }
}

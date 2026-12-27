//! What's read of real files in a made-up folder, and what it takes. How it's heard is in `open_song/guests/from_folders.rs`.
use super::*;
use crate::browser::tests::{finds, on, reads};
use crate::library::Library;
use crate::library::tests::{Place, tree, until};
use crate::picked::Picked;
use link::FolderIs;
use sound_files::float_wav;
use std::fs;

const RATE: u32 = 8_000;

fn waits(reading: &Reading) -> Result<Beginning, CantHear> {
    let mut came = None;
    for _ in 0..30_000 {
        came = reading.came();
        if came.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    came.expect("it's answered")
}

/// A browser that has read this folder.
fn of(place: &Place) -> Arc<Browser> {
    let picked = Picked::holds(&[&place.sounds()]);
    let browser = Browser::new(picked, Library::start().unwrap());
    assert_eq!(reads(&browser, 1), FolderIs::Read);
    browser
}

fn number(browser: &Browser, name: &str) -> u64 {
    finds(browser, name).sounds[0].number
}

fn plain(seconds: u32) -> Vec<[f32; 2]> {
    let all = 0..seconds * RATE;
    all.map(|i| [0.5 * (i as f32 * 0.3).sin(), 0.5]).collect()
}

#[test]
fn a_long_one_takes_30_seconds_and_gives_them_back() {
    let place = Place::new();
    for (name, seconds) in [("long.wav", 40), ("short 60 bpm.wav", 2)] {
        let file = float_wav(&plain(seconds), RATE).unwrap();
        fs::write(place.sounds().join(name), file).unwrap();
    }
    let browser = of(&place);
    let before = tree(&place.sounds()).0;
    let (long, short) = (number(&browser, "long"), number(&browser, "short"));
    let memory = Memory::new(1 << 30);
    let hears = |sound| waits(&browser.hears(sound, Some(memory.clone())));

    let all = plain(40);
    let read = hears(long).ok().unwrap();
    let sound = read.sound.sound();
    const FRAMES: usize = 30 * RATE as usize;
    assert_eq!((sound.len(), read.length, read.beats), (FRAMES, None, None));
    let fades = FRAMES - RATE as usize / 200;
    assert!(sound[..fades] == all[..fades]);
    assert_eq!(sound[FRAMES - 1], [0.0; 2], "it doesn't end in a click");
    assert_eq!(memory.used(), FRAMES as u64 * 8);
    // A plan still has it, so it counts.
    drop(read);
    let other = hears(short).ok().unwrap();
    assert_eq!((other.length, other.beats), (Some(2.0), Some(2.0)));
    assert!(*other.sound.sound() == *plain(2), "all of it, as it is");
    assert_eq!(memory.used(), (FRAMES + 2 * RATE as usize) as u64 * 8);
    drop((sound, other));
    until("it's given back", || memory.used() == 0);

    // With no room it isn't read, and nothing is taken.
    let full = Memory::new(1_000);
    let no = waits(&browser.hears(long, Some(full.clone())));
    assert_eq!((no.err(), full.used()), (Some(CantHear::NoMemory), 0));
    assert_eq!(tree(&place.sounds()).0, before);
}

#[test]
fn one_that_cant_be_heard_says_why() {
    let place = Place::new();
    let mut loud = plain(1);
    loud[4_000] = [0.0, 1e6]; // a few wrong bytes
    let file = float_wav(&loud, RATE).unwrap();
    fs::write(place.sounds().join("loud.wav"), file).unwrap();
    let whole = float_wav(&plain(1), RATE).unwrap();
    fs::write(place.sounds().join("gone.wav"), &whole).unwrap();
    fs::write(place.sounds().join("half.flac"), b"fLaC").unwrap();
    fs::write(place.sounds().join("empty.wav"), b"").unwrap();
    place.puts("words.wav");
    let browser = of(&place);
    let hears = |name: &str| waits(&browser.hears(number(&browser, name), None)).err();
    fs::remove_file(place.sounds().join("gone.wav")).unwrap();
    for (name, why) in [
        ("loud", CantHear::Damaged),
        ("half", CantHear::Damaged),
        ("gone", CantHear::Gone),
        ("empty", CantHear::NoSound),
        ("words", CantHear::NotSound),
    ] {
        assert_eq!(hears(name), Some(why), "{name}");
    }
    let never = waits(&browser.hears(9_999, None)).err();
    assert_eq!(never, Some(CantHear::Gone));

    // On the pretend disk every file is only online.
    let (browser, tries) = on(&["/good"]);
    reads(&browser, 1);
    let one = finds(&browser, "").sounds[0].number;
    let no = waits(&browser.hears(one, None)).err();
    assert_eq!(no, Some(CantHear::OnlyOnline));
    assert!(!tries.log().contains('/'), "{}", tries.log());
}

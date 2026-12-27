//! Real files in a made-up folder, and the library's pretend disk for what a real one doesn't do when it's asked.
use super::*;
use crate::browser::tests::{finds, on, reads};
use crate::library::Library;
use crate::library::tests::{Place, tree, until};
use crate::memory::Memory;
use crate::picked::Picked;
use crate::recordings::{Reader, find_in};
use crate::{Moves, OpenSong, You};
use song::saving;
use sound_files::float_wav;
use std::fs;

/// A song in a folder, and what brings files into it.
fn song(place: &Place) -> (OpenSong, Fresh) {
    let folder = place.sounds().parent().unwrap().join("Song");
    let opened = saving::make(&folder, translator::nodes()).unwrap();
    let reader = Reader::start(Memory::new(1 << 30), find_in(opened.samples.clone())).unwrap();
    let mut open = OpenSong::opened(opened, Moves::Steps, You::nobody()).read_by(reader);
    let fresh = open.importer().unwrap().fresh;
    (open, fresh)
}

fn kept(place: &Place) -> usize {
    let samples = place.sounds().parent().unwrap().join("Song/samples");
    fs::read_dir(samples).map_or(0, |all| all.count())
}

fn why(went: Result<Imported, (Option<String>, NotImported)>) -> (Option<String>, NotImported) {
    went.err().expect("it can't come in")
}

#[test]
fn an_agent_sees_how_each_folder_is_and_has_none_read() {
    let (browser, tries) = on(&["/no", "/good", "/top"]);
    let is = |nth: usize| Folders::list(&*browser)[nth].is;
    // Whatever it asks, nothing begins.
    let asks = || {
        let _ = Folders::list(&*browser);
        let _ = Folders::finds(&*browser, "", 20);
        let place = Place::new();
        let (_open, fresh) = song(&place);
        let went = browser.brings_in(1, &fresh, &|| true);
        assert_eq!(why(went), (None, NotImported::NotListed));
    };
    asks();
    assert_eq!([is(0), is(1), is(2)], [FolderIs::NotRead; 3]);
    assert_eq!(tries.disk.asked(), 0);

    reads(&browser, 1);
    reads(&browser, 2);
    assert_eq!(
        [is(0), is(1), is(2)],
        [FolderIs::NotAllowed, FolderIs::Read, FolderIs::NotRead]
    );
    let asked = tries.disk.asked();
    asks();
    assert_eq!(
        tries.disk.asked(),
        asked,
        "one that isn't allowed was tried again"
    );

    assert!(browser.reads(3, false));
    until("it hangs", || tries.disk.stuck() == 1);
    tries.passes(3);
    assert_eq!(is(2), FolderIs::Quiet);
    tries.passes(8);
    assert_eq!(is(2), FolderIs::NotAnswering);
    let all = format!(
        "{:?}{:?}",
        Folders::list(&*browser),
        Folders::finds(&*browser, "", 20)
    );
    assert!(!all.contains('/'), "a path: {all}");
    tries.disk.lets_go();
}

#[test]
fn a_sound_comes_in_by_its_number_and_its_folder_stays_as_it_was() {
    let place = Place::new();
    let kick = float_wav(&[[0.5; 2]; 100_000], 48_000).unwrap();
    fs::create_dir(place.sounds().join("808")).unwrap();
    fs::write(place.sounds().join("808/kick 1.wav"), &kick).unwrap();
    place.puts("text.wav");
    place.puts("gone.wav");
    let sounds = place.sounds();
    let browser = Browser::new(Picked::holds(&[&sounds]), Library::start().unwrap());
    reads(&browser, 1);
    let (found, all) = Folders::finds(&*browser, "808 kick", 20);
    assert_eq!((found.len(), all), (1, 1));
    assert_eq!(
        (&*found[0].name, &*found[0].folder),
        ("kick 1.wav", "Sounds")
    );
    assert_eq!(found[0].lies_in.as_deref(), Some("808"));
    let number = |name: &str| finds(&browser, name).sounds[0].number;
    let (text, gone) = (number("text"), number("gone"));
    fs::remove_file(place.sounds().join("gone.wav")).unwrap();
    let before = tree(&place.sounds()).0;

    let (_open, fresh) = song(&place);
    let brings = |number| browser.brings_in(number, &fresh, &|| true);
    let one = brings(found[0].number).ok().expect("it comes in");
    assert_eq!(
        (&*one.source, one.new.recording.sound.len()),
        ("kick 1.wav", 100_000)
    );
    assert_eq!(kept(&place), 1);
    // No edit used it.
    drop(one);
    until("nothing is left of it", || kept(&place) == 0);
    assert_eq!(
        why(brings(text)),
        (Some("text.wav".into()), NotImported::NotSound)
    );
    assert_eq!(
        why(brings(gone)),
        (Some("gone.wav".into()), NotImported::Gone)
    );
    let stopped = browser.brings_in(found[0].number, &fresh, &|| false);
    assert_eq!(why(stopped).1, NotImported::Stopped);
    assert_eq!(tree(&place.sounds()).0, before);

    // Once the person has taken the folder out, its number is worth nothing.
    assert!(browser.takes_out(1));
    assert_eq!(why(brings(found[0].number)), (None, NotImported::NotListed));
    assert_eq!(kept(&place), 0);
}

#[test]
fn a_disk_that_hangs_halfway_ends_the_wait_and_leaves_nothing_in_the_song() {
    let place = Place::new();
    let original = place.sounds().join("long.wav");
    fs::write(&original, float_wav(&[[0.5; 2]; 100_000], 48_000).unwrap()).unwrap();
    let (browser, tries) = on(&["/halfway", "/good"]);
    tries.disk.has_halfway(&original);
    reads(&browser, 1);
    reads(&browser, 2);
    let sounds = finds(&browser, "").sounds;
    let (_open, fresh) = song(&place);
    std::thread::scope(|all| {
        let brings = all.spawn(|| why(browser.brings_in(sounds[0].number, &fresh, &|| true)));
        until("it hangs", || tries.disk.stuck() == 1);
        assert_eq!(kept(&place), 0);
        tries.passes(11);
        assert_eq!(brings.join().unwrap().1, NotImported::NotAnswering);
    });
    let online = why(browser.brings_in(sounds[1].number, &fresh, &|| true));
    assert_eq!(online.1, NotImported::OnlyOnline);
    assert_eq!(kept(&place), 0);
    assert!(!tries.log().contains('/'), "{}", tries.log());
    tries.disk.lets_go();
}

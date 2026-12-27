//! Real files in a made-up folder, and the library's pretend disk for what a real one doesn't do when it's asked.
use super::*;
use crate::library::tests::{Place, Try, tree, until};
use sound_files::float_wav;
use std::fs;

pub(crate) fn on(folders: &[&str]) -> (Arc<Browser>, Try) {
    let mut tries = Try::new();
    let folders: Vec<&Path> = folders.iter().map(Path::new).collect();
    let library = std::mem::replace(&mut tries.library, Library::start().unwrap());
    (Browser::new(Picked::holds(&folders), library), tries)
}

fn is(browser: &Browser, folder: u64) -> FolderIs {
    let all = browser.folders().folders;
    all.iter().find(|one| one.number == folder).unwrap().is
}

/// Reads it, and waits until that's over.
pub(crate) fn reads(browser: &Browser, folder: u64) -> FolderIs {
    assert!(browser.reads(folder, false));
    is_over(browser, folder)
}

fn is_over(browser: &Browser, folder: u64) -> FolderIs {
    until("it's read", || {
        let how = is(browser, folder);
        matches!(how, FolderIs::Read | FolderIs::Cant(_)) && !is_going(browser, folder)
    });
    is(browser, folder)
}

fn is_going(browser: &Browser, folder: u64) -> bool {
    browser.all().folders[&folder].going.is_some()
}

pub(crate) fn finds(browser: &Browser, text: &str) -> FoundSounds {
    let wants = WantsSounds {
        text: text.into(),
        ..WantsSounds::default()
    };
    browser.finds(&wants).unwrap()
}

fn names(found: &FoundSounds) -> Vec<String> {
    let each = found.sounds.iter().map(|one| match &one.lies_in {
        Some((_, folder)) => format!("{folder}: {}", one.name),
        None => one.name.clone(),
    });
    each.collect()
}

#[test]
fn what_is_in_a_folder_is_listed_searched_and_left_alone() {
    let place = Place::new();
    for name in [
        "Kick 2.wav",
        "kick 10.mp3",
        "Café/loop.wav",
        "Café/Kicks/808.wav",
        "Voices/Kicks/one.aif",
    ] {
        place.puts(name);
    }
    let second = float_wav(&[[0.0; 2]; 24_000], 48_000).unwrap();
    fs::write(place.sounds().join("Kick 2.wav"), second).unwrap();
    let before = tree(&place.sounds()).0;
    let sounds = place.sounds();
    let picked = Picked::holds(&[&sounds, Path::new("/none/such")]);
    let browser = Browser::new(picked, Library::start().unwrap());

    // Nothing is read by itself.
    assert_eq!(is(&browser, 1), FolderIs::NotRead);
    let none = finds(&browser, "");
    assert_eq!((none.all, none.not_read), (0, 2));
    assert!(!browser.reads(3, false));

    assert_eq!(reads(&browser, 1), FolderIs::Read);
    let all = finds(&browser, "");
    assert_eq!((all.all, all.not_read), (5, 1));
    let right = [
        "Kick 2.wav",
        "kick 10.mp3",
        "Café: loop.wav",
        "Kicks: 808.wav",
        "Kicks: one.aif",
    ];
    assert_eq!(names(&all), right);
    let place_of = |nth: usize| all.sounds[nth].lies_in.as_ref().unwrap().0;
    assert_ne!(place_of(3), place_of(4), "two folders of one name");
    // Capitals and accents make no difference, and it's also found by its folder.
    assert_eq!(names(&finds(&browser, "KICK 1")), ["kick 10.mp3"]);
    assert_eq!(names(&finds(&browser, " cafe ")), ["Café: loop.wav"]);
    assert_eq!(names(&finds(&browser, "kicks 808")), ["Kicks: 808.wav"]);
    assert_eq!(finds(&browser, "nothing").all, 0);

    // How long they are, for those that say so. This MP3 isn't one, and the others are no sound at all.
    let screen: Vec<u64> = all.sounds.iter().map(|one| one.number).collect();
    browser.shows(9, screen.clone());
    until("they're all looked up", || browser.all().asked.is_empty());
    assert_eq!(browser.lengths(9), [(screen[0], 0.5)]);
    assert!(browser.lengths(9).is_empty(), "it's said twice");
    assert_eq!(finds(&browser, "kick 2").sounds[0].length, Some(0.5));
    assert_eq!(tree(&place.sounds()).0, before);

    // Looked at again, what's still there keeps its number.
    fs::remove_file(place.sounds().join("kick 10.mp3")).unwrap();
    place.puts("Café/Kicks/909.wav");
    assert_eq!(reads(&browser, 1), FolderIs::Read);
    let again = finds(&browser, "");
    let number = |found: &FoundSounds, name: &str| {
        let mut sounds = found.sounds.iter();
        sounds.find(|one| one.name == name).unwrap().number
    };
    for same in ["Kick 2.wav", "loop.wav", "808.wav", "one.aif"] {
        assert_eq!(number(&again, same), number(&all, same), "{same}");
    }
    assert_eq!(again.sounds[2].lies_in, all.sounds[3].lies_in);
    let new = number(&again, "909.wav");
    assert!(screen.iter().all(|old| *old < new));

    // Taken out, nothing of it is left here, and all of it is there.
    let before = tree(&place.sounds()).0;
    assert!(browser.takes_out(1) && !browser.takes_out(1));
    assert_eq!(browser.folders().folders.len(), 1);
    assert_eq!(finds(&browser, "").all, 0);
    assert!(!browser.reads(1, true));
    assert_eq!(tree(&place.sounds()).0, before);
}

#[test]
fn of_very_many_so_many_come_at_once() {
    let (browser, _tries) = on(&["/many"]);
    assert_eq!(reads(&browser, 1), FolderIs::Read);
    let has = browser.folders().folders[0].has.unwrap();
    assert_eq!((has.sounds, has.only_the_first), (50_000, true));
    let mut wants = WantsSounds {
        text: "49".into(),
        ..WantsSounds::default()
    };
    let first = browser.finds(&wants).unwrap();
    let all = (0..50_000).filter(|n| n.to_string().contains("49"));
    let all: Vec<String> = all.map(|n| format!("secret {n}.wav")).collect();
    assert_eq!(
        (first.all, names(&first)),
        (all.len(), all[..ROWS].to_vec())
    );
    wants.from = all.len() - 3;
    let last = browser.finds(&wants).unwrap();
    assert_eq!(names(&last), all[all.len() - 3..]);
    wants.folder = Some(2);
    assert_eq!(browser.finds(&wants), None);
}

#[test]
fn a_folder_says_how_it_goes() {
    let (browser, tries) = on(&["/top", "/no", "/fault", "/good"]);
    assert_eq!(reads(&browser, 2), FolderIs::Cant(CantRead::NotAllowed));
    // macOS isn't asked again until the person says so.
    let asked = tries.disk.asked();
    assert!(browser.reads(2, false) && !is_going(&browser, 2));
    assert!(browser.reads(2, true));
    assert_eq!(is_over(&browser, 2), FolderIs::Cant(CantRead::NotAllowed));
    assert_eq!(tries.disk.asked(), asked + 1);
    // Not "Reading" for ever.
    assert_eq!(reads(&browser, 3), FolderIs::Cant(CantRead::Failed));

    assert!(browser.reads(1, false) && browser.reads(4, false));
    until("it hangs in the folder in it", || {
        tries.disk.stuck() == 1 && is(&browser, 1) == FolderIs::Reading(1)
    });
    assert_eq!(is(&browser, 4), FolderIs::Waiting);
    // What's there so far can be seen, and asking doesn't wait for the disk.
    assert_eq!(finds(&browser, "").all, 1);
    tries.passes(3);
    assert_eq!(is(&browser, 1), FolderIs::Quiet(1));
    tries.passes(8);
    assert_eq!(is(&browser, 1), FolderIs::NotAnswering);
    until("the other one is read", || {
        is(&browser, 4) == FolderIs::Read
    });
    // Taken out while it hangs, nothing more comes of it.
    assert!(browser.takes_out(1));
    tries.disk.lets_go();
    until("it's back", || tries.disk.stuck() == 0);
    assert_eq!(finds(&browser, "").all, 1);
    assert!(!tries.log().contains('/'), "{}", tries.log());
}

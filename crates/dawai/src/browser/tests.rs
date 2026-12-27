//! Real files in a made-up folder, and the library's pretend disk for what a real one doesn't do when it's asked.
use super::*;
use crate::library::tests::{Place, Try, tree, until};
use crate::memory::Memory;
use crate::owner::window::Window;
use crate::recordings::{Reader, find_in};
use crate::{Moves, OpenSong, Owner, You};
use link::{App, Beside, Cant, Coming, Door, NotTaken};
use serde_json::{Value, json};
use song::saving;
use sound_files::float_wav;
use std::fs;
use std::net::{Ipv4Addr, TcpListener};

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

/// All of a sound, or why not.
fn brings(sound: &mut dyn BringsSound) -> Result<Vec<u8>, NotTaken> {
    let (mut bytes, mut all) = (None, vec![]);
    loop {
        match sound.next(LOOKS)? {
            Coming::Waits => {}
            Coming::Begins(long) => assert_eq!(bytes.replace(long), None),
            Coming::Piece(piece) => all.extend(piece),
            Coming::End => {
                assert_eq!(bytes, Some(all.len() as u64));
                return Ok(all);
            }
        }
    }
}

#[test]
fn a_sound_is_read_for_as_long_as_its_folder_is_listed() {
    let place = Place::new();
    let long = float_wav(&[[0.5; 2]; 100_000], 48_000).unwrap();
    fs::write(place.sounds().join("long.wav"), &long).unwrap();
    place.puts("gone.wav");
    let sounds = place.sounds();
    let browser = Browser::new(Picked::holds(&[&sounds]), Library::start().unwrap());
    assert_eq!(reads(&browser, 1), FolderIs::Read);
    let number = |name: &str| finds(&browser, name).sounds[0].number;
    let (long_one, gone) = (number("long"), number("gone"));
    assert!(browser.sound(999).is_none());

    fs::remove_file(place.sounds().join("gone.wav")).unwrap();
    let no = brings(&mut *browser.sound(gone).unwrap()).unwrap_err();
    assert_eq!(
        (no.why, &*no.wrong),
        (Cant::Gone, "gone.wav: It isn't there now")
    );

    let before = tree(&place.sounds()).0;
    let mut one = browser.sound(long_one).unwrap();
    assert_eq!(one.name(), "long.wav");
    assert!(brings(&mut *one).unwrap() == long);

    let mut one = browser.sound(long_one).unwrap();
    while one.next(LOOKS) == Ok(Coming::Waits) {}
    assert!(browser.takes_out(1));
    assert_eq!(one.next(LOOKS).unwrap_err().why, Cant::Gone);
    assert!(browser.sound(long_one).is_none());
    assert_eq!(tree(&place.sounds()).0, before);
}

#[test]
fn a_disk_that_hangs_halfway_leaves_nothing_in_the_song_and_holds_up_nothing_else() {
    const SECRET: &str = "a secret";
    let place = Place::new();
    let long = float_wav(&[[0.5; 2]; 100_000], 48_000).unwrap();
    let original = place.sounds().join("long.wav");
    fs::write(&original, &long).unwrap();
    let before = tree(&place.sounds()).0;
    let (browser, tries) = on(&["/halfway", "/good"]);
    tries.disk.has_halfway(&original);
    assert_eq!(reads(&browser, 1), FolderIs::Read);
    assert_eq!(reads(&browser, 2), FolderIs::Read);
    let sounds = finds(&browser, "").sounds;
    let numbers: Vec<u64> = sounds.iter().map(|one| one.number).collect();

    let folder = place.sounds().parent().unwrap().join("Song");
    let opened = saving::make(&folder, translator::nodes()).unwrap();
    let reader = Reader::start(Memory::new(1 << 30), find_in(opened.samples.clone())).unwrap();
    let make = move || OpenSong::opened(opened, Moves::Steps, You::nobody()).read_by(reader);
    let owner = Owner::start(crate::windows("run".into(), &You::nobody()), make).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (door, app) = (
        Door {
            secret: SECRET.into(),
            pages: vec![],
        },
        App {
            secret: "another".into(),
            takes: Box::new(|_, _| Err(CantPick::NotThere)),
        },
    );
    let browses = browser.clone();
    let hears = owner.clone();
    link::open_with(listener, door, Beside { app, browses }, move |heard| {
        hears.window(heard)
    })
    .unwrap();
    let greeted = || {
        let mut window = Window::at(port, None).unwrap();
        let name = window.greet(SECRET, None).0["window"].take();
        (window, name)
    };
    let kept = || {
        let all = fs::read_dir(folder.join("samples")).into_iter().flatten();
        let all = all.map(|one| one.unwrap().file_name().into_string().unwrap());
        all.collect::<Vec<_>>()
    };
    // While the window's last one is still going, it's asked again.
    let says = |name: &Value, what: Value| loop {
        let mut hello = json!({"is": "hello", "version": 1, "secret": SECRET, "window": name});
        for (key, value) in what.as_object().unwrap() {
            hello[key] = value.clone();
        }
        let mut file = Window::at(port, None).unwrap();
        file.say(&hello);
        let answer = file.hear().expect("it's answered");
        if answer["why"] != "busy" {
            return (file, answer);
        }
    };
    let ((mut window, name), (_other, others)) = (greeted(), greeted());

    let sound = json!({"sound": numbers[0]});
    let (mut stuck, ready) = says(&name, sound.clone());
    assert_eq!(ready, json!({"is": "ready", "bytes": long.len()}));
    until("it hangs", || tries.disk.stuck() == 1);
    assert_eq!(kept(), Vec::<String>::new());
    // Another window drops a file meanwhile, and the song goes on.
    let short = float_wav(&[[0.25; 2]; 1_000], 48_000).unwrap();
    let file = json!({"file": {"name": "short.wav", "bytes": short.len()}});
    let (mut dropped, ready) = says(&others, file);
    assert_eq!(ready, json!({"is": "ready"}));
    dropped.say_bytes(&short);
    dropped.hears("took");
    dropped.hears("read");
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    assert_eq!((kept().len(), tries.disk.stuck()), (1, 1));

    // After ten seconds it says so, and so does the next one at once.
    tries.passes(11);
    let after_took = |file: &mut Window| loop {
        let next = file.hear().expect("what came of it");
        if next["is"] != "took" {
            return next;
        }
    };
    let no = after_took(&mut stuck);
    let (_, again) = says(&name, sound.clone());
    for no in [no, again] {
        assert_eq!(no["why"], "not_answering", "{no}");
        let wrong = "secret 1.wav: Its disk isn't answering";
        assert_eq!(no["wrong"], wrong);
    }
    let (_, no) = says(&name, json!({"sound": numbers[1]}));
    assert_eq!(no["why"], "only_online", "{no}");
    assert_eq!((kept().len(), tries.disk.stuck()), (1, 1));

    // The disk is back, and now it can be used.
    tries.disk.lets_go();
    until("it's back", || tries.disk.stuck() == 0);
    let (_file, last) = loop {
        let (mut file, answer) = says(&name, sound.clone());
        // Its thread ends a moment later.
        if answer["is"] == "ready" {
            let last = after_took(&mut file);
            break (file, last);
        }
    };
    assert_eq!((&last["is"], kept().len()), (&json!("read"), 2), "{last}");
    assert_eq!(tree(&place.sounds()).0, before);
    assert!(!tries.log().contains('/'), "{}", tries.log());
    owner.stop().unwrap();
}

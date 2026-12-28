//! Real folders and real songs. Each test has a folder of its own for dawai's files and its songs.
use super::*;
use crate::memory::Memory;
use crate::recordings::{Reader, find_in};
use crate::{Moves, OpenSong, Owner, You, folder};
use common::{Desk, RATE};
use song::Part;
use song::saving::{self, Ending};
use sound_files::NewWav;
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

#[path = "../../../translator/tests/common/mod.rs"]
mod common;

const GROWL: &str = r#"{"dawai":"rack","version":1,"name":"Growl","by":"Moss","records":4}
{"id":"k1","kind":"rack","in":"t1"}
{"id":"n1","kind":"node","in":"t1","is":"filter","name":"Filter","on":true,"rack":"k1"}
{"id":"w1","kind":"cable","from":"t1","to":"n1"}
{"id":"w2","kind":"cable","from":"n1","to":"t1"}
"#;

pub(crate) struct Place(PathBuf);

impl Place {
    pub(crate) fn new() -> Place {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("saved-racks-{}-{next}", std::process::id());
        let at = fs::canonicalize(std::env::temp_dir()).unwrap().join(name);
        let _ = fs::remove_dir_all(&at); // from a test that was stopped
        fs::create_dir(&at).unwrap();
        Place(at)
    }

    /// As when dawai starts, once everything is read.
    pub(crate) fn starts(&self) -> (Racks, Folder) {
        self.starts_with(|_| None)
    }

    fn starts_with(&self, free: fn(&Path) -> Option<u64>) -> (Racks, Folder) {
        let folder = folder::open(&self.0.join("own")).unwrap();
        let racks = Racks::new(&folder, free);
        assert_eq!(racks.list(), None);
        drop(racks.0.disk());
        (racks, folder)
    }

    fn racks(&self) -> PathBuf {
        self.0.join("own/racks")
    }

    /// Puts a file there as if it had been saved.
    fn has(&self, number: u64, text: &str) {
        let folder = self.racks().join(number.to_string());
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(RACK), text).unwrap();
    }

    fn says(&self, rack: &str) -> String {
        fs::read_to_string(self.racks().join(rack).join(RACK)).unwrap()
    }

    /// What's in the folder of racks.
    fn all(&self) -> Vec<String> {
        let Ok(all) = fs::read_dir(self.racks()) else {
            return vec![];
        };
        let all = all.map(|one| one.unwrap().file_name().into_string().unwrap());
        let mut all: Vec<String> = all.collect();
        all.sort();
        all
    }

    /// What a song calls a recording of these bytes.
    fn called(&self, bytes: &[u8]) -> String {
        let at = self.0.join("Empty");
        let song = saving::make(&at, translator::nodes()).unwrap();
        let file = song.samples.add(bytes, Ending::Wav).unwrap();
        drop(song);
        fs::remove_dir_all(at).unwrap();
        file
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A song with a sampler in the rack Growl, that plays these files.
fn sampler(files: &[&str]) -> (song::Song, Id) {
    let mut desk = Desk::default();
    let track = desk.track("Bass");
    let kit = desk.node(track, "notes", &[]);
    let sampler = desk.node(kit, "sampler", &[]);
    for (at, file) in files.iter().enumerate() {
        let sample = desk.sample(file, vec![[0.0; 2]; RATE as usize], &[]);
        let order = Some(at as f64 + 1.0);
        desk.entry(sampler, "samples", order, &[("sample", sample.into())]);
    }
    desk.cable(sampler, kit);
    let mute = desk.own(track, Part::Mute);
    desk.cable(kit, mute);
    let clip = desk.clip(track, 0.0, 8.0, 8.0, 0.0);
    desk.notes(clip, &[(0.0, 8.0, 60, 127)]);
    let mut draft = desk.song.draft();
    let rack = draft.group(&[kit], "Growl").unwrap();
    let steps = draft.done().0;
    desk.edit(steps);
    (desk.song, rack)
}

fn to_save(song: &song::Song, samples: Option<&Samples>, rack: Id) -> RackToSave {
    RackToSave::new(song.records(), samples.cloned(), rack, None).unwrap()
}

fn growl() -> RackToSave {
    RackToSave {
        rack: SavedRack::read(GROWL, &translator::nodes()).unwrap(),
        without: vec![],
        samples: None,
    }
}

fn listed(racks: &Racks) -> Vec<Saved> {
    racks.list().expect("it's read").expect("it can be read")
}

/// Each with its number, its name and what's wrong with it.
fn names(racks: &Racks) -> Vec<(u64, String, &'static str)> {
    let each = listed(racks).into_iter().map(|saved| {
        let is = match saved.rack {
            Ok(_) => "right",
            Err(Wrong::Newer(_)) => "newer",
            Err(Wrong::Damaged(_)) => "damaged",
        };
        (saved.number, saved.name, is)
    });
    each.collect()
}

fn right(number: u64, name: &str) -> (u64, String, &'static str) {
    (number, name.into(), "right")
}

/// The song goes on while the disk of the saved racks doesn't answer.
#[test]
fn a_rack_is_saved_while_its_song_plays_and_outlives_it() {
    let place = Place::new();
    let wav = place.0.join("one.wav");
    let mut new = NewWav::create(&wav, RATE).unwrap();
    new.add(&vec![[0.25; 2]; RATE as usize]).unwrap();
    new.finish().unwrap();
    let bytes = fs::read(&wav).unwrap();
    let file = place.called(&bytes);

    let (song, rack) = sampler(&[&file]);
    let at = place.0.join("Song.dawai");
    let opened = saving::make_from(&at, song).unwrap();
    opened.samples.add(&*bytes, Ending::Wav).unwrap();
    let find = find_in(opened.samples.clone());
    let reader = Reader::start(Memory::new(1 << 30), find).unwrap();
    let make = move || OpenSong::opened(opened, Moves::Steps, You::nobody()).read_by(reader);
    let owner = Owner::start(crate::windows("run".into(), &You::nobody()), make).unwrap();
    let since = Instant::now();
    owner.ask(|_| ()).unwrap();
    while owner.ask(|song| song.is_reading()).unwrap() {
        assert!(since.elapsed() < Duration::from_secs(20), "it never ends");
        thread::sleep(Duration::from_millis(2));
    }
    let loudest = || {
        let play = |song: &mut OpenSong| {
            let mut loudest = 0.0f32;
            song.go_on(4_800, |piece| {
                loudest = piece.iter().fold(loudest, |loudest, x| loudest.max(x[0]));
            })
            .unwrap();
            loudest
        };
        owner.ask(play).unwrap()
    };
    owner.ask(|song| song.play()).unwrap().unwrap();

    let (racks, own) = place.starts();
    let hangs = racks.0.disk().unwrap();
    let hears = racks.clone();
    let asked = move |song: &mut OpenSong| {
        assert_eq!(hears.list(), Some(Ok(vec![])));
        song.rack_to_save(rack, Some("Moss"))
    };
    let asked = owner.ask(asked).unwrap().unwrap();
    let saves = racks.clone();
    let saving = thread::spawn(move || saves.save(asked));
    assert!(loudest() > 0.05);
    assert_eq!(listed(&racks), []);
    drop(hangs);
    let is = saving.join().unwrap().unwrap();
    assert_eq!((is.number, &*is.name, is.beside), (1, "Growl", None));
    assert!(loudest() > 0.05);

    owner.stop().unwrap();
    fs::remove_dir_all(&at).unwrap();
    let before = listed(&racks);
    drop((racks, own));
    let (racks, _own) = place.starts();
    assert_eq!(listed(&racks), before);
    assert_eq!(names(&racks), [right(1, "Growl")]);
    assert_eq!(before[0].by.as_deref(), Some("Moss"));
    let copy = place.racks().join("1").join(SAMPLES).join(&file);
    assert_eq!(fs::read(copy).unwrap(), bytes);
    assert_eq!(place.all(), ["1"]);
}

#[test]
fn a_rack_without_all_its_recordings_isnt_saved_and_leaves_nothing() {
    let place = Place::new();
    let [one, two] = [b"one", b"two"].map(|bytes| place.called(bytes));
    let (racks, _own) = place.starts_with(|_| Some(1_000_000_005));
    let saves = |files: &[&str], harm: &dyn Fn(&Path)| {
        let (song, rack) = sampler(files);
        let at = place.0.join("Song");
        let opened = saving::make_from(&at, song).unwrap();
        for bytes in [b"one", b"two"] {
            opened.samples.add(&bytes[..], Ending::Wav).unwrap();
        }
        harm(&at);
        let saved = racks.save(to_save(&opened.song, Some(&opened.samples), rack));
        drop(opened);
        fs::remove_dir_all(at).unwrap();
        saved
    };
    let as_it_is = |_: &Path| ();
    let samples = |at: &Path, file: &str| at.join(SAMPLES).join(file);
    let gone = saves(&[&one, &two], &|at| {
        fs::remove_file(samples(at, &two)).unwrap()
    });
    assert_eq!(gone, Err(NotSaved::Missing(two.clone())));
    let other = saves(&[&one, &two], &|at| {
        fs::write(samples(at, &two), "2").unwrap()
    });
    assert_eq!(other, Err(NotSaved::Changed(two.clone())));
    // There's such a file, and nothing looks at it.
    let theirs = saves(&["mine.wav"], &|at| {
        fs::write(samples(at, "mine.wav"), "mine").unwrap()
    });
    assert_eq!(theirs, Err(NotSaved::Missing("mine.wav".into())));
    let many: Vec<String> = (0..65).map(|n| format!("{n:064x}.wav")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert_eq!(saves(&many, &as_it_is), Err(NotSaved::TooMany(65)));
    // One byte more than there's room for.
    assert_eq!(saves(&[&one, &two], &as_it_is), Err(NotSaved::NoRoom));
    // The second one can't be copied any more once the first is.
    let first = place.0.join("one.wav");
    fs::write(&first, "one").unwrap();
    let copies = [first, place.0.join("two.wav")];
    assert!(racks.0.make(1, GROWL, &copies).is_err());
    assert_eq!((listed(&racks), place.all()), (vec![], vec![]));

    assert_eq!(saves(&[&one, &one], &as_it_is).unwrap().number, 1);
    // One without recordings needs next to no room.
    assert_eq!(racks.save(growl()).unwrap().number, 2);
}

#[test]
fn a_name_thats_there_gets_a_number_and_nothing_is_replaced() {
    let place = Place::new();
    let (racks, own) = place.starts();
    let saves = |name: &str| {
        let mut asked = growl();
        asked.rack.name = name.into();
        let is = racks.save(asked).unwrap();
        (is.number, is.name, is.beside)
    };
    assert_eq!(saves("Growl"), (1, "Growl".into(), None));
    assert_eq!(saves("growl"), (2, "growl 2".into(), Some(1)));
    assert_eq!(saves("Growl 2"), (3, "Growl 3".into(), Some(2)));
    racks.remove(1).unwrap();
    assert_eq!(saves("Growl"), (4, "Growl".into(), None));
    racks.bring_back(1).unwrap();
    let all = [
        right(1, "Growl"),
        right(2, "growl 2"),
        right(3, "Growl 3"),
        right(4, "Growl"),
    ];
    assert_eq!(names(&racks), all);
    assert_eq!(place.says("1"), GROWL);

    // It would be damaged once it's read again.
    let mut asked = growl();
    asked.rack.name = "Gr\nowl".into();
    assert!(matches!(racks.save(asked), Err(NotSaved::Couldnt(_))));
    drop((racks, own));
    assert_eq!(names(&place.starts().0), all);
    assert_eq!(place.all(), ["1", "2", "3", "4"]);
}

#[test]
fn one_that_cant_be_used_is_listed_and_left_alone() {
    let place = Place::new();
    let newer = GROWL.replace(r#""version":1"#, r#""version":2"#);
    let sample = |file: &str| {
        let sample = format!(
            r#"{{"id":"a1","kind":"sample","name":"Break","file":"{file}","rate":48000,"frames":1000,"channels":2}}"#
        );
        let more = GROWL.replace(r#""records":4"#, r#""records":5"#);
        format!("{more}{sample}\n")
    };
    let theirs = sample("break.wav");
    let ours = sample(&place.called(b"one"));
    place.has(3, &newer);
    place.has(4, "half a li");
    place.has(5, &theirs);
    place.has(6, &ours);
    // None of these is followed, and what's no number of ours isn't in the list.
    let outside = place.0.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join(RACK), GROWL).unwrap();
    symlink(&outside, place.racks().join("7")).unwrap();
    fs::create_dir(place.racks().join("8")).unwrap();
    fs::create_dir(place.racks().join("09")).unwrap();

    let (racks, _own) = place.starts();
    let wrong = |number, name: &str, is| (number, name.to_string(), is);
    let all = [
        wrong(3, "Growl", "newer"),
        wrong(4, "", "damaged"),
        wrong(5, "Growl", "damaged"),
        right(6, "Growl"),
        wrong(7, "", "damaged"),
        wrong(8, "", "damaged"),
    ];
    assert_eq!(names(&racks), all);
    let is = racks.save(growl()).unwrap();
    assert_eq!((is.number, &*is.name, is.beside), (9, "Growl 2", Some(3)));
    for number in [3, 4, 5, 7, 8] {
        racks.remove(number).unwrap();
        assert!(racks.remove(number).is_err());
        racks.bring_back(number).unwrap();
        assert!(racks.bring_back(number).is_err());
    }
    assert_eq!(names(&racks)[..6], all);
    assert_eq!(place.says("3"), newer);
    assert_eq!(place.says("4"), "half a li");
    assert_eq!(place.says("5"), theirs);
}

/// Only what's in dawai's own folder is ever deleted.
#[test]
fn what_was_removed_goes_at_the_next_start_and_nothing_outside_does() {
    let place = Place::new();
    let outside = place.0.join("outside");
    fs::create_dir(&outside).unwrap();
    let mine = outside.join("mine.txt");
    fs::write(&mine, "mine").unwrap();
    let is_there = || assert_eq!(fs::read(&mine).unwrap(), b"mine");

    let (racks, own) = place.starts();
    for _ in 0..3 {
        racks.save(growl()).unwrap();
    }
    for number in [1, 3] {
        racks.remove(number).unwrap();
    }
    drop((racks, own));
    // As a crash leaves one that was being saved. And links to elsewhere, wherever something is deleted.
    let [half, removed] = [NEW, REMOVED].map(|name| place.racks().join(name));
    fs::create_dir(&half).unwrap();
    fs::write(half.join(RACK), &GROWL[..90]).unwrap();
    for folder in [half, removed.join("3"), removed.clone()] {
        symlink(&outside, folder.join("folder")).unwrap();
        symlink(&mine, folder.join("file")).unwrap();
    }
    let (racks, own) = place.starts();
    is_there();
    assert_eq!(names(&racks), [right(2, "Growl 2")]);
    assert_eq!(place.all(), ["2", LAST]);
    assert!(racks.bring_back(1).is_err());
    // Its number isn't used again.
    assert_eq!(racks.save(growl()).unwrap().number, 4);
    drop((racks, own));

    // The folder itself is a link: only that goes.
    symlink(&outside, &removed).unwrap();
    let (racks, own) = place.starts();
    is_there();
    assert_eq!(place.all(), ["2", "4", LAST]);
    // And while dawai runs, nothing is moved through one.
    symlink(&outside, &removed).unwrap();
    assert!(racks.remove(2).is_err());
    assert_eq!(names(&racks).len(), 2);
    drop((racks, own));

    fs::rename(place.racks(), place.0.join("elsewhere")).unwrap();
    fs::create_dir(outside.join(REMOVED)).unwrap();
    symlink(&outside, place.racks()).unwrap();
    let (racks, _own) = place.starts();
    assert!(matches!(racks.list(), Some(Err(_))));
    assert!(racks.save(growl()).is_err());
    is_there();
    assert!(outside.join(REMOVED).is_dir());
}

#[test]
fn one_gets_another_name_and_a_name_thats_there_stays_where_it_is() {
    let place = Place::new();
    let (racks, own) = place.starts();
    racks.save(growl()).unwrap();
    let mut asked = growl();
    asked.rack.name = "Émile".into();
    racks.save(asked).unwrap();

    for name in ["growl", " GROWL "] {
        let taken = Err(NotDone::Taken(1, "Growl".into()));
        assert_eq!(racks.rename(2, name), taken);
    }
    assert_eq!(
        racks.rename(1, "émile"),
        Err(NotDone::Taken(2, "Émile".into()))
    );
    for name in ["", "  ", "Gr\nowl", &"g".repeat(201)] {
        assert_eq!(racks.rename(1, name), Err(NotDone::BadName), "{name:?}");
    }
    assert_eq!(racks.rename(7, "Snarl"), Err(NotDone::Gone));
    // Its own name isn't taken by itself.
    racks.rename(1, "GROWL").unwrap();
    assert_eq!(place.says("1"), GROWL.replace("Growl", "GROWL"));
    racks.rename(1, &"g".repeat(200)).unwrap();
    racks.rename(1, "Snarl").unwrap();
    let all = [right(1, "Snarl"), right(2, "Émile")];
    assert_eq!(names(&racks), all);
    drop((racks, own));
    assert_eq!(names(&place.starts().0), all);
    assert_eq!(place.says("1"), GROWL.replace("Growl", "Snarl"));
}

/// Nothing in the file is lost, and its recordings aren't touched.
#[test]
fn one_takes_the_place_of_another_and_gives_it_back() {
    let place = Place::new();
    let (racks, _own) = place.starts();
    racks.save(growl()).unwrap();
    let recording = place.racks().join("1").join(SAMPLES);
    fs::create_dir(&recording).unwrap();
    fs::write(recording.join("one"), "one").unwrap();
    for _ in 0..2 {
        racks.save(growl()).unwrap();
    }

    assert!(racks.replace(2, 2).is_err());
    assert_eq!(racks.replace(2, 9), Err(NotDone::Gone));
    racks.replace(2, 1).unwrap();
    assert_eq!(names(&racks), [right(2, "Growl"), right(3, "Growl 3")]);
    racks.bring_back(1).unwrap();
    let as_before = [right(1, "Growl"), right(2, "Growl 2"), right(3, "Growl 3")];
    assert_eq!(names(&racks), as_before);
    assert_eq!(place.says("1"), GROWL);
    assert_eq!(fs::read(recording.join("one")).unwrap(), b"one");

    // Its old name went to another meanwhile.
    racks.replace(2, 1).unwrap();
    racks.rename(3, "Growl 2").unwrap();
    racks.bring_back(1).unwrap();
    assert_eq!(names(&racks)[1], right(2, "Growl 3"));

    // Only the one that replaced it changes its name, and only if nobody gave it another.
    racks.replace(2, 1).unwrap();
    racks.rename(2, "Snarl").unwrap();
    racks.bring_back(1).unwrap();
    assert_eq!(names(&racks)[..2], [right(1, "Growl"), right(2, "Snarl")]);
    racks.replace(2, 1).unwrap();
    racks.replace(3, 2).unwrap();
    racks.bring_back(1).unwrap();
    assert_eq!(names(&racks), [right(1, "Growl"), right(3, "Growl")]);
    // One that was only removed takes no name back.
    racks.remove(1).unwrap();
    racks.bring_back(1).unwrap();
    assert_eq!(names(&racks), [right(1, "Growl"), right(3, "Growl")]);
}

#[test]
fn one_that_cant_be_used_is_never_renamed_or_replaced() {
    let place = Place::new();
    let newer = GROWL.replace(r#""version":1"#, r#""version":2"#);
    place.has(1, &newer);
    place.has(2, "half a li");
    place.has(3, GROWL);
    let (racks, _own) = place.starts();
    let before = names(&racks);
    let cant = |went| assert!(matches!(went, Err(NotDone::CantUse(_))), "{went:?}");
    for number in [1, 2] {
        cant(racks.rename(number, "Snarl"));
        cant(racks.replace(3, number));
        cant(racks.replace(number, 3));
    }
    // And one that somebody has put there since it was read.
    fs::write(place.racks().join("3").join(RACK), &newer).unwrap();
    cant(racks.rename(3, "Snarl"));
    assert_eq!(names(&racks), before);
    assert_eq!((place.says("1"), place.says("3")), (newer.clone(), newer));
    assert_eq!(place.says("2"), "half a li");
}

/// At each step of replacing one and of bringing it back, what's on the disk then is what dawai finds when it next starts.
#[test]
fn a_crash_while_one_is_replaced_leaves_two_and_never_none() {
    let place = Place::new();
    let both = |place: &Place| {
        let (racks, own) = place.starts();
        let all = names(&racks);
        drop((racks, own));
        all
    };
    let (racks, own) = place.starts();
    racks.save(growl()).unwrap();
    racks.save(growl()).unwrap();
    drop((racks, own));
    // Halfway through writing the name.
    let half = place.racks().join("2").join(format!("{RACK}.new"));
    fs::write(&half, &GROWL[..70]).unwrap();
    assert_eq!(both(&place), [right(1, "Growl"), right(2, "Growl 2")]);

    // It has the name, and the older one can't go: nothing may be left of it then.
    let (racks, own) = place.starts();
    let removed = place.racks().join(REMOVED);
    fs::write(&removed, "in the way").unwrap();
    assert!(matches!(racks.replace(2, 1), Err(NotDone::Couldnt(_))));
    assert_eq!(names(&racks), [right(1, "Growl"), right(2, "Growl 2")]);
    assert_eq!(place.says("2"), GROWL.replace("Growl", "Growl 2"));
    fs::remove_file(&removed).unwrap();
    // The newer one can't get the name, so the older one stays.
    let its = place.racks().join("2").join(RACK);
    fs::rename(&its, place.racks().join("away")).unwrap();
    assert!(matches!(racks.replace(2, 1), Err(NotDone::Couldnt(_))));
    fs::rename(place.racks().join("away"), &its).unwrap();
    assert_eq!(names(&racks), [right(1, "Growl"), right(2, "Growl 2")]);
    // The same as at first, and a crash once it has the name.
    racks.0.renames(2, "Growl").unwrap();
    drop((racks, own));
    assert_eq!(both(&place), [right(1, "Growl"), right(2, "Growl")]);

    // It's back, and the other hasn't got its own name back yet.
    let (racks, own) = place.starts();
    racks.rename(2, "Growl 2").unwrap();
    racks.replace(2, 1).unwrap();
    racks.0.list().replaced.clear();
    racks.bring_back(1).unwrap();
    drop((racks, own));
    assert_eq!(both(&place), [right(1, "Growl"), right(2, "Growl")]);
    assert_eq!(place.says("1"), GROWL);
}

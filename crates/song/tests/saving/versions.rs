//! Versions: each is the whole song at one change, whatever becomes of the disk, and none is ever lost or written over.
use crate::beside::use_it;
use crate::common::disk::{Left, Pretend};
use crate::common::{all_nodes, by, set};
use crate::{is_same, open, rename};
use song::saving::testing::Steps;
use song::saving::{
    BesideLine, CantUse, CantVersion, Did, Ending, MadeVersion, NewVersion, OnVersion, Opened,
    make, version_name,
};
use song::*;
use std::path::Path;
use std::sync::Arc;

pub fn new(name: Option<&str>) -> NewVersion {
    NewVersion {
        name: name.map(String::from),
        date: 1_798_453_200_000,
        who: Who::new("a7"),
        called: Some("Moss".into()),
    }
}

fn made(version: u64, same: bool) -> Result<MadeVersion, CantVersion> {
    Ok(MadeVersion { version, same })
}

fn tempo(song: &mut Song, bpm: &str) -> u64 {
    let id = song.records().of(Kind::Tempo).next().unwrap().0;
    let step = set(&id.to_string(), "bpm", bpm);
    song.edit(vec![step], by("person")).unwrap().unwrap()
}

/// The two files of a version, if it has its number.
fn files(disk: &mut Pretend, number: u64) -> Option<[Vec<u8>; 2]> {
    let both = ["song.jsonl", "version.json"].map(|name| format!("versions/{number}/{name}"));
    let folder = format!("versions/{number}/");
    disk.has(&folder)
        .then(|| both.map(|name| disk.file(&name).clone()))
}

/// The song in a file like that.
pub fn song_in(file: &[u8], nodes: Arc<Nodes>) -> Records {
    let mut steps = Steps::make(Pretend::default(), &Song::new(nodes.clone())).unwrap();
    *steps.disk().file("song.jsonl") = file.to_vec();
    steps.disk().remove("history.jsonl");
    let (song, ..) = Steps::open(steps.disk().clone(), nodes).unwrap();
    song.records().clone()
}

/// A song with a recording and a version that has it, and then another tempo.
fn with_one() -> (Song, Steps<Pretend>) {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    let take = steps.add_sample(b"a take", Ending::Wav).unwrap();
    use_it(&mut song, &take);
    steps.add(&song).unwrap();
    assert_eq!(steps.make_version(&new(Some("First"))), made(1, false));
    tempo(&mut song, "90.0");
    steps.add(&song).unwrap();
    (song, steps)
}

/// Opens what was left. The song is whole, the first version is as it was, and every other has just what it was to have.
fn is_whole(disk: Pretend, song: &Song, first: &[Vec<u8>; 2], second: &[u8]) -> usize {
    let (found, mut steps, notes) = open(disk).unwrap();
    assert_eq!(notes, []);
    is_same(song, &found);
    let all = steps.versions().unwrap().all;
    assert!(all.iter().all(|one| one.cant.is_none()), "{all:?}");
    assert_eq!(files(steps.disk(), 1).as_ref(), Some(first));
    for one in &all[..all.len() - 1] {
        let [its, _] = files(steps.disk(), one.number).unwrap();
        assert!(its == second, "{}", one.number);
    }
    assert_eq!(steps.disk().files("samples").len(), 1);
    // What was left half done is gone, and it takes another.
    assert_eq!(steps.disk().files("versions/new"), [""; 0]);
    let count = all.len();
    let is_new = count == 1;
    let next = steps.make_version(&new(None));
    assert_eq!(next, made(2, !is_new));
    count
}

#[test]
fn a_crash_leaves_a_whole_version_or_none() {
    let (song, mut steps) = with_one();
    let first = files(steps.disk(), 1).unwrap();
    steps.disk().moments = Some(vec![]);
    assert_eq!(steps.make_version(&new(None)), made(2, false));
    let told = steps.disk().moments.as_ref().unwrap().len();
    let [second, _] = files(steps.disk(), 2).unwrap();
    assert!(song_in(&second, all_nodes()) == *song.records());
    let (mut with, mut without) = (0, 0);
    for (n, moment) in steps.disk().moments.take().unwrap().iter().enumerate() {
        let unsure = moment.unsure();
        let left = [
            Left::Part(0),
            Left::Part(unsure / 2),
            Left::Part(unsure),
            Left::Empty,
            Left::SecondHalf,
        ];
        let ways = (0..moment.ways()).flat_map(|way| left.map(|left| moment.crash(way, left)));
        for disk in ways.chain([moment.killed()]) {
            match is_whole(disk, &song, &first, &second) {
                1 => without += 1,
                _ => with += 1,
            }
        }
        if n + 1 == told {
            // From here on it was said to be there.
            assert_eq!(moment.ways(), 1);
            assert!(files(&mut moment.crash(0, Left::Part(0)), 2).is_some());
        }
    }
    assert!(with > 0 && without > 0, "{with} {without}");
}

/// Each step fails in turn, alone and with those after it. Whoever asked hears of it, and then it goes as if nothing had been.
#[test]
fn a_disk_that_says_no_loses_no_version() {
    let (song, _) = with_one();
    for long in [1, 99] {
        let mut failed = 0;
        for at in 0.. {
            let (_, mut steps) = with_one();
            let first = files(steps.disk(), 1).unwrap();
            let from = steps.disk().steps() + at;
            steps.disk().fails = from..from + long;
            let went = steps.make_version(&new(None));
            let any = !steps.disk().failed.is_empty();
            assert_eq!(went.is_err(), any, "{went:?}");
            steps.disk().fails = 0..0;
            if !any {
                assert_eq!(went, made(2, false));
                break;
            }
            failed += 1;
            assert_eq!(files(steps.disk(), 1).unwrap(), first);
            // If only the very last step failed, it's there, and this makes sure of it.
            let is_there = files(steps.disk(), 2).is_some();
            assert_eq!(steps.make_version(&new(None)), made(2, is_there));
            let [second, _] = files(steps.disk(), 2).unwrap();
            assert!(song_in(&second, all_nodes()) == *song.records());
            // And so does naming one.
            let from = steps.disk().steps() + at;
            steps.disk().fails = from..from + long;
            let went = steps.name_version(1, Some("Other".into()));
            steps.disk().fails = 0..0;
            let (_, mut again, _) = open(steps.disk().clone()).unwrap();
            let all = again.versions().unwrap();
            assert_eq!(all.all, steps.versions().unwrap().all);
            let name = all.all[1].about.as_ref().unwrap().name.as_deref();
            assert!(name == Some("Other") || went.is_err() && name == Some("First"));
            let [its, _] = files(steps.disk(), 1).unwrap();
            assert!(its == first[0]);
        }
        assert!(failed >= 9, "{failed}");
    }
}

#[test]
fn a_full_disk_has_no_half_of_a_version() {
    let (song, mut steps) = with_one();
    let first = files(steps.disk(), 1).unwrap();
    let most = first[0].len() + first[1].len();
    let mut refused = 0;
    for room in (0..most + 200).step_by(97) {
        let mut steps = open(steps.disk().clone()).unwrap().1;
        let used = steps.disk().used();
        steps.disk().room = Some(used + room);
        let went = steps.make_version(&new(None));
        if went != made(2, false) {
            assert_eq!(went, Err(CantVersion::DiskFull));
            // The song needs that room.
            assert_eq!(steps.disk().used(), used);
            assert!(files(steps.disk(), 2).is_none());
            refused += 1;
            steps.disk().room = None;
            assert_eq!(steps.make_version(&new(None)), made(2, false));
        }
        let [second, _] = files(steps.disk(), 2).unwrap();
        assert!(song_in(&second, all_nodes()) == *song.records());
        assert_eq!(files(steps.disk(), 1).unwrap(), first);
    }
    assert!(refused > 3, "{refused}");
}

fn on(steps: &mut Steps<Pretend>) -> Option<(u64, bool)> {
    let on = steps.versions().unwrap().on;
    on.map(|OnVersion { version, changed }| (version, changed))
}

/// As it is now, and as it is once the song is opened again.
fn on_again(song: &Song, steps: &mut Steps<Pretend>) -> Option<(u64, bool)> {
    steps.add(song).unwrap();
    let now = on(steps);
    let mut again = open(steps.disk().clone()).unwrap().1;
    assert_eq!(on(&mut again), now);
    now
}

#[test]
fn another_is_only_made_if_something_has_changed() {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    assert_eq!(on_again(&song, &mut steps), None);
    assert_eq!(steps.make_version(&new(None)), made(1, false));
    assert_eq!(on_again(&song, &mut steps), Some((1, false)));
    // What it's called doesn't count.
    rename(&mut song, "Evening");
    assert_eq!(on_again(&song, &mut steps), Some((1, false)));
    assert_eq!(steps.make_version(&new(None)), made(1, true));
    let change = tempo(&mut song, "90.0");
    assert_eq!(on_again(&song, &mut steps), Some((1, true)));
    let undone = song.undo(change, by("person")).unwrap();
    assert_eq!(on_again(&song, &mut steps), Some((1, false)));
    assert_eq!(steps.make_version(&new(None)), made(1, true));
    song.undo(undone, by("person")).unwrap();
    // Something that's made, and then gone again.
    let scene = song.new_id(Kind::Section);
    let step = crate::common::make(scene, "name=Intro at=0q");
    song.edit(vec![step], by("person")).unwrap();
    assert_eq!(on_again(&song, &mut steps), Some((1, true)));
    assert_eq!(steps.make_version(&new(None)), made(2, false));
    song.edit(vec![Step::Remove(scene)], by("person")).unwrap();
    assert_eq!(on_again(&song, &mut steps), Some((2, true)));
    assert_eq!(steps.make_version(&new(None)), made(3, false));
    let all = steps.versions().unwrap().all;
    let from: Vec<_> = all
        .iter()
        .map(|one| one.about.as_ref().unwrap().from)
        .collect();
    assert_eq!(from, [Some(2), Some(1), None]);
}

/// The song becomes this version, and the line that says so is written, as dawai does it. The change's number.
fn opens(song: &mut Song, steps: &mut Steps<Pretend>, number: u64) -> u64 {
    let version = steps.read_version(number).unwrap();
    let change = song.becomes(&version.song, "opened it", by("person"));
    let change = change.unwrap().unwrap();
    // It's that version, all but the name.
    let mut same = song.clone();
    rename(&mut same, "Dusk");
    assert!(*same.records() == version.song);
    steps.add(song).unwrap();
    steps.beside.add(opened_line(number, change));
    steps.write_beside().unwrap();
    change
}

/// This change opened this version.
pub fn opened_line(version: u64, change: u64) -> BesideLine {
    BesideLine {
        after: change,
        date: 1_798_453_200_000,
        who: Who::new("p1"),
        name: None,
        did: Did::OpenedVersion { version, change },
    }
}

/// The song is on the one that was opened last, also after a restart, and that goes along with Undo.
#[test]
fn the_song_is_on_the_version_that_was_opened() {
    let mut song = Song::new(all_nodes());
    let mut steps = Steps::make(Pretend::default(), &song).unwrap();
    rename(&mut song, "Dusk");
    let scene = song.new_id(Kind::Section);
    let step = crate::common::make(scene, "name=Intro at=0q");
    song.edit(vec![step], by("person")).unwrap();
    steps.add(&song).unwrap();
    assert_eq!(steps.make_version(&new(Some("First"))), made(1, false));
    song.edit(vec![Step::Remove(scene)], by("person")).unwrap();
    tempo(&mut song, "90.0");
    steps.add(&song).unwrap();
    assert_eq!(steps.make_version(&new(None)), made(2, false));
    rename(&mut song, "Evening");
    assert_eq!(on_again(&song, &mut steps), Some((2, false)));
    let both = [1, 2].map(|n| files(steps.disk(), n).unwrap());

    // What's gone comes back with the id it had, and nothing new gets that one.
    let before = song.records().clone();
    let opened = opens(&mut song, &mut steps, 1);
    assert!(song.records().get(scene).is_some());
    assert!(song.new_id(Kind::Section).number() > scene.number());
    let name = song.records().get(Id::SONG).unwrap().get("name").cloned();
    assert_eq!(name, Some("Evening".into()));
    assert_eq!(on_again(&song, &mut steps), Some((1, false)));
    assert_eq!(steps.make_version(&new(None)), made(1, true));
    let change = tempo(&mut song, "70.0");
    assert_eq!(on_again(&song, &mut steps), Some((1, true)));
    song.undo(change, by("person")).unwrap();
    assert_eq!(on_again(&song, &mut steps), Some((1, false)));

    let undone = song.undo(opened, by("person")).unwrap();
    assert!(*song.records() == before);
    assert_eq!(on_again(&song, &mut steps), Some((2, false)));
    song.undo(undone, by("person")).unwrap();
    assert_eq!(on_again(&song, &mut steps), Some((1, false)));

    // Without the line it's the one that was made last, and no work is taken for saved.
    let mut lost = steps.disk().clone();
    lost.remove("beside.jsonl");
    assert_eq!(on(&mut open(lost).unwrap().1), Some((2, true)));

    // The next one grew from the one that was opened, and then the song is on that.
    tempo(&mut song, "80.0");
    steps.add(&song).unwrap();
    assert_eq!(steps.make_version(&new(None)), made(3, false));
    assert_eq!(on_again(&song, &mut steps), Some((3, false)));
    let all = steps.versions().unwrap().all;
    assert_eq!(all[0].about.as_ref().unwrap().from, Some(1));
    assert_eq!([1, 2].map(|n| files(steps.disk(), n).unwrap()), both);
}

#[test]
fn a_version_that_cant_be_read_isnt_opened() {
    let (_, mut steps) = with_one();
    let no = |steps: &mut Steps<Pretend>, number| steps.read_version(number).err();
    assert_eq!(no(&mut steps, 2), Some(CantVersion::NotThere));
    assert_eq!(no(&mut steps, 1), None);
    steps.disk().file("versions/1/song.jsonl")[40] ^= 1;
    let damaged = CantUse::Damaged;
    assert_eq!(no(&mut steps, 1), Some(CantVersion::Cant(damaged)));
    assert_eq!(steps.versions().unwrap().all[0].cant, Some(damaged));
}

#[test]
fn a_version_says_who_made_it_and_gets_another_name() {
    let (_, mut steps) = with_one();
    let about = |steps: &mut Steps<Pretend>| {
        let mut again = open(steps.disk().clone()).unwrap().1;
        again.versions().unwrap().all.remove(0).about.unwrap()
    };
    let before = about(&mut steps);
    assert_eq!(before.name.as_deref(), Some("First"));
    assert_eq!(
        (before.who.id(), before.called.as_deref()),
        ("a7", Some("Moss"))
    );
    assert_eq!(before.date, 1_798_453_200_000);
    let name = version_name(" Bass \"B\" \\ é ").unwrap();
    steps.name_version(1, name.clone()).unwrap();
    assert_eq!(about(&mut steps).name.as_deref(), Some("Bass \"B\" \\ é"));
    steps.name_version(1, version_name(" ").unwrap()).unwrap();
    assert_eq!(about(&mut steps).name, None);
    assert_eq!(steps.name_version(2, name), Err(CantVersion::NotThere));
    assert!(version_name("two\nlines").is_err() && version_name(&"n".repeat(81)).is_err());
    // A person's name isn't in it: they may not want it passed on.
    let person = NewVersion {
        who: Who::new("p1"),
        called: Some("Anna".into()),
        ..new(None)
    };
    assert_eq!(steps.make_version(&person), made(2, false));
    let [_, its] = files(steps.disk(), 2).unwrap();
    assert!(!String::from_utf8(its).unwrap().contains("Anna"));
}

/// They're listed as that, and stay as they are. The next one takes none of their numbers.
#[test]
fn a_version_that_cant_be_read_is_never_touched() {
    type Spoils = fn(&mut Pretend);
    let damaged = CantUse::Damaged;
    let spoils: [(Spoils, CantUse); 6] = [
        (|disk| disk.file("versions/1/version.json").clear(), damaged),
        (|disk| disk.remove("versions/1/version.json"), damaged),
        (|disk| disk.remove("versions/1/song.jsonl"), damaged),
        (
            |disk| disk.file("versions/1/song.jsonl").truncate(99),
            damaged,
        ),
        (
            |disk| {
                let its = disk.file("versions/1/version.json");
                let text = String::from_utf8(its.clone()).unwrap();
                *its = text.replace("\"version\":1", "\"version\":2").into_bytes();
            },
            CantUse::Newer,
        ),
        (
            |disk| {
                let its = disk.file("versions/1/version.json");
                let text = String::from_utf8(its.clone()).unwrap();
                *its = text.replace("\"who\"", "\"likes\":3,\"who\"").into_bytes();
            },
            CantUse::Newer,
        ),
    ];
    for (spoil, cant) in spoils {
        let mut disk = with_one().1.disk().clone();
        spoil(&mut disk);
        let whole = ["song.jsonl", "version.json"].map(|name| format!("versions/1/{name}"));
        let before = whole
            .clone()
            .map(|name| disk.has(&name).then(|| disk.file(&name).clone()));
        let mut steps = open(disk).unwrap().1;
        assert_eq!(steps.versions().unwrap().all[0].cant, Some(cant));
        let named = steps.name_version(1, None);
        assert_eq!(named, Err(CantVersion::Cant(cant)));
        assert_eq!(steps.make_version(&new(None)), made(2, false));
        let disk = steps.disk();
        let after = whole.map(|name| disk.has(&name).then(|| disk.file(&name).clone()));
        assert_eq!(after, before);
    }
}

/// One that the song is on is only said to have it if it does.
#[test]
fn a_version_thats_damaged_later_doesnt_count_as_the_same() {
    let (_, mut steps) = with_one();
    assert_eq!(steps.make_version(&new(None)), made(2, false));
    assert_eq!(steps.make_version(&new(None)), made(2, true));
    steps.disk().file("versions/2/song.jsonl")[40] ^= 1;
    assert_eq!(steps.make_version(&new(None)), made(3, false));
    let all = steps.versions().unwrap().all;
    let cant: Vec<_> = all.iter().map(|one| one.cant).collect();
    assert_eq!(cant, [None, Some(CantUse::Damaged), None]);
}

/// By the thread that saves, in a real folder, while edits go on coming. Each has the song as it was when it was asked for.
#[test]
fn a_version_made_while_edits_come_is_the_song_at_one_change() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let folder = folder.join(format!("versions-{}.dawai", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder); // from a test that was stopped
    let Opened {
        mut song,
        mut saver,
        ..
    } = make(&folder, all_nodes()).unwrap();
    let mut asked = vec![];
    for n in 0..100 {
        tempo(&mut song, &format!("{}.0", 60 + n));
        saver.save(&song);
        if n % 20 == 0 {
            let told = saver.make_version(&song, new(None));
            asked.push((told, song.records().clone()));
        }
    }
    // Also one that's asked for right before it's closed.
    let last = asked.len() as u64;
    saver.close(&song).unwrap();
    for (n, (told, then)) in (1..).zip(asked) {
        assert_eq!(told.recv().unwrap(), made(n, false));
        let its = std::fs::read(folder.join(format!("versions/{n}/song.jsonl"))).unwrap();
        assert!(song_in(&its, all_nodes()) == then, "{n}");
    }
    let opened = song::saving::open(&folder, all_nodes()).unwrap();
    assert_eq!(opened.notes, []);
    is_same(&song, &opened.song);
    while opened.saver.versions().is_none() {
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let all = opened.saver.versions().unwrap();
    assert_eq!(
        all.on.unwrap(),
        OnVersion {
            version: last,
            changed: true
        }
    );
    drop(opened);
    std::fs::remove_dir_all(&folder).unwrap();
}

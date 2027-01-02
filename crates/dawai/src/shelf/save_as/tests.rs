//! "Save as" with the disk, the kept songs of older dawais, and what's heard meanwhile. What it does between two steps is tested in
//! `song`, and what windows hear in `tests/together/save_as.rs`.
use super::*;
use crate::folder;
use crate::library::tests::Place as Songs;
use crate::open_song::saves_as;
use crate::owner::Owner;
use crate::shelf::ENDS;
use crate::{Moves, OpenSong, You, test_song};
use song::saving::{self, Ending, Half, Opened, Whole};
use song::{Id, Kind, Step};
use stage::{Ask, When};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

/// Only so that a test that's wrong ends.
const LONG: Duration = Duration::from_secs(60);

/// A disk that can't look and rename at once still never has anything replaced.
#[test]
fn a_folder_never_gets_a_name_thats_taken() {
    let place = Songs::new();
    let [from, to] = ["half", "Rain"].map(|name| place.sounds().join(name));
    let cant = |_: &Path, _: &Path| Err(ErrorKind::Unsupported.into());
    fs::create_dir(&from).unwrap();
    // An ordinary rename takes the place of an empty folder.
    fs::create_dir(&to).unwrap();
    let went = gives_name(&from, &to, cant);
    assert_eq!(went.unwrap_err().kind(), ErrorKind::AlreadyExists);
    let went = gives_name(&from, &to, mac::rename_onto_nothing);
    assert_eq!(went.unwrap_err().kind(), ErrorKind::AlreadyExists);
    assert!(from.exists());
    fs::remove_dir(&to).unwrap();
    gives_name(&from, &to, cant).unwrap();
    assert!(to.exists() && !from.exists());
}

fn are_the_same(one: &Opened, other: &Opened) {
    assert!(one.song.records().iter().eq(other.song.records().iter()));
    assert!(one.song.since(0).eq(other.song.since(0)));
    for change in one.song.since(0) {
        let undone = [one, other].map(|one| one.song.undone_by(change.number));
        assert_eq!(undone[0], undone[1]);
    }
    assert!(one.people == other.people);
    let lines = |one: &Opened| {
        let all = one.beside.lines();
        all.map(|(_, line)| line.clone()).collect::<Vec<_>>()
    };
    assert_eq!(lines(one), lines(other));
}

/// What two dawais of 24 December 2026 left behind, whole and with their oldest changes gone.
#[test]
fn a_song_of_an_older_dawai_is_the_same_in_its_new_folder() {
    for (version, gone) in [("a2ed9248", 0), ("172e4a70", 0), ("a2ed9248", 2)] {
        let place = Songs::new();
        let [old, new] = ["Song", "Dusk"].map(|name| place.sounds().join(format!("{name}.{ENDS}")));
        let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/old");
        let kept = kept.join(version).join("Song.dawai");
        fs::create_dir(&old).unwrap();
        for file in fs::read_dir(kept).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), old.join(file.file_name())).unwrap();
        }
        if gone > 0 {
            let history = old.join("history.jsonl");
            let all = fs::read_to_string(&history).unwrap();
            let start = format!("{{\"dawai\":\"history\",\"version\":1,\"after\":{gone}}}");
            let rest = all.lines().skip(1 + gone).map(String::from);
            let lines: Vec<String> = [start].into_iter().chain(rest).collect();
            fs::write(&history, lines.join("\n") + "\n").unwrap();
        }

        let opens = |at: &Path| saving::open(at, translator::nodes()).unwrap();
        let mut open = opens(&old);
        assert_eq!(open.song.since(0).count(), 4 - gone);
        let whole = Whole::of(&open.song, &open.people, &open.beside);
        let helps = Arc::new(SavingAs::new("Dusk", |_| {}));
        let mut half = Half::make(&new, whole, [], &open.samples, helps).unwrap();
        let samples = open.samples.clone();
        let held = half.holds(&samples).unwrap();
        let went = open.saver.goes_on_in(&open.song, half);
        let went = went.recv_timeout(LONG).unwrap().unwrap();
        drop(held);
        assert!(went.left_out.is_empty(), "{went:?}");
        went.closes.close().unwrap();
        open.saver.close(&open.song).unwrap();
        are_the_same(&opens(&old), &opens(&new));
    }
}

/// A song that's open from a folder, as dawai has it, on a thread of its own.
fn plays_from(place: &Songs, name: &str) -> Owner {
    let at = place.sounds().join(format!("{name}.{ENDS}"));
    let mut song = test_song(1).unwrap();
    let by = song::By::new(&song::Who::new("a1"), 0, 1);
    let called = vec![Step::set(Id::SONG, "name", name)];
    song.edit(called, by).unwrap();
    let made = saving::make_from(&at, song).unwrap();
    // Something to copy, so that it isn't done in between two pieces of sound.
    let sound = vec![1; 20_000_000];
    made.samples.add(&*sound, Ending::Flac).unwrap();
    made.saver.close(&made.song).unwrap();
    let opened = saving::open(&at, translator::nodes()).unwrap();
    let own = folder::open(&place.sounds().with_file_name(format!("data of {name}"))).unwrap();
    let shelf = Shelf::new(Some(place.sounds()), opened.place.clone(), &own, 1_000_000);
    let owner = Owner::start(crate::windows("run".into(), &You::nobody()), move || {
        let mut song = OpenSong::opened(opened, Moves::Steps, You::nobody());
        song.has_shelf(shelf);
        song
    });
    let owner = owner.unwrap();
    owner.ask(|song| song.play().unwrap()).unwrap();
    owner
}

fn hears(owner: &Owner, samples: usize) -> Vec<[f32; 2]> {
    let heard = owner.ask(move |song| {
        let mut heard = vec![];
        let went = song.go_on(samples, |piece| heard.extend_from_slice(piece));
        went.unwrap();
        heard
    });
    heard.unwrap()
}

/// The same song plays twice, and one of them is saved under another name while somebody turns a knob in both. Nothing of that is heard.
#[test]
fn the_sound_goes_on_as_if_nothing_had_been() {
    let place = Songs::new();
    let [goes, stays] = ["Rain", "Hail"].map(|name| plays_from(&place, name));
    let mut heard = [hears(&goes, 10_000), hears(&stays, 10_000)];

    let (tell, told) = channel();
    let back = goes.back();
    let saves = thread::spawn(move || {
        let saving = Arc::new(SavingAs::new("Dusk", |_| {}));
        let went = saves_as(&back, 0, saving, |there, _| {
            there.saves_as_in("Dusk", None, None)
        });
        tell.send(()).unwrap();
        went.map_err(|_| "it's refused")
    });
    let since = Instant::now();
    let (mut pieces, mut after) = (0, 0);
    while after < 200 {
        assert!(since.elapsed() < LONG, "it's never done");
        let turns = 400.0 + 100.0 * f64::from(pieces % 20);
        for (owner, heard) in [&goes, &stays].into_iter().zip(&mut heard) {
            let turn = move |song: &mut OpenSong| {
                let mut nodes = song.stage().song().records().of(Kind::Node);
                let filter = nodes.find(|(_, node)| node.get("is") == Some(&"filter".into()));
                let filter = filter.unwrap().0;
                drop(nodes);
                let by = song::By::new(&song::Who::new("a1"), 0, 1);
                let step = vec![Step::set(filter, "set.cutoff", turns)];
                song.edit(step, Ask::agent(by).at(When::Now)).unwrap();
            };
            owner.ask(turn).unwrap();
            heard.extend(hears(owner, 300));
        }
        pieces += 1;
        after += u32::from(after > 0 || told.try_recv().is_ok());
    }
    let done = saves.join().unwrap().unwrap();
    assert_eq!((done.song, done.left_out.len()), (2, 0));
    let [goes_on, stayed] = heard;
    assert!(stayed.iter().any(|both| both[0].abs() > 0.01));
    assert!(goes_on == stayed, "something else is heard");

    // Both songs are there, and the old one has nothing that came after.
    goes.stop().unwrap();
    stays.stop().unwrap();
    let count = |name: &str| {
        let at = place.sounds().join(format!("{name}.{ENDS}"));
        let opened = saving::open(&at, translator::nodes()).unwrap();
        let last = opened.song.since(0).next_back();
        last.map_or(0, |change| change.number)
    };
    let [old, new] = ["Rain", "Dusk"].map(count);
    assert!(old < new, "{old} {new}");
}

//! A song's recordings are read while it's open: what's heard of them, and what's said of those that can't come.
use common::{BEAT, Desk, RATE, by};
use dawai::memory::Memory;
use dawai::outside;
use dawai::recordings::{Find, Reader, State, find_in};
use dawai::{Moves, OpenSong, Owner};
use serde_json::Value as Json;
use song::saving::{self, Ending, Opened};
use song::{Id, Kind, Part, Song, Step};
use sound_files::NewWav;
use stage::{Ask, When};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::thread::sleep;
use std::time::{Duration, Instant};

#[path = "../../translator/tests/common/mod.rs"]
mod common;

/// A folder for recordings, that's gone after the test.
struct Files(PathBuf);

impl Files {
    fn new() -> Files {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("recordings-{}-{n}", std::process::id());
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(&folder).unwrap();
        Files(folder)
    }

    /// A second of one level.
    fn make(&self, name: &str) {
        // What's there is never written over.
        let _ = fs::remove_file(self.0.join(name));
        let mut wav = NewWav::create(&self.0.join(name), RATE).unwrap();
        wav.add(&vec![[0.25; 2]; RATE as usize]).unwrap();
        wav.finish().unwrap();
    }

    /// Saves this song in a folder of its own, with a second of sound as its recording.
    fn keep(&self, name: &str, song: Song) -> PathBuf {
        self.kept(name, song).0
    }

    /// What that recording is called. It comes from what's in it, so it's the same in any song.
    fn fingerprint(&self) -> String {
        self.kept("Empty", Song::new(translator::nodes())).1
    }

    fn kept(&self, name: &str, song: Song) -> (PathBuf, String) {
        self.make("one.wav");
        let folder = self.0.join(name);
        let made = saving::make_from(&folder, song).unwrap();
        let wav = fs::File::open(self.0.join("one.wav")).unwrap();
        let file = made.samples.add(wav, Ending::Wav).unwrap();
        (folder, file)
    }

    fn find(&self) -> Find {
        Find::once(self.finds())
    }

    fn finds(&self) -> impl Fn(&str) -> Result<Option<PathBuf>, String> + Send + use<> {
        let folder = self.0.clone();
        move |file| Ok(Some(folder.join(file)).filter(|path| path.exists()))
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const LOTS: u64 = 1 << 30;

fn open(song: Song, limit: u64, find: Find) -> Owner {
    let reader = Reader::start(Memory::new(limit), find).unwrap();
    let make = move || OpenSong::new(song, Moves::Steps).read_by(reader);
    Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap()
}

/// A track that plays this recording for a beat, from this beat on.
fn plays(desk: &mut Desk, file: &str, at: f64) -> Id {
    let track = desk.track(file);
    let sample = desk.sample(file, vec![[0.0; 2]; RATE as usize], &[]);
    let kit = desk.node(track, "notes", &[]);
    let sampler = desk.node(kit, "sampler", &[]);
    desk.entry(sampler, "samples", Some(1.0), &[("sample", sample.into())]);
    desk.cable(sampler, kit);
    let mute = desk.own(track, Part::Mute);
    desk.cable(kit, mute);
    let clip = desk.clip(track, at, 1.0, 1.0, 0.0);
    desk.notes(clip, &[(0.0, 1.0, 60, 127)]);
    sample
}

/// Until nothing is being read any more.
fn all_read(owner: &Owner) {
    let since = Instant::now();
    // The first look at the song comes after the first question.
    owner.ask(|_| ()).unwrap();
    while owner.ask(|song| song.is_reading()).unwrap() {
        assert!(since.elapsed() < Duration::from_secs(20), "it never ends");
        sleep(Duration::from_millis(2));
    }
}

/// The sound of all of it.
fn render(owner: &Owner) -> Vec<[f32; 2]> {
    let render = owner.ask(|song| song.to_render()).unwrap();
    let mut sound = vec![];
    render.run(|piece| sound.extend_from_slice(piece)).unwrap();
    sound
}

/// How loud it is in the middle of this beat.
fn loud(sound: &[[f32; 2]], beat: usize) -> f32 {
    sound[beat * BEAT + BEAT / 2][0]
}

fn how(owner: &Owner) -> Json {
    let said = owner.ask(|song| outside::answer(song, r#"{"do":"how are you"}"#));
    serde_json::from_str(&said.unwrap()).unwrap()
}

#[test]
fn a_song_plays_the_recordings_that_are_there_and_names_the_others() {
    let files = Files::new();
    let mut desk = Desk::default();
    for (at, name) in ["one.wav", "two.wav"].into_iter().enumerate() {
        plays(&mut desk, name, at as f64 * 2.0);
        files.make(name);
    }
    let there = open(desk.song.clone(), LOTS, files.find());
    all_read(&there);
    let whole = render(&there);
    assert!(loud(&whole, 0) > 0.05 && loud(&whole, 2) > 0.05);
    assert_eq!(how(&there)["recordings"][0]["is"], "loaded");

    // The same without one of them, or with one that's damaged.
    let wrong: [(&str, fn(&Path)); 2] = [
        ("missing", |path| fs::remove_file(path).unwrap()),
        ("can't be read", |path| fs::write(path, "text").unwrap()),
    ];
    for (is, harm) in wrong {
        files.make("one.wav");
        harm(&files.0.join("one.wav"));
        let owner = open(desk.song.clone(), LOTS, files.find());
        all_read(&owner);
        let rest = render(&owner);
        assert_eq!(loud(&rest, 0), 0.0, "{is}");
        assert_eq!(rest[2 * BEAT..], whole[2 * BEAT..], "{is}");
        let to = files.0.join(format!("{}.wav", is.len()));
        let said = owner.ask(move |song| outside::render(song, &to)).unwrap();
        let without = &said.unwrap()["without"];
        assert_eq!(without.as_array().unwrap().len(), 1, "{without}");
        assert_eq!(
            (&without[0]["is"], &without[0]["name"]),
            (&is.into(), &"one.wav".into())
        );
        let _ = fs::remove_file(files.0.join("one.wav"));
    }
}

#[test]
fn what_does_not_fit_says_how_much_is_used() {
    let files = Files::new();
    let mut desk = Desk::default();
    for (at, name) in ["one.wav", "two.wav"].into_iter().enumerate() {
        plays(&mut desk, name, at as f64 * 2.0);
        files.make(name);
    }
    // A second is 384,000 bytes.
    let owner = open(desk.song, 500_000, files.find());
    all_read(&owner);
    let sound = render(&owner);
    assert!(loud(&sound, 0) > 0.05 && loud(&sound, 2) == 0.0);
    let said = &how(&owner)["recordings"][1];
    assert_eq!(said["is"], "doesn't fit");
    let says = said["says"].as_str().unwrap();
    assert!(
        says.contains("two.wav") && says.contains("needs 1 MB"),
        "{says}"
    );
}

#[test]
fn nothing_waits_for_a_slow_one_and_then_it_comes_in() {
    let files = Files::new();
    files.make("one.wav");
    let mut desk = Desk::default();
    // A note that began without its recording stays silent, and the next one has it.
    for at in [0.0, 2.0] {
        plays(&mut desk, "one.wav", at);
    }
    let (go, waits) = channel::<()>();
    let find = files.finds();
    let slow = Find::once(move |file| {
        let _ = waits.recv();
        find(file)
    });
    let owner = open(desk.song, LOTS, slow);
    let go_on = |samples: usize| {
        let play = move |song: &mut OpenSong| {
            song.play().unwrap();
            let mut sound = vec![];
            song.go_on(samples, |piece| sound.extend_from_slice(piece))
                .unwrap();
            sound
        };
        owner.ask(play).unwrap()
    };
    // If any of this waited for the file, the test would never end.
    assert!(go_on(1_000).iter().all(|x| *x == [0.0; 2]));
    assert!(owner.ask(|song| song.is_reading()).unwrap());
    go.send(()).unwrap();
    all_read(&owner);
    let sound = go_on(2 * BEAT + BEAT / 2 - 1_000);
    assert!(sound.last().unwrap()[0] > 0.05, "it never came in");
}

/// While it plays. Nobody does anything for it, and it's no edit. Another file under the name isn't the recording.
#[test]
fn one_that_is_put_back_comes_in_by_itself() {
    let files = Files::new();
    let file = files.fingerprint();
    let mut desk = Desk::default();
    for at in [0.0, 2.0] {
        plays(&mut desk, &file, at);
    }
    let (folder, _) = files.kept("Song", desk.song);
    let (there, aside) = (folder.join("samples").join(&file), files.0.join("aside"));
    fs::rename(&there, &aside).unwrap();

    let opened = saving::open(&folder, translator::nodes()).unwrap();
    let often = Duration::from_millis(2);
    let find = find_in(opened.samples.clone()).looking_every(often, often);
    let reader = Reader::start(Memory::new(LOTS), find).unwrap();
    let make = move || OpenSong::opened(opened, Moves::Steps, dawai::You::nobody()).read_by(reader);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    all_read(&owner);
    let is = |owner: &Owner| how(owner)["recordings"][0]["is"].clone();
    let comes_to = |what: &str| {
        let since = Instant::now();
        while is(&owner) != what {
            assert!(!owner.ask(|song| song.is_reading()).unwrap());
            assert!(since.elapsed() < Duration::from_secs(20), "never {what}");
            sleep(Duration::from_millis(2));
        }
    };
    let go_on = |samples: usize| {
        let play = move |song: &mut OpenSong| {
            let mut sound = vec![];
            song.go_on(samples, |piece| sound.extend_from_slice(piece))
                .unwrap();
            sound
        };
        owner.ask(play).unwrap()
    };
    let edits = || {
        let count = |song: &mut OpenSong| {
            let stage = song.stage();
            (stage.song().since(0).count(), stage.log_since(0).count())
        };
        owner.ask(count).unwrap()
    };
    assert_eq!(is(&owner), "missing");
    owner.ask(|song| song.play().unwrap()).unwrap();
    assert!(go_on(BEAT / 2).iter().all(|x| *x == [0.0; 2]));
    let before = edits();

    fs::write(&there, "text").unwrap();
    comes_to("can't be read");
    fs::remove_file(&there).unwrap();
    comes_to("missing");
    fs::rename(&aside, &there).unwrap();
    comes_to("loaded");
    let sound = go_on(2 * BEAT);
    assert!(sound.last().unwrap()[0] > 0.05, "it never came in");
    assert_eq!(edits(), before);
    owner.ask(|song| song.close()).unwrap().unwrap();
}

/// A song with two recordings and their samples. The first is played on this beat, and the second on beat 2.
fn two(limit: u64, first: f64) -> (Files, Owner, [Id; 2]) {
    let files = Files::new();
    let mut desk = Desk::default();
    let samples = [("one.wav", first), ("two.wav", 2.0)].map(|(name, at)| {
        files.make(name);
        plays(&mut desk, name, at)
    });
    let often = Duration::from_millis(2);
    let find = files.find().looking_every(often, often);
    let owner = open(desk.song, limit, find);
    all_read(&owner);
    (files, owner, samples)
}

/// The sample, and before it what plays it.
fn without(song: &OpenSong, sample: Id) -> Vec<Step> {
    let records = song.stage().song().records();
    let plays = records.naming_of(sample, Kind::Entry);
    plays.chain([sample]).map(Step::Remove).collect()
}

fn removes(owner: &Owner, sample: Id) -> u64 {
    let edit = move |song: &mut OpenSong| {
        let asked = song.edit(without(song, sample), Ask::person(by()));
        asked.unwrap().unwrap().number
    };
    owner.ask(edit).unwrap()
}

fn undoes(owner: &Owner, change: u64) {
    let undo = move |song: &mut OpenSong| song.undo(change, Ask::person(by())).map(|_| ());
    owner.ask(undo).unwrap().unwrap();
}

/// It's back without being read again, because its file is gone by then.
#[test]
fn a_recording_that_is_taken_out_is_back_at_once_with_an_undo() {
    let (files, owner, [one, _]) = two(LOTS, 0.0);
    let whole = render(&owner);
    assert!(loud(&whole, 0) > 0.05 && loud(&whole, 2) > 0.05);
    let removed = removes(&owner, one);
    assert_eq!(loud(&render(&owner), 0), 0.0);
    fs::remove_file(files.0.join("one.wav")).unwrap();
    undoes(&owner, removed);
    assert!(render(&owner) == whole);
    // And again, now with something else landing in between.
    let removed = removes(&owner, one);
    undoes(&owner, removes(&owner, one_of(&owner)));
    undoes(&owner, removed);
    assert!(render(&owner) == whole);
}

/// The only sample there is.
fn one_of(owner: &Owner) -> Id {
    let only = |song: &mut OpenSong| {
        let mut all = song.stage().song().records().of(Kind::Sample);
        all.next().map(|(id, _)| id)
    };
    owner.ask(only).unwrap().unwrap()
}

/// A second is 384,000 bytes, so there's room for one of them.
#[test]
fn a_recording_that_is_taken_out_makes_room_for_another() {
    let (_files, owner, [one, two]) = two(500_000, 0.0);
    let is = |sample: Id| {
        let state = move |song: &mut OpenSong| {
            let mut all = song.recordings().into_iter();
            all.find(|(id, _)| *id == sample).map(|(_, state)| state)
        };
        owner.ask(state).unwrap()
    };
    let comes_to = |sample: Id, fits: bool| {
        let since = Instant::now();
        loop {
            match is(sample) {
                Some(State::Loaded) if fits => return,
                Some(State::DoesntFit(_)) if !fits => return,
                other => assert!(since.elapsed() < Duration::from_secs(20), "{other:?}"),
            }
            sleep(Duration::from_millis(2));
        }
    };
    comes_to(one, true);
    comes_to(two, false);
    let removed = removes(&owner, one);
    comes_to(two, true);
    assert!(loud(&render(&owner), 2) > 0.05);
    // Now the other has the room.
    undoes(&owner, removed);
    comes_to(one, false);
    let sound = render(&owner);
    assert!(loud(&sound, 0) == 0.0 && loud(&sound, 2) > 0.05);
}

/// The player still has it in its plan then, and nobody edits anything after that or presses Play.
#[test]
fn it_makes_room_while_a_player_has_it_too() {
    for stands_still in [false, true] {
        let (_files, owner, [one, two]) = two(500_000, 0.0);
        let go_on = |song: &mut OpenSong| song.go_on(BEAT / 4, |_| ()).unwrap();
        let plays = move |song: &mut OpenSong| {
            song.play().unwrap();
            go_on(song);
            if stands_still {
                song.pause().unwrap();
            }
        };
        owner.ask(plays).unwrap();
        removes(&owner, one);
        let since = Instant::now();
        let is_loaded = move |song: &mut OpenSong| {
            go_on(song);
            let mut all = song.recordings().into_iter();
            all.any(|(id, state)| id == two && state == State::Loaded)
        };
        while !owner.ask(is_loaded).unwrap() {
            let waited = since.elapsed();
            assert!(
                waited < Duration::from_secs(20),
                "{stands_still}: it never comes"
            );
            sleep(Duration::from_millis(10));
        }
    }
}

/// One edit brings a recording in and a later one takes it out, and both still wait. So neither the song nor what sounds has it,
/// but it's heard in between.
#[test]
fn a_recording_that_only_a_waiting_edit_needs_stays() {
    let (_files, owner, [one, _]) = two(LOTS, 6.0);
    let removed = removes(&owner, one);
    let go_on = |beats: usize| {
        let play = move |song: &mut OpenSong| {
            let mut sound = vec![];
            song.go_on(beats * BEAT, |piece| sound.extend_from_slice(piece))
                .unwrap();
            sound
        };
        owner.ask(play).unwrap()
    };
    owner.ask(|song| song.play().unwrap()).unwrap();
    go_on(1);
    let ask = move |song: &mut OpenSong| {
        let at = |bar| Ask::agent(by()).at(When::AtBar(bar));
        let back = song.undo(removed, at(2)).unwrap();
        let gone = song.edit(without(song, one), at(3)).unwrap().unwrap();
        assert!(back.waiting.is_some() && gone.waiting.is_some());
    };
    owner.ask(ask).unwrap();
    // The first of these is only for the look at the song that comes after what was asked.
    owner.ask(|_| ()).unwrap();
    let has = |song: &mut OpenSong| {
        let stage = song.stage();
        let is_in = |records: &song::Records| records.of(Kind::Sample).count() == 2;
        assert!(!is_in(stage.song().records()) && !is_in(stage.sound()));
        assert!(stage.recordings_to_come().contains("one.wav"));
    };
    owner.ask(has).unwrap();
    assert!(loud(&go_on(7), 5) > 0.05, "it's silent in bar 2");
}

/// With the file there it's heard, and without it nothing is held up for it.
#[test]
fn an_edit_lands_once_it_is_certain_what_comes_of_its_recording() {
    for (is, limit) in [
        ("loaded", LOTS),
        ("missing", LOTS),
        ("can't be read", LOTS),
        ("doesn't fit", 1_000),
    ] {
        let files = Files::new();
        match is {
            "missing" => {}
            "can't be read" => fs::write(files.0.join("one.wav"), "text").unwrap(),
            _ => files.make("one.wav"),
        }
        // It was taken away before the song was opened, so nobody has read it.
        let mut desk = Desk::default();
        let sample = desk.sample("one.wav", vec![[0.0; 2]; RATE as usize], &[]);
        let gone = desk.edit(vec![Step::Remove(sample)]);
        let (go, waits) = channel::<()>();
        let find = files.finds();
        let slow = Find::once(move |file| {
            let _ = waits.recv();
            find(file)
        });
        let owner = open(desk.song, limit, slow);
        let undo = move |song: &mut OpenSong| song.undo(gone, Ask::person(by())).unwrap();
        assert_eq!(owner.ask(undo).unwrap().landed, None, "{is}");
        go.send(()).unwrap();
        all_read(&owner);
        assert!(
            owner.ask(|song| song.has_everything_landed()).unwrap(),
            "{is}"
        );
        assert_eq!(how(&owner)["recordings"][0]["is"], is);

        // What comes after it lands too. And from elsewhere the recording can still turn up.
        let after = move |song: &mut OpenSong| {
            let edit = vec![Step::set(sample, "name", "Again")];
            let edit = song.edit(edit, Ask::person(by())).unwrap().unwrap();
            assert!(edit.landed.is_some());
            song.loaded(vec![("one.wav", RATE, vec![[0.25; 2]; 100])]);
            let [(_, state)] = &song.recordings()[..] else {
                panic!("there's one sample");
            };
            assert_eq!(*state, State::Loaded);
            let samples = song.stage().sound().of(Kind::Sample);
            assert_eq!(samples.count(), 1);
        };
        owner.ask(after).unwrap();
    }
}

/// What `hear`, `look` and the window are told of a recording, while they load and right after each has arrived.
#[test]
fn everyone_who_asks_for_a_recording_is_told_the_same() {
    let files = Files::new();
    let mut desk = Desk::default();
    for (at, name) in ["one.wav", "gone.wav", "text.wav"].into_iter().enumerate() {
        plays(&mut desk, name, at as f64);
    }
    files.make("one.wav");
    fs::write(files.0.join("text.wav"), "text").unwrap();
    let reader = Reader::start(Memory::new(LOTS), files.find()).unwrap();
    let mut open = OpenSong::new(desk.song, Moves::Steps).read_by(reader);
    let agree = |open: &OpenSong| {
        let not_loaded = tools::Dawai::not_loaded(open);
        let window = link::Dawai::not_loaded(open);
        let ids = |all: &mut dyn Iterator<Item = Id>| all.collect::<Vec<_>>();
        assert_eq!(
            ids(&mut not_loaded.iter().map(|(id, _)| *id)),
            ids(&mut window.iter().map(|(id, _)| *id))
        );
        let records = open.stage().song().records();
        for (id, sample) in records.of(Kind::Sample) {
            let file = sample.get("file").unwrap().text().unwrap();
            let why = not_loaded.iter().find(|(one, _)| *one == id);
            let why = why.map(|(_, why)| why.clone());
            assert_eq!(tools::Dawai::is_loaded(open, id), why.is_none(), "{file}");
            assert_eq!(tools::Dawai::recording(open, file).err(), why, "{file}");
        }
        let left = not_loaded.into_iter().map(|(_, why)| why);
        left.collect::<Vec<_>>()
    };
    assert_eq!(agree(&open).len(), 3);
    open.read_soon();
    let since = Instant::now();
    while open.is_reading() {
        assert!(since.elapsed() < Duration::from_secs(20), "it never ends");
        open.take_what_was_read(false);
        let _ = agree(&open);
    }
    let left = agree(&open);
    assert!(
        matches!(
            left[..],
            [tools::NotHere::Missing, tools::NotHere::CantBeRead(_)]
        ),
        "{left:?}"
    );
}

/// Opens a song's folder, waits for its recordings, and gives what's said of them and the sound of it all.
fn open_again(folder: &Path) -> (Json, Vec<[f32; 2]>) {
    let opened: Opened = saving::open(folder, translator::nodes()).unwrap();
    let find = find_in(opened.samples.clone());
    let reader = Reader::start(Memory::new(LOTS), find).unwrap();
    let make = move || OpenSong::opened(opened, Moves::Steps, dawai::You::nobody()).read_by(reader);
    let owner = Owner::start(dawai::windows("run".into(), &dawai::You::nobody()), make).unwrap();
    all_read(&owner);
    let (said, sound) = (how(&owner)["recordings"].clone(), render(&owner));
    owner.ask(|song| song.close()).unwrap().unwrap();
    (said, sound)
}

#[test]
fn a_saved_song_finds_its_recordings_when_it_is_opened_again() {
    let files = Files::new();
    let file = files.fingerprint();
    let mut desk = Desk::default();
    plays(&mut desk, &file, 0.0);
    let folder = files.keep("Song", desk.song);

    let (said, sound) = open_again(&folder);
    assert_eq!(said[0]["is"], "loaded");
    assert!(loud(&sound, 0) > 0.05);
    // Someone put another sound in its place.
    fs::write(folder.join("samples").join(&file), "text").unwrap();
    let (said, sound) = open_again(&folder);
    assert_eq!(said[0]["is"], "can't be read");
    assert_eq!(loud(&sound, 0), 0.0);
    let says = said[0]["says"].as_str().unwrap();
    assert!(says.contains("isn't the recording this song had"), "{says}");
}

/// As it could be in a song from someone else. If either was opened, reading would never end, and `all_read` gives up.
#[test]
fn what_is_no_file_holds_up_no_other_recording() {
    let files = Files::new();
    let file = files.fingerprint();
    let [pipe, endless] = ["0", "1"].map(|digit| format!("{}.wav", digit.repeat(64)));
    let mut desk = Desk::default();
    for (at, name) in [&pipe, &endless, &file].into_iter().enumerate() {
        plays(&mut desk, name, at as f64 * 2.0);
    }
    let folder = files.keep("Song", desk.song);
    let samples = folder.join("samples");
    let made = Command::new("mkfifo").arg(samples.join(&pipe)).status();
    assert!(made.unwrap().success());
    symlink("/dev/zero", samples.join(&endless)).unwrap();

    let (said, sound) = open_again(&folder);
    let is = [0, 1, 2].map(|i| said[i]["is"].as_str().unwrap());
    assert_eq!(is, ["can't be read", "can't be read", "loaded"]);
    assert!(loud(&sound, 4) > 0.05);
}

/// Only for one who may not open it. Whoever may do everything can't try this.
#[test]
fn that_it_cannot_be_read_is_said_once() {
    let files = Files::new();
    let file = files.fingerprint();
    let mut desk = Desk::default();
    plays(&mut desk, &file, 0.0);
    let folder = files.keep("Song", desk.song);
    let path = folder.join("samples").join(&file);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::File::open(&path).is_ok() {
        return;
    }
    let (said, _) = open_again(&folder);
    let says = said[0]["says"].as_str().unwrap();
    assert_eq!(says.matches("can't be read").count(), 1, "{says}");
}

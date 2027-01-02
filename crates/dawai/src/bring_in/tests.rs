//! Real files, a real song in a folder and the real nodes. Each test has a made-up home folder, and most files are
//! in `Loops` in it.
use super::*;
use crate::memory::Memory;
use crate::recordings::{Reader, find_in};
use crate::{Moves, OpenSong, What, You};
use serde_json::{Value as Json, json};
use song::saving;
use song::{Kind as Sort, Records, Who};
use sound_files::float_wav;
use std::cell::Cell;
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use time::Ticks;
use tools::{Call, edit, look, undo};

mod tried;

const RATE: u32 = 48_000;

struct Desk {
    home: PathBuf,
    song: Option<OpenSong>,
    memory: Memory,
}

/// Two hits, a quarter of a second in and halfway, in a second of silence.
fn hits() -> Vec<[f32; 2]> {
    let mut sound = vec![[0.0; 2]; RATE as usize];
    for start in [12_000, 24_000] {
        for i in 0..2_400 {
            let x = 0.5 * (-(i as f32) / 400.0).exp() * (i as f32 * 0.9).cos();
            sound[start + i] = [x, -x];
        }
    }
    sound
}

impl Desk {
    fn new() -> Desk {
        Desk::with_room(1 << 30)
    }

    fn with_room(limit: u64) -> Desk {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let next = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("bring-in-{}-{next}", std::process::id());
        let home = fs::canonicalize(std::env::temp_dir()).unwrap().join(name);
        let _ = fs::remove_dir_all(&home); // from a test that was stopped
        fs::create_dir_all(home.join("Loops")).unwrap();
        saving::make(&home.join("Song"), translator::nodes()).unwrap();
        let mut desk = Desk {
            home,
            song: None,
            memory: Memory::new(limit),
        };
        desk.opens(limit);
        desk
    }

    /// As when dawai is started again.
    fn opens(&mut self, limit: u64) {
        if let Some(mut song) = self.song.take() {
            song.close().unwrap();
        }
        let opened = saving::open(&self.home.join("Song"), translator::nodes()).unwrap();
        self.memory = Memory::new(limit);
        let find = find_in(opened.samples.clone());
        let reader = Reader::start(self.memory.clone(), find).unwrap();
        let mut song = OpenSong::opened(opened, Moves::Steps, You::nobody()).read_by(reader);
        song.home = Some(self.home.clone());
        song.read_soon();
        self.song = Some(song);
        self.call(look, json!({})).unwrap();
    }

    fn song(&mut self) -> &mut OpenSong {
        self.song.as_mut().unwrap()
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.home.join("Loops").join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    fn wav(&self, name: &str, sound: &[[f32; 2]]) -> PathBuf {
        self.file(name, &float_wav(sound, RATE).unwrap())
    }

    fn call(
        &mut self,
        tool: fn(&mut Call) -> Result<String, tools::Refusal>,
        fields: Json,
    ) -> Result<String, String> {
        self.call_by("Juniper", tool, fields)
    }

    fn call_by(
        &mut self,
        name: &str,
        tool: fn(&mut Call) -> Result<String, tools::Refusal>,
        fields: Json,
    ) -> Result<String, String> {
        let mut call = Call {
            by: &Who::new(name),
            name,
            is_new: true,
            fields: fields.as_object().unwrap(),
            here: &[],
            dawai: self.song.as_mut().unwrap(),
        };
        tool(&mut call).map_err(|no| no.to_string())
    }

    #[track_caller]
    fn does(&mut self, steps: Json) -> String {
        let says = self.call(edit, json!({"steps": steps}));
        says.unwrap_or_else(|no| panic!("{no}"))
    }

    fn records(&mut self) -> &Records {
        self.song().stage().song().records()
    }

    /// What's in the song's folder of recordings.
    fn kept(&self) -> Vec<String> {
        names_in(&self.home.join("Song/samples"))
    }

    /// Why not. Nothing of it is in the song, in its folder or in memory.
    #[track_caller]
    fn refuses(&mut self, steps: Json) -> String {
        let (before, kept, used) = (self.records().clone(), self.kept(), self.memory.used());
        let says = self.call(edit, json!({"steps": steps}));
        let says = says.expect_err("it should be refused");
        assert!(before == *self.records(), "{says}");
        self.is_left(&kept, used);
        says
    }

    /// Letting go takes a moment.
    #[track_caller]
    fn is_left(&self, kept: &[String], used: u64) {
        let until = Instant::now() + Duration::from_secs(20);
        while (self.kept(), self.memory.used()) != (kept.to_vec(), used) {
            let now = (self.kept(), self.memory.used());
            assert!(Instant::now() < until, "{now:?}, not {kept:?} and {used}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn sound(&mut self, name: &str) -> Vec<[f32; 2]> {
        let records = self.records();
        let named = |(id, _): &(_, _)| records.name(*id) == Some(name);
        let (_, sample) = records.of(Sort::Sample).find(named).unwrap();
        let file = sample.get("file").unwrap().text().unwrap().to_string();
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            self.song().take_what_was_read(false);
            match self.song().sound_of(&file) {
                Ok((_, sound)) => return sound.to_vec(),
                Err(why) => assert!(Instant::now() < until, "{why:?}"),
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn mix(&mut self) -> Vec<[f32; 2]> {
        let bar = What::Bars {
            from: Ticks(0),
            to: Ticks(4 * 960),
            tracks: vec![],
            only_these: false,
            launched: vec![],
            given: None,
        };
        let mut rendering = self.song().to_hear(bar).begin().unwrap();
        let mut sound = vec![];
        while let Some(pieces) = rendering.next() {
            sound.extend_from_slice(pieces.last().unwrap());
        }
        sound
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.song = None;
        let _ = fs::set_permissions(self.home.join("Loops"), Permissions::from_mode(0o755));
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn names_in(folder: &Path) -> Vec<String> {
    let all = fs::read_dir(folder).into_iter().flatten();
    let all = all.map(|file| file.unwrap().file_name().into_string().unwrap());
    let mut all: Vec<String> = all.collect();
    all.sort();
    all
}

fn add(name: &str) -> Json {
    json!({"add": "sample", "file": format!("~/Loops/{name}")})
}

/// It can only be read, and nothing can be put beside it. With one of each sort: as it is, and packed.
#[test]
fn the_original_stays_as_it_was_and_isnt_needed_again() {
    let mut desk = Desk::new();
    let mp3 = include_bytes!("../../../sound-files/tests/files/stereo.mp3");
    let originals = [desk.wav("hits.wav", &hits()), desk.file("packed.mp3", mp3)];
    let loops = desk.home.join("Loops");
    for original in &originals {
        fs::set_permissions(original, Permissions::from_mode(0o444)).unwrap();
    }
    fs::set_permissions(&loops, Permissions::from_mode(0o555)).unwrap();
    let all = || {
        let each = originals.iter().map(|original| {
            let changed = fs::metadata(original).unwrap().modified().unwrap();
            (fs::read(original).unwrap(), changed)
        });
        (each.collect::<Vec<_>>(), names_in(&loops))
    };
    let before = all();
    desk.does(json!([add("hits.wav"), add("packed.mp3")]));
    assert!(before == all());

    let heard = ["hits", "packed"].map(|name| desk.sound(name));
    assert!(heard[0] == hits());
    fs::set_permissions(&loops, Permissions::from_mode(0o755)).unwrap();
    fs::remove_dir_all(&loops).unwrap();
    desk.opens(1 << 30);
    assert!(heard == ["hits", "packed"].map(|name| desk.sound(name)));
}

#[test]
fn one_file_twice_is_two_samples_and_kept_once() {
    let mut desk = Desk::new();
    desk.wav("hits.wav", &hits());
    let says = desk.does(json!([add("hits.wav"), add("hits.wav")]));
    assert!(says.contains("It's the same sample as hits (a"), "{says}");
    assert_eq!(desk.records().of(Sort::Sample).count(), 2);
    assert_eq!(desk.kept().len(), 1);
    assert_eq!(desk.memory.used(), 8 * u64::from(RATE));
}

#[test]
fn an_edit_thats_refused_leaves_nothing_and_takes_no_room() {
    // Room for one of them.
    let mut desk = Desk::with_room(10 * u64::from(RATE));
    desk.wav("hits.wav", &hits());
    desk.wav("other.wav", &vec![[0.25; 2]; RATE as usize]);
    desk.file("notes.wav", b"a secret");
    let lost = json!({"set": {"nobody.level": 1}});
    let says = desk.refuses(json!([add("hits.wav"), lost]));
    assert!(says.starts_with("Step 2: "), "{says}");
    let says = desk.refuses(json!([add("hits.wav"), add("notes.wav")]));
    let not = "Step 2: notes.wav: This isn't a sound file dawai can read. Use a WAV, AIFF, FLAC, MP3 or M4A file. ";
    assert!(says.starts_with(not), "{says}");
    let says = desk.refuses(json!([add("other.wav"), add("hits.wav")]));
    let full = "Step 2: hits needs 1 MB, and there's room for 0 MB more. ";
    assert!(says.starts_with(full), "{says}");
    // And the next one has the room.
    desk.does(json!([add("hits.wav")]));

    // Two at once, and one of them is refused.
    let mut desk = Desk::new();
    let file = desk.wav("hits.wav", &hits());
    let fresh = desk.song().fresh().unwrap();
    let one = || {
        let file = File::open(&file).unwrap();
        bring_in(file, "hits.wav", &fresh, &|| true).unwrap()
    };
    let (first, second) = (one(), one());
    let (kept, used) = (desk.kept(), 8 * u64::from(RATE));
    assert_eq!((kept.len(), desk.memory.used()), (1, used));
    drop(first);
    desk.is_left(&kept, used);
    drop(second);
    desk.is_left(&[], 0);
}

/// An agent that waited too long is told that nothing was changed, and that goes for the song's folder too.
#[test]
fn one_thats_stopped_leaves_nothing_wherever_it_was() {
    let mut desk = Desk::new();
    // Longer than what's copied at a time, so it can be stopped while it's copied, and later while it's read.
    let file = desk.wav("long.wav", &hits().repeat(8));
    let fresh = desk.song().fresh().unwrap();
    let stops_after = |most: u32| {
        let asked = AtomicU32::new(0);
        let is_wanted = || asked.fetch_add(1, Ordering::Relaxed) < most;
        let done = bring_in(File::open(&file).unwrap(), "long.wav", &fresh, &is_wanted);
        (done, asked.into_inner())
    };
    let (whole, all) = stops_after(u32::MAX);
    drop(whole.unwrap());
    desk.is_left(&[], 0);
    assert!(all > 10, "it only asked {all} times");
    for most in [0, 1, 3, all / 2, all - 1] {
        let (stopped, _) = stops_after(most);
        assert_eq!(stopped.err(), Some(NotImported::Stopped), "after {most}");
        desk.is_left(&[], 0);
    }

    // Only dawai's own copy ever goes: not the person's file, and not the same one if it was in the song's folder before.
    let theirs = fs::read(&file).unwrap();
    let whole = stops_after(u32::MAX).0.unwrap();
    let there = desk.home.join("Song/samples").join(&whole.new.file);
    drop(whole);
    desk.is_left(&[], 0);
    fs::write(&there, &theirs).unwrap();
    for most in [all - 1, u32::MAX] {
        drop(stops_after(most));
        // Until everything that was let go of is done with.
        let (tell, told) = channel();
        desk.song()
            .works()
            .unwrap()
            .ask(move || tell.send(()).unwrap());
        told.recv().unwrap();
        assert!(fs::read(&there).unwrap() == theirs, "after {most}");
        assert_eq!(desk.memory.used(), 0);
    }
    assert!(fs::read(&file).unwrap() == theirs);
}

/// While a file is copied nobody else may put one in or take one out, and the song goes on all the same.
#[test]
fn a_slow_copy_doesnt_hold_up_the_song() {
    let mut desk = Desk::new();
    let short = desk.wav("short.wav", &hits()[..24_000]);
    let slow = desk.wav("slow.wav", &hits());
    let fresh = desk.song().fresh().unwrap();
    let let_go = bring_in(File::open(short).unwrap(), "short.wav", &fresh, &|| true).unwrap();
    let ((go, waits), (tell, copies)) = (channel(), channel());
    let copying = std::thread::spawn(move || {
        // It's first asked when the copy begins.
        let is_first = Cell::new(true);
        let is_wanted = || {
            if is_first.replace(false) {
                tell.send(()).unwrap();
                let _ = waits.recv_timeout(Duration::from_secs(5)); // not for ever if this fails
            }
            true
        };
        drop(bring_in(File::open(slow).unwrap(), "slow.wav", &fresh, &is_wanted).unwrap());
    });
    copies.recv_timeout(Duration::from_secs(20)).unwrap();
    let start = Instant::now();
    drop(let_go);
    desk.does(json!([{"set": {"song.tempo": 90}}]));
    desk.song().fresh().unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(3),
        "it was waited for"
    );
    go.send(()).unwrap();
    copying.join().unwrap();
    desk.is_left(&[], 0);
}

/// All of a file goes into the song's folder, also what isn't sound.
#[test]
fn a_file_thats_mostly_something_else_isnt_copied() {
    let mut desk = Desk::new();
    let path = desk.wav("much.wav", &hits());
    let file = File::options().write(true).open(path).unwrap();
    // It takes no room on the disk.
    let sound = file.metadata().unwrap().len();
    file.set_len(sound + 60_000_000).unwrap();
    let says = desk.refuses(json!([add("much.wav")]));
    let much = "much.wav: There's much more in this file than its sound. ";
    assert!(says.starts_with(much), "{says}");
    file.set_len(sound + 40_000).unwrap();
    desk.does(json!([add("much.wav")]));
}

/// What's wrong is only clear once it's read, or it would be suddenly loud.
#[test]
fn a_damaged_file_is_refused() {
    let mut desk = Desk::new();
    let mut sound = hits();
    sound[40_000] = [0.0, 101.0];
    desk.wav("loud.wav", &sound);
    let mut flac = include_bytes!("../../../sound-files/tests/files/stereo-16.flac").to_vec();
    let middle = flac.len() / 2;
    flac[middle..middle + 8].fill(0xff);
    desk.file("broken.flac", &flac);
    for file in ["loud.wav", "broken.flac"] {
        let says = desk.refuses(json!([add(file)]));
        assert!(
            says.starts_with(&format!("{file}: This file is ")),
            "{says}"
        );
        assert!(
            says.contains("Use another copy of it, or another file. "),
            "{says}"
        );
    }
    // One that's only a bit too loud is as it was.
    sound[40_000] = [0.0, 8.0];
    desk.wav("loud.wav", &sound);
    desk.does(json!([add("loud.wav")]));
    assert!(desk.sound("loud") == sound);
}

#[test]
fn its_cut_and_played_in_the_edit_that_brings_it_in() {
    let mut desk = Desk::new();
    desk.wav("break_120bpm.wav", &hits());
    let steps = json!([
        add("break_120bpm.wav"),
        {"set": {"break_120bpm.slices": "hits"}},
        {"add": "track", "name": "Drums"},
        {"add": "node", "is": "notes", "name": "Kit", "to": "drums", "inside": [
            {"is": "sampler", "set": {"samples": [{"sample": "break_120bpm/1"}]}}
        ]},
        {"add": "clip", "to": "drums", "name": "Beat", "at": "1|1", "for": "1 bar", "notes": "1|2 C4 1 v127"}
    ]);
    let says = desk.does(steps);
    assert!(says.contains("a sample: 1 s, 2 beats long"), "{says}");
    let first = |sound: &[[f32; 2]]| sound.iter().position(|x| x[0].abs() > 0.05);
    let heard = desk.mix();
    // It's heard on the second beat, half a second in: the slice begins at the hit.
    let at = first(&heard).expect("it's heard");
    assert!((23_000..25_500).contains(&at), "{at}");

    let last = |desk: &mut Desk| {
        desk.song()
            .stage()
            .song()
            .since(0)
            .next_back()
            .unwrap()
            .number
    };
    let edit = last(&mut desk);
    desk.call(undo, json!({"change": edit})).unwrap();
    assert_eq!(first(&desk.mix()), None);
    assert_eq!(desk.records().of(Sort::Sample).count(), 0);
    let undone = last(&mut desk);
    desk.call(undo, json!({"change": undone})).unwrap();
    assert!(desk.mix() == heard);
}

/// The owner allowed reading there. dawai still never writes there.
#[test]
fn a_file_in_the_other_apps_folder_comes_in_and_stays_as_it_was() {
    for theirs in [".dawai", "dawai-safe-copies"] {
        let mut desk = Desk::new();
        let folder = desk.home.join(theirs);
        fs::create_dir(&folder).unwrap();
        let file = folder.join("break.wav");
        fs::write(&file, float_wav(&hits(), RATE).unwrap()).unwrap();
        let all = || {
            let changed = fs::metadata(&file).unwrap().modified().unwrap();
            (fs::read(&file).unwrap(), changed, names_in(&folder))
        };
        let before = all();
        let asked = format!("~/{theirs}/break.wav");
        desk.does(json!([{"add": "sample", "file": asked}]));
        assert!(desk.sound("break") == hits());
        assert!(before == all());
        let why = folders::ours(&file).unwrap_err();
        assert!(why.contains("belongs to another app"), "{why}");
    }
}

#[test]
fn what_isnt_sound_is_refused_and_nothing_of_it_is_said() {
    let mut desk = Desk::new();
    let secret = "the plums are in the icebox ";
    let like_a_wav = format!("RIFF\u{1}\u{1}\u{0}\u{0}WAVE{secret}");
    let like_an_m4a = format!("\0\0\0\u{14}ftypM4A \0\0\0\0M4A {secret}");
    for (name, has) in [
        ("notes.txt", secret),
        ("notes.wav", secret),
        ("like.wav", &like_a_wav),
        ("like.m4a", &like_an_m4a),
    ] {
        desk.file(name, has.repeat(20).as_bytes());
        let says = desk.refuses(json!([add(name)]));
        assert!(says.starts_with(&format!("{name}: ")), "{says}");
        assert!(!says.contains("plums"), "{says}");
    }
    // It would never end.
    let says = desk.refuses(json!([{"add": "sample", "file": "/dev/zero"}]));
    assert!(says.starts_with("zero: This isn't a file. "), "{says}");
}

#[test]
fn a_file_dawai_may_not_read_says_what_the_person_can_do() {
    let mut desk = Desk::new();
    let file = desk.wav("mine.wav", &hits());
    fs::set_permissions(&file, Permissions::from_mode(0o000)).unwrap();
    // Nothing is closed to root.
    if File::open(&file).is_err() {
        let says = desk.refuses(json!([add("mine.wav")]));
        let no = "mine.wav: The Mac doesn't let dawai read it. Ask the person to allow it in System Settings, ";
        assert!(says.starts_with(no), "{says}");
    }
    std::os::unix::fs::symlink("round.wav", desk.home.join("Loops/round.wav")).unwrap();
    let says = desk.refuses(json!([add("round.wav")]));
    let no = "round.wav: The file can't be read: too many links. ";
    assert!(says.starts_with(no), "{says}");
}

/// macOS can ask the person first, and they may be away for hours.
#[test]
fn a_file_that_hangs_holds_up_only_other_files() {
    let mut desk = Desk::new();
    desk.wav("hits.wav", &hits());
    desk.does(json!([add("hits.wav")]));
    let hangs = |on: crate::render::Renders| {
        let (go, waits) = channel::<()>();
        on.ask(move || {
            let _ = waits.recv_timeout(Duration::from_secs(20)); // not for ever if this fails
        });
        go
    };
    let start = Instant::now();
    let go = hangs(desk.song().reads_files().unwrap());
    let says = desk.does(json!([{"set": {"hits.slices": "hits"}}]));
    assert!(says.contains("hits has 2 slices"), "{says}");
    drop(go);
    // And files don't wait for the rest.
    let go = hangs(desk.song().works().unwrap());
    desk.does(json!([add("hits.wav")]));
    drop(go);
    assert!(
        start.elapsed() < Duration::from_secs(15),
        "it was waited for"
    );
}

#[test]
fn some_of_the_disk_stays_free() {
    let gb = 1_000_000_000;
    assert!(!fills_the_disk(2 * gb, Some(3 * gb)));
    assert!(fills_the_disk(2 * gb + 1, Some(3 * gb)));
    assert!(fills_the_disk(u64::MAX, Some(3 * gb)));
    assert!(!fills_the_disk(2 * gb, None));
}

#[test]
fn the_macs_reason_has_no_number() {
    assert_eq!(
        reason(&io::Error::from_raw_os_error(28)),
        "No space left on device"
    );
    let own = io::Error::new(io::ErrorKind::PermissionDenied, "/Users/anna/secret");
    assert_eq!(reason(&own), "permission denied");
}

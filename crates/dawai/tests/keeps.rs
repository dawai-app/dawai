//! A muted dawai writes what the device would have been given to a file. Another one that isn't muted does the same things
//! at the same moments, and what its device was given has to be in that file.
use common::Pretend;
use dawai::{Moves, OpenSong, launch, outside, test_song};
use mac::{Out, Speakers};
use serde_json::{Value, json};
use song::{By, Kind, Step, Who};
use sound_files::SoundFile;
use stage::Ask;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use time::Ticks;

#[path = "../../mac/tests/common/mod.rs"]
mod common;

const RATE: u32 = 48_000;

/// A new empty folder, removed at the end.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let name = format!("keeps-{}-{name}", std::process::id());
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(&path).unwrap();
        Place(path)
    }

    fn file(&self) -> PathBuf {
        self.0.join("kept.wav")
    }

    /// Nothing half finished is left either.
    fn is_empty(&self) -> bool {
        std::fs::read_dir(&self.0).unwrap().next().is_none()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The level and the rise that dawai has if nobody says anything about it.
fn out(muted: bool) -> Out {
    let words = "--data /a --agents-port 0 --window-port 0 --songs /b --aloud".split(' ');
    let usual = launch::read(words.map(Into::into)).unwrap().out();
    Out { muted, ..usual }
}

struct Copy {
    device: Pretend,
    open: OpenSong,
}

impl Copy {
    /// Its device has run evenly on silence for half a second.
    fn new(muted: bool) -> Copy {
        let device = Pretend::with(1, RATE);
        device.world().settles = true;
        let moves = Moves::Speakers(Speakers::open(device.clone(), out(muted)).unwrap());
        let open = OpenSong::new(test_song(1).unwrap(), moves);
        let mut copy = Copy { device, open };
        copy.ask(24_000);
        copy
    }

    /// In pieces of an odd length, as a device may.
    fn ask(&mut self, samples: usize) -> Vec<[f32; 2]> {
        let mut sound = vec![];
        while sound.len() < samples {
            let piece = self.device.ask((samples - sound.len()).min(777), 2);
            sound.extend(piece.chunks(2).map(|x| [x[0], x[1]]));
        }
        self.open.wake();
        sound
    }

    fn says(&mut self, asked: Value) -> Value {
        serde_json::from_str(&outside::answer(&mut self.open, &asked.to_string())).unwrap()
    }

    fn keep(&mut self, seconds: u32, to: &Path) -> Value {
        self.says(json!({"do": "keep what plays", "seconds": seconds, "to": to}))
    }

    fn kept(&mut self) -> Value {
        self.says(json!({"do": "how are you"}))["kept"].take()
    }

    /// Another thread writes it, so this goes by the real clock.
    #[track_caller]
    fn until(&mut self, is: &str) -> Value {
        let began = Instant::now();
        loop {
            let kept = self.kept();
            if kept["is"] == is {
                return kept;
            }
            assert!(began.elapsed() < Duration::from_secs(20), "{kept}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// As a file with 24 bits has it.
fn in_24_bits(sound: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let full = (1 << 23) as f32;
    let each = |x: f32| (x * full).round() / full;
    sound.iter().map(|sides| sides.map(each)).collect()
}

fn read(file: &Path) -> Vec<[f32; 2]> {
    let sound = SoundFile::open(file).unwrap();
    sound.read(|_| ControlFlow::Continue(())).unwrap().to_vec()
}

fn is_silent(sound: &[[f32; 2]]) -> bool {
    sound.iter().all(|x| *x == [0.0; 2])
}

#[test]
fn the_file_is_what_an_unmuted_device_is_given_also_through_a_pause_an_edit_and_a_jump() {
    let place = Place::new("same");
    let (mut muted, mut loud) = (Copy::new(true), Copy::new(false));
    assert_eq!(muted.keep(2, &place.file())["ok"], true);
    assert_eq!(muted.kept()["is"], "waiting");
    // What goes by before Play isn't in it.
    muted.ask(5_000);
    loud.ask(5_000);

    let mut given = vec![];
    let mut both = |act: &dyn Fn(&mut OpenSong), samples| {
        act(&mut muted.open);
        act(&mut loud.open);
        assert!(is_silent(&muted.ask(samples)), "the device itself");
        given.extend(loud.ask(samples));
    };
    both(&|open| open.play_aloud().unwrap(), 30_001);
    both(&|open| open.pause().unwrap(), 10_000);
    let quieter = |open: &mut OpenSong| {
        let records = open.stage().song().records();
        let notes: Vec<_> = records.of(Kind::Note).map(|(id, _)| id).collect();
        let steps = notes.into_iter().map(|id| Step::set(id, "vel", 1));
        let who = By::new(&Who::new("agent"), 0, 1);
        open.edit(steps.collect(), Ask::agent(who)).unwrap();
    };
    both(&quieter, 100);
    both(&|open| open.play_aloud().unwrap(), 20_000);
    both(&|open| open.jump(Ticks(1_000)).unwrap(), 40_000);

    let kept = muted.until("done");
    assert_eq!(
        (&kept["rate"], &kept["samples"]),
        (&json!(RATE), &json!(96_000))
    );
    let file = read(&place.file());
    assert_eq!(file.len(), 96_000);
    assert!(file == in_24_bits(&given[..96_000]));
    assert!(!is_silent(&file[..1_000]) && !is_silent(&file[60_200..]));
    // Making it didn't disturb what it's there to look at.
    let how = muted.says(json!({"do": "how are you"}));
    for count in ["dropouts", "memory_reserved"] {
        assert_eq!(how[count], 0, "{count}");
    }
}

#[test]
fn asked_while_it_plays_it_says_where_in_the_song_it_begins_and_when() {
    let place = Place::new("where");
    let mut muted = Copy::new(true);
    muted.open.jump(Ticks(960)).unwrap();
    muted.open.play_aloud().unwrap();
    muted.ask(48_000);
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
            * 1_000.0
    };
    assert_eq!(muted.keep(1, &place.file())["ok"], true);
    let before = now();
    muted.ask(12_345);
    let after = now();
    // A jump later on doesn't change where it began.
    muted.open.jump(Ticks(0)).unwrap();
    muted.ask(5);
    let kept = muted.until("going on");
    assert_eq!(kept["samples"], 12_350);
    assert_eq!(kept["sample"], 48_000);
    // The second beat, and then a second at 91 beats a minute.
    let beat = 2.0 + 91.0 / 60.0;
    assert!(
        (kept["beat"].as_f64().unwrap() - beat).abs() < 0.002,
        "{kept}"
    );
    assert_eq!(kept["bar"], 1);
    let began = kept["began"].as_f64().unwrap();
    assert!(
        (before - 1.0..after + 1.0).contains(&began),
        "{before} {began} {after}"
    );
}

/// The second Play comes while the device still fades out what was before the first. So the file begins with the player of the
/// first Play, though a newer one is there already.
#[test]
fn asked_between_two_plays_it_says_where_the_one_it_begins_with_is() {
    let place = Place::new("jumps");
    let mut muted = Copy::new(true);
    muted.open.play_aloud().unwrap();
    muted.ask(48_000);
    // Begun silently, as by an agent, this is another player, and then it's turned on. The next is another again, because
    // nothing has been kept yet.
    muted.open.pause().unwrap();
    muted.open.jump(Ticks(2 * 960)).unwrap();
    muted.open.play().unwrap();
    muted.open.play_aloud().unwrap();
    muted.ask(128);
    assert_eq!(muted.keep(1, &place.file())["ok"], true);
    muted.open.pause().unwrap();
    muted.open.jump(Ticks(0)).unwrap();
    muted.open.play_aloud().unwrap();
    muted.ask(128);
    let kept = muted.until("going on");
    let beat = kept["beat"].as_f64().unwrap();
    assert!((3.0..3.1).contains(&beat), "{kept}");
}

#[test]
fn asked_in_a_pause_it_begins_with_the_next_play_and_not_with_what_still_rings() {
    let place = Place::new("pause");
    let mut muted = Copy::new(true);
    muted.open.play_aloud().unwrap();
    muted.ask(48_000);
    muted.open.pause().unwrap();
    let at = muted.open.sounding().at;
    muted.ask(100);
    assert_eq!(muted.keep(1, &place.file())["ok"], true);
    muted.ask(48_000);
    let kept = muted.kept();
    assert_eq!(
        (&kept["is"], &kept["samples"]),
        (&"waiting".into(), &0.into())
    );
    muted.open.jump(Ticks(0)).unwrap();
    muted.open.play_aloud().unwrap();
    muted.ask(48_000);
    let kept = muted.until("done");
    assert!(at > Ticks(0));
    assert_eq!((&kept["bar"], &kept["beat"]), (&1.into(), &1.0.into()));
    assert!(
        !is_silent(&read(&place.file())[..1_000]),
        "it begins with a note"
    );
}

#[test]
fn what_nobody_may_hear_is_silent_in_it_too() {
    let place = Place::new("agent");
    let mut muted = Copy::new(true);
    muted.keep(1, &place.file());
    muted.open.play().unwrap();
    muted.ask(48_000);
    muted.until("done");
    assert!(is_silent(&read(&place.file())));
}

#[test]
fn it_says_no_in_words_and_leaves_what_was_there() {
    let place = Place::new("no");
    let file = place.file();
    let mut muted = Copy::new(true);
    let no = |copy: &mut Copy, seconds, to: &Path, says: &str| {
        let answer = copy.keep(seconds, to);
        assert_eq!(answer["ok"], false);
        assert!(answer["why"].as_str().unwrap().contains(says), "{answer}");
    };
    no(&mut Copy::new(false), 1, &file, "started with --muted");
    no(&mut muted, 0, &file, "from 1 to 60");
    no(&mut muted, 61, &file, "from 1 to 60");
    no(
        &mut muted,
        1,
        &place.0.join("no folder/a.wav"),
        "can't be made",
    );
    std::fs::write(&file, "mine").unwrap();
    no(&mut muted, 1, &file, "already something");
    assert_eq!(muted.kept(), Value::Null);
    let steps = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    let mut stepped = Copy {
        open: steps,
        ..Copy::new(true)
    };
    no(&mut stepped, 1, &place.0.join("b.wav"), "no sound device");
    assert_eq!(std::fs::read(&file).unwrap(), b"mine");

    // One at a time, and another one after that.
    let (first, second) = (place.0.join("1.wav"), place.0.join("2.wav"));
    assert_eq!(muted.keep(1, &first)["ok"], true);
    no(&mut muted, 1, &second, "still keeping");
    muted.open.play_aloud().unwrap();
    muted.ask(48_000);
    muted.until("done");
    assert_eq!(muted.keep(1, &second)["ok"], true);
    muted.ask(48_000);
    muted.until("done");
    assert!(first.exists() && second.exists());
}

#[test]
fn if_it_cant_be_whole_there_is_no_file_and_the_song_goes_on() {
    // The device has another rate now, or dawai stops.
    for stops in [false, true] {
        let place = Place::new(if stops { "stops" } else { "rate" });
        let mut muted = Copy::new(true);
        muted.keep(5, &place.file());
        muted.open.play_aloud().unwrap();
        muted.ask(10_000);
        let says = if stops {
            muted.open.close_speakers();
            "closed"
        } else {
            let tried = muted.device.tried();
            muted.device.switch(1, 44_100);
            let began = Instant::now();
            while muted.device.tried() == tried || !muted.device.is_playing() {
                assert!(began.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(5));
            }
            muted.ask(1_000);
            "another rate"
        };
        let kept = muted.until("failed");
        assert!(kept["why"].as_str().unwrap().contains(says), "{kept}");
        assert!(place.is_empty());
        assert!(muted.open.sounding().is_playing);
    }
}

#[test]
fn another_device_with_the_same_rate_goes_on_in_the_same_file() {
    let place = Place::new("device");
    let mut muted = Copy::new(true);
    muted.keep(1, &place.file());
    muted.open.play_aloud().unwrap();
    muted.ask(24_000);
    let tried = muted.device.tried();
    muted.device.switch(2, RATE);
    let began = Instant::now();
    while muted.device.tried() == tried || !muted.device.is_playing() {
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    muted.ask(48_000);
    muted.until("done");
    let file = read(&place.file());
    assert_eq!(file.len(), 48_000);
    // The new one gets silence until it runs evenly, and that's in it as well.
    assert!(is_silent(&file[24_000..30_000]) && !is_silent(&file[38_000..]));
}

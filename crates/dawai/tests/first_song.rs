//! The song that opens the first time: it holds what it should, and every part and knob of it can be heard.
mod common;

use common::{Dawai, Place};
use dawai::{FIRST, Moves, OpenSong, first_song};
use serde_json::{Value as Json, json};
use song::{By, Id, Kind, Part, Song, Step, Value, Who};
use stage::Ask;
use time::Ticks;

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

const RATE: f64 = 48_000.0;
/// At its tempo of 126.
const BAR: usize = (4.0 * 60.0 / 126.0 * RATE) as usize;
/// Every track plays from here on for a while.
const ALL_PLAY: f64 = 96.0;

fn new() -> Song {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, FIRST).unwrap();
    song
}

fn open(song: &Song, steps: Vec<Step>) -> OpenSong {
    let mut open = OpenSong::new(song.clone(), Moves::Steps);
    if !steps.is_empty() {
        let ask = Ask::person(By::new(&Who::new("p1"), 0, 1));
        open.edit(steps, ask).unwrap();
    }
    open
}

/// All of it.
fn rendered(song: &Song, steps: Vec<Step>) -> Vec<[f32; 2]> {
    let render = open(song, steps).to_render().unwrap();
    let mut sound = vec![];
    let went = render.run(|piece| sound.extend_from_slice(piece));
    assert_eq!(went.unwrap().off, vec![]);
    sound
}

/// Four bars of it, with everything playing.
fn some(song: &Song, steps: Vec<Step>) -> Vec<[f32; 2]> {
    let mut open = open(song, steps);
    open.jump(Ticks::from_quarters(ALL_PLAY)).unwrap();
    open.play().unwrap();
    let mut sound = vec![];
    open.go_on(4 * BAR, |piece| sound.extend_from_slice(piece))
        .unwrap();
    sound
}

fn loudest(sound: &[[f32; 2]]) -> f32 {
    let all = sound.as_flattened().iter();
    all.fold(0.0, |most, x| x.abs().max(most))
}

/// How much sound there is, in dB.
fn much(sound: &[[f32; 2]]) -> f64 {
    let all = sound.as_flattened();
    let sum: f64 = all.iter().map(|x| f64::from(*x).powi(2)).sum();
    10.0 * (sum / all.len() as f64).max(1e-12).log10()
}

/// How much is different, against how much sound there is.
fn differs(sound: &[[f32; 2]], from: &[[f32; 2]]) -> f64 {
    let pairs = sound.iter().zip(from);
    let apart: Vec<_> = pairs.map(|(a, b)| [a[0] - b[0], a[1] - b[1]]).collect();
    much(&apart) - much(from)
}

fn named(song: &Song, kind: Kind) -> Vec<(Id, String)> {
    let records = song.records();
    let all = records.of(kind).map(|(id, _)| id);
    all.map(|id| (id, records.name(id).unwrap_or_default().to_string()))
        .collect()
}

fn macros(song: &Song) -> Vec<(Id, String)> {
    let mut all = named(song, Kind::Node);
    all.retain(|(id, _)| {
        let is = song.records().get(*id).unwrap().get("is");
        is.and_then(Value::text) == Some("macro")
    });
    all
}

fn turned(id: Id, to: f64) -> Step {
    Step::set(id, "set.value", to)
}

#[test]
fn it_holds_what_a_first_song_needs_and_nothing_that_cant_be_heard_yet() {
    let song = new();
    let records = song.records();
    assert_eq!(records.name(Id::SONG), Some(FIRST));
    for not in [Kind::Curve, Kind::Sample, Kind::Player] {
        assert_eq!(records.of(not).count(), 0, "{not}");
    }
    assert!(named(&song, Kind::Section).len() >= 4);
    assert!(named(&song, Kind::Row).len() >= 2);
    assert_eq!(macros(&song).len(), 3);
    for kind in [Kind::Track, Kind::Clip, Kind::Node] {
        for (id, name) in named(&song, kind) {
            assert!(!name.is_empty(), "{id}");
        }
    }
}

/// It's made again for each new person, and is the same song each time.
#[test]
fn its_the_same_every_time() {
    let all = |song: Song| format!("{:?}", song.records().iter().collect::<Vec<_>>());
    assert!(all(new()) == all(new()));
}

/// Nothing gets too loud, also with every knob up, and no part is nearly silent.
#[test]
fn it_never_gets_too_loud_and_never_stops_partway() {
    let song = new();
    let knobs = macros(&song);
    let up: Vec<_> = knobs.iter().map(|(id, _)| turned(*id, 100.0)).collect();
    let [as_it_is, up] = std::thread::scope(|scope| {
        let ways = [vec![], up].map(|steps| scope.spawn(|| rendered(&song, steps)));
        ways.map(|way| way.join().unwrap())
    });
    for (what, sound) in [("as it is", &as_it_is), ("every knob up", &up)] {
        let most = loudest(sound);
        assert!((0.1..=1.0).contains(&most), "{what}: {most}");
        let parts = sound.chunks_exact(4 * BAR).take(16);
        assert_eq!(parts.len(), 16, "{what}: it's shorter than 64 bars");
        for (n, part) in parts.enumerate() {
            let much = much(part);
            assert!(much > -40.0, "{what}, bar {}: {much:.1} dB", 4 * n + 1);
        }
    }
}

/// Turning any knob to either end, or muting any track, is heard at once.
#[test]
fn every_knob_and_every_track_makes_a_difference() {
    let song = new();
    let mut ways = vec![];
    for (id, name) in macros(&song) {
        let value = song.records().get(id).unwrap().get("set.value");
        let now = value.and_then(Value::number).unwrap_or(0.0);
        for to in [0.0, 100.0].into_iter().filter(|to| *to != now) {
            ways.push((format!("{name} at {to}"), turned(id, to)));
        }
    }
    for (id, name) in named(&song, Kind::Track) {
        if id != Id::MAIN {
            let mute = song.records().own_node(id, Part::Mute).unwrap();
            ways.push((format!("without {name}"), Step::set(mute, "set.mute", true)));
        }
    }
    let as_it_is = some(&song, vec![]);
    for (what, step) in ways {
        let sound = some(&song, vec![step]);
        assert!((0.1..=1.0).contains(&loudest(&sound)), "{what}");
        let differs = differs(&sound, &as_it_is);
        assert!(differs > -30.0, "{what} is hardly heard: {differs:.1} dB");
    }
}

/// The program itself has it too. A window hears its name, and that it's saved.
#[test]
fn the_program_starts_with_it_and_makes_a_file_of_it() {
    let place = Place::new();
    let words = ["render", "--first-song", "--to", "first.wav"].map(Into::into);
    let went = place.command(&words).output().expect("it runs");
    let why = String::from_utf8_lossy(&went.stderr);
    assert!(went.status.success(), "{why}");
    let said: Json = serde_json::from_slice(&went.stdout).expect("one line");
    assert_eq!(said["switched_off"], json!([]));
    let long = said["seconds"].as_f64().expect("a number");
    assert!(long > 120.0, "{said}");

    let song = ["--songs", "songs", "--first-song"];
    let words = common::with(&place.at("data"), (0, 0), &song);
    let mut dawai = Dawai::try_start(&place, &words).unwrap_or_else(|why| panic!("{why}"));
    let said = std::fs::read_to_string(place.at("data/running.json")).expect("it's there");
    let said: Json = serde_json::from_str(&said).expect("one line");
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let secret = said["window_secret"].as_str().expect("a secret");
    let (_, whole) = window.greet(secret, None);
    assert_eq!(whole["saving"]["saving"], "yes");
    assert!(whole.to_string().contains(FIRST));
    dawai.stops("TERM");
}

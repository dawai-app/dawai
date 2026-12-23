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
/// Bar 25, where every track plays but the pad. That one is there from bar 33, where the kick isn't.
const ALL_PLAY: i32 = 25;
const QUIET: i32 = 33;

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

/// So many bars of it, from this bar on.
fn some(song: &Song, steps: Vec<Step>, bar: i32, bars: usize) -> Vec<[f32; 2]> {
    let mut open = open(song, steps);
    open.jump(Ticks::from_quarters(f64::from(bar - 1) * 4.0))
        .unwrap();
    open.play().unwrap();
    let mut sound = vec![];
    open.go_on(bars * BAR, |piece| sound.extend_from_slice(piece))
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

/// Whatever a node makes has to go somewhere, or a track or a knob would do nothing.
#[test]
fn every_node_we_add_has_a_cable_going_out() {
    let song = new();
    let records = song.records();
    let cables = records.of(Kind::Cable);
    let from: Vec<_> = cables
        .filter_map(|(_, cable)| cable.get("from")?.id())
        .collect();
    let mut looked = 0;
    for (id, name) in named(&song, Kind::Node) {
        let node = records.get(id).unwrap();
        // A track's own nodes are wired by the song itself, and the final mix is the end of it all.
        let own = node.get("own").and_then(Value::switch) == Some(true);
        if !own && node.get("in").and_then(Value::id) != Some(Id::MAIN) {
            assert!(from.contains(&id), "{name} goes nowhere");
            looked += 1;
        }
    }
    assert!(looked > 40, "only {looked}");
}

/// How many settings each knob moves, so that none loses one on the way: a part of a knob is hard to hear missing.
#[test]
fn each_knob_moves_as_many_settings_as_it_should() {
    let song = new();
    let moved = macros(&song).into_iter().map(|(id, name)| {
        let cables = song.records().of(Kind::Cable);
        let its = cables.filter(|(_, cable)| cable.get("from").and_then(Value::id) == Some(id));
        (name, its.count())
    });
    // Energy opens a filter and Pump ducks in Bass, Chord, Echo and Pad. Air is in both hats twice and in the clap twice.
    let right = [("Energy", 4), ("Air", 6), ("Pump", 4)].map(|(name, n)| (name.to_string(), n));
    assert_eq!(moved.collect::<Vec<_>>(), right);
}

/// Every drum is drawn by its name.
#[test]
fn every_drum_has_a_row() {
    let song = new();
    let rows = song.records().of(Kind::Entry).map(|(_, row)| {
        let name = row.get("set.name").and_then(Value::text).unwrap();
        (row.get("set.note").and_then(Value::whole).unwrap(), name)
    });
    let mut rows: Vec<_> = rows.collect();
    rows.sort();
    assert_eq!(
        rows,
        [(36, "Kick"), (39, "Clap"), (42, "Hat"), (46, "Open hat")]
    );
}

/// It's made again for each new person, and is the same song each time.
#[test]
fn its_the_same_every_time() {
    let all = |song: Song| format!("{:?}", song.records().iter().collect::<Vec<_>>());
    assert!(all(new()) == all(new()));
}

fn all_turned(song: &Song, to: f64) -> Vec<Step> {
    let knobs = macros(song);
    knobs.iter().map(|(id, _)| turned(*id, to)).collect()
}

/// Several at once, because each takes a while.
fn each<T: Sync, S: Send>(all: &[T], does: impl Fn(&T) -> S + Sync) -> Vec<S> {
    let few = |some| {
        std::thread::scope(|scope| {
            let does = &does;
            let some: &[T] = some;
            let started: Vec<_> = some
                .iter()
                .map(|one| scope.spawn(move || does(one)))
                .collect();
            let done = started.into_iter().map(|one| one.join().unwrap());
            done.collect::<Vec<_>>()
        })
    };
    all.chunks(3).flat_map(few).collect()
}

/// Whoever listens would take half a second of nothing for a fault.
fn never_empty(what: &str, sound: &[[f32; 2]]) {
    let half = RATE as usize / 2;
    for from in (0..=sound.len() - half).step_by(half / 10) {
        let much = much(&sound[from..from + half]);
        let at = from as f64 / RATE;
        assert!(much > -45.0, "{what}, at {at:.2} s: {much:.1} dB");
    }
}

/// Where neither the kick nor the bass plays, something quiet goes on between the short chords, and to the very end.
#[test]
fn its_quiet_parts_are_never_empty() {
    let song = new();
    let bars = [QUIET + 1, 61];
    let sounds = each(&bars, |bar| some(&song, vec![], *bar, 2));
    for (bar, sound) in bars.iter().zip(&sounds) {
        never_empty(&format!("from bar {bar}"), sound);
    }
}

/// Nothing gets too loud, wherever the knobs are, and nothing is empty before the end.
#[test]
#[ignore = "checks/deep/first-song runs it"]
fn it_never_gets_too_loud_and_is_never_empty_all_of_it() {
    let song = new();
    let mut ways = vec![
        ("as it is".to_string(), vec![]),
        ("every knob up".into(), all_turned(&song, 100.0)),
        ("every knob down".into(), all_turned(&song, 0.0)),
    ];
    let one = knobs_at(&song, &[0.0, 100.0]);
    ways.extend(one.into_iter().map(|(what, step)| (what, vec![step])));
    assert_eq!(ways.len(), 9);
    each(&ways, |(what, steps)| {
        let sound = rendered(&song, steps.clone());
        let most = loudest(&sound);
        println!("{what}: {:.2} dB at most", 20.0 * most.log10());
        assert!((0.1..=1.0).contains(&most), "{what}: {most}");
        assert!(sound.len() >= 64 * BAR, "{what}: it's shorter than 64 bars");
        never_empty(what, &sound[..64 * BAR]);
    });
}

/// Each of these is heard at once, and doesn't get too loud.
fn are_heard(song: &Song, ways: &[(String, Step)], bar: i32, bars: usize) {
    let as_it_is = some(song, vec![], bar, bars);
    each(ways, |(what, step)| {
        let sound = some(song, vec![step.clone()], bar, bars);
        assert!((0.1..=1.0).contains(&loudest(&sound)), "{what}");
        let differs = differs(&sound, &as_it_is);
        assert!(differs > -30.0, "{what} is hardly heard: {differs:.1} dB");
    });
}

fn knobs_at(song: &Song, ends: &[f64]) -> Vec<(String, Step)> {
    let knobs = macros(song);
    let each = |(id, name): &(Id, String)| {
        let at = |to: &f64| (format!("{name} at {to}"), turned(*id, *to));
        ends.iter().map(at).collect::<Vec<_>>()
    };
    knobs.iter().flat_map(each).collect()
}

#[test]
fn every_knob_makes_a_difference() {
    let song = new();
    are_heard(&song, &knobs_at(&song, &[100.0]), ALL_PLAY, 1);
}

/// Turning any knob to either end, or muting any track.
#[test]
#[ignore = "checks/deep/first-song runs it"]
fn every_knob_and_every_track_makes_a_difference_all_of_it() {
    let song = new();
    let mut ways = knobs_at(&song, &[0.0, 100.0]);
    for (id, name) in named(&song, Kind::Track) {
        if id != Id::MAIN {
            let mute = song.records().own_node(id, Part::Mute).unwrap();
            ways.push((format!("without {name}"), Step::set(mute, "set.mute", true)));
        }
    }
    let (quiet, all): (Vec<_>, _) = ways.into_iter().partition(|(what, _)| what.contains("Pad"));
    assert_eq!((all.len(), quiet.len()), (12, 1));
    are_heard(&song, &all, ALL_PLAY, 4);
    are_heard(&song, &quiet, QUIET, 4);
}

/// Two bars of the quiet part, where chords ring into each other. A knob is turned a little after its second bar begins, while
/// the pad's last chord still rings out. Also says on which sample.
fn turned_while_it_rings(song: &Song, steps: Vec<Step>) -> (Vec<[f32; 2]>, usize) {
    let mut open = open(song, vec![]);
    open.jump(Ticks::from_quarters(f64::from(QUIET - 1) * 4.0))
        .unwrap();
    open.play().unwrap();
    let mut sound = vec![];
    let turned = BAR + 4_000;
    let mut take = |piece: &[[f32; 2]]| sound.extend_from_slice(piece);
    open.go_on(turned, &mut take).unwrap();
    if !steps.is_empty() {
        let ask = Ask::person(By::new(&Who::new("p1"), 0, 1));
        open.edit(steps, ask).unwrap();
    }
    open.go_on(2 * BAR - turned, &mut take).unwrap();
    assert_eq!(open.how_are_you().refused, None);
    (sound, turned)
}

/// The song as it was, and with this knob turned up, and the sample it was turned on.
fn with_and_without(name: &str) -> [(Vec<[f32; 2]>, usize); 2] {
    let song = new();
    let knobs = macros(&song);
    let knob = knobs.iter().find(|(_, its)| its == name);
    let steps = vec![turned(knob.unwrap().0, 100.0)];
    [vec![], steps].map(|steps| turned_while_it_rings(&song, steps))
}

#[test]
fn turning_a_knob_leaves_what_it_does_not_move_as_it_was() {
    // Air only moves the drums, which rest here. So all that plays and rings is the same, to the last bit.
    let [(left, _), (heard, _)] = with_and_without("Air");
    assert!(heard == left, "Air changed what it doesn't move");
}

#[test]
fn turning_a_knob_cuts_off_nothing_that_rings() {
    // Energy moves the pad and both chords. They go on, only brighter: each hundredth of a second is there.
    let [(left, _), (heard, from)] = with_and_without("Energy");
    assert!(heard[..from] == left[..from]);
    let pairs = heard[from..].chunks(480).zip(left[from..].chunks(480));
    for (i, (now, before)) in pairs.enumerate() {
        let less = much(before) - much(now);
        assert!(less < 6.0, "{less:.1} dB less after {} ms", i * 10);
    }
}

#[test]
#[ignore = "checks/deep/first-song runs it"]
fn the_program_makes_a_file_of_it_all_of_it() {
    let place = Place::new();
    let words = ["render", "--first-song", "--to", "first.wav"].map(Into::into);
    let went = place.command(&words).output().expect("it runs");
    let why = String::from_utf8_lossy(&went.stderr);
    assert!(went.status.success(), "{why}");
    let said: Json = serde_json::from_slice(&went.stdout).expect("one line");
    assert_eq!(said["switched_off"], json!([]));
    let long = said["seconds"].as_f64().expect("a number");
    assert!(long > 120.0, "{said}");
}

/// A window hears its name, and that it's saved.
#[test]
fn the_program_starts_with_it() {
    let place = Place::new();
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

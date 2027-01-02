//! The song stops where the playhead comes to its end, and what rings rings out. On a clock that only moves when it's told to. "At
//! the end of the song" in plan/core.md has the rules, and crates/stage tests what keeps it going.
mod common;

use agent::{Agent, opens};
use common::{Dawai, Place};
use dawai::{Moves, OpenSong, RATE, test_song};
use serde_json::{Value as Json, json};
use song::{By, Id, Kind, Part, Song, Step, Who};
use stage::{Act, Ask, When};
use time::Ticks;

#[path = "common/agent.rs"]
mod agent;
#[path = "common/echo.rs"]
mod echo;
#[path = "../../link/tests/common/window.rs"]
mod window;

/// So many beats a minute that a song is soon over: a bar takes 0.75 s, which is 36,000 samples, and the test song has two.
const FAST: f64 = 320.0;
const BAR: usize = 36_000;
const END: Ticks = Ticks(2 * 3_840);

fn by() -> By {
    By::new(&Who::new("p1"), 0, 1)
}

fn person() -> Ask {
    Ask::person(by())
}

fn open() -> OpenSong {
    with_tempo(test_song(1).unwrap(), FAST)
}

fn with_tempo(song: Song, bpm: f64) -> OpenSong {
    let mut open = OpenSong::new(song, Moves::Steps);
    let tempo = open.stage().song().records().of(Kind::Tempo).next();
    let set = Step::set(tempo.unwrap().0, "bpm", bpm);
    open.edit(vec![set], person()).unwrap();
    open
}

fn own(open: &OpenSong, name: &str, part: Part) -> Id {
    let records = open.stage().song().records();
    let mut tracks = records.of(Kind::Track).map(|(id, _)| id);
    let track = tracks.find(|id| records.name(*id) == Some(name)).unwrap();
    records.own_node(track, part).unwrap()
}

/// The first device of this sort in the song.
fn device(open: &OpenSong, is: &'static str) -> Id {
    let mut nodes = open.stage().song().records().of(Kind::Node);
    let found = nodes.find(|(_, node)| node.get("is") == Some(&is.into()));
    found.unwrap().0
}

fn plays(open: &mut OpenSong, samples: usize) -> Vec<[f32; 2]> {
    let mut sound = vec![];
    open.go_on(samples, |piece| sound.extend_from_slice(piece))
        .unwrap();
    sound
}

/// It has stopped by itself, and stands at its end.
#[track_caller]
fn has_ended(open: &OpenSong) {
    let now = link::Dawai::playback(open);
    assert_eq!(
        (now.has_ended, now.stopped_by, now.at),
        (true, None, END),
        "it plays: {}",
        open.sounding().is_playing
    );
}

fn is_loud(sample: &[f32; 2]) -> bool {
    sample.iter().any(|side| side.abs() >= 0.001)
}

#[test]
fn it_stops_on_the_very_sample_and_sounds_as_if_somebody_had_stopped_it_there() {
    let mut open = open();
    echo::add(&mut open, 70.0);
    // Its end is far away, and a cue stops it on the first beat of bar 3.
    let mut stopped = self::open();
    echo::add(&mut stopped, 70.0);
    let far = Step::set(Id::SONG, "end", Ticks(100 * 3_840));
    stopped.edit(vec![far], person()).unwrap();
    // And one that isn't stopped at all.
    let mut on = OpenSong::new(stopped.stage().song().clone(), Moves::Steps);
    let ask = person().at(When::AtBar(3));
    let changes = open.stage().song().since(0).count();
    for each in [&mut open, &mut stopped, &mut on] {
        each.play().unwrap();
    }
    stopped.cue("stop", vec![Act::Stop], ask).unwrap();
    let turn = link::Dawai::playback(&open).turn;
    let long = 2 * BAR + 4 * RATE as usize;
    let heard = plays(&mut open, long);
    assert!(heard == plays(&mut stopped, long));
    let on = plays(&mut on, long);
    assert!(heard[..2 * BAR] == on[..2 * BAR] && heard != on);
    // The echo rings out.
    assert!(heard[2 * BAR + RATE as usize..].iter().any(is_loud));
    has_ended(&open);
    let now = link::Dawai::playback(&open);
    assert_eq!((now.turn, now.by), (turn + 1, None));
    assert_eq!(open.stage().song().since(0).count(), changes);

    // Play begins the song again, and it ends again.
    open.play().unwrap();
    assert!(!link::Dawai::playback(&open).has_ended);
    let again = plays(&mut open, BAR);
    assert!(again.iter().any(is_loud));
    assert!((0.9..1.1).contains(&(open.sounding().at.quarters() / 4.0)));
    plays(&mut open, 2 * BAR);
    has_ended(&open);
}

#[test]
fn a_hand_on_a_knob_and_a_key_that_is_held_do_not_keep_it_going() {
    let mut open = open();
    let level = own(&open, "Bass", Part::Level);
    let turned = |to: f64| vec![Step::set(level, "set.level", to)];
    let drag = || person().in_group("a drag");
    let track = open.stage().song().records().track_of(level).unwrap();
    open.play().unwrap();
    plays(&mut open, BAR);
    link::Dawai::turns(&mut open, turned(-7.0), drag()).unwrap();
    let note = link::TryNote {
        track,
        pitch: 40,
        velocity: 100,
    };
    link::Dawai::try_note(&mut open, (1, 1), note).unwrap();
    plays(&mut open, 2 * BAR);
    has_ended(&open);
    // Whoever holds them goes on doing that.
    link::Dawai::turns(&mut open, turned(-9.0), drag()).unwrap();
    link::Dawai::lets_go(&mut open, turned(-9.0), drag()).unwrap();
    link::Dawai::let_go_note(&mut open, (1, 1));
    let is = open.stage().song().records().value(level, "set.level");
    assert_eq!(is.unwrap().number(), Some(-9.0));
    has_ended(&open);
}

/// It ends as at Pause: what a hand did is in the song, and nothing is written over the song's beginning.
#[test]
fn what_was_recorded_is_kept() {
    let recorded = |pauses: bool| {
        let mut open = open();
        let filter = device(&open, "filter");
        let turned = |to: f64| vec![Step::set(filter, "set.cutoff", to)];
        let drag = || person().in_group("a drag");
        open.play().unwrap();
        plays(&mut open, 9_600);
        link::Dawai::records(&mut open, true, by()).unwrap();
        link::Dawai::turns(&mut open, turned(900.0), drag()).unwrap();
        plays(&mut open, 14_400);
        link::Dawai::lets_go(&mut open, turned(1_500.0), drag()).unwrap();
        if pauses {
            plays(&mut open, 40_000);
            open.pause().unwrap();
        } else {
            plays(&mut open, 3 * BAR);
            has_ended(&open);
        }
        let is_on = open.stage().recording().is_some();
        link::Dawai::records(&mut open, false, by()).unwrap();
        let points = open.stage().song().records().of(Kind::Point);
        let points: Vec<_> = points
            .map(|(_, point)| (point.get("at").cloned(), point.get("value").cloned()))
            .collect();
        (is_on, points)
    };
    let (kept, paused) = (recorded(false), recorded(true));
    assert!(!kept.1.is_empty());
    assert_eq!(kept, paused);
}

/// The last playback a window was told of among these.
fn playback(all: &[Json]) -> &Json {
    let last = all.iter().rfind(|one| one["is"] == "playback");
    &last.expect("it's about playing")["playback"]
}

/// Everything a window hears up to now.
fn hears(window: &mut window::Window) -> Vec<Json> {
    let no = window.asks(json!({"is": "record", "set": "no"}));
    window.until(no)
}

#[test]
fn a_window_and_an_agent_are_told_that_it_ended() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (mut window, _) = opens(&dawai, &place);
    let agent = Agent::joins(&place, &dawai);
    let other = Agent::joins(&place, &dawai);
    let ask = window.asks(json!({"is": "play"}));
    assert_eq!(window.plays(ask)["playback"]["playing"], true);
    // Eight beats at 91 a minute.
    dawai.does(r#"{"do":"go on","samples":800000}"#);
    let all = hears(&mut window);
    let now = playback(&all);
    assert_eq!(
        (&now["playing"], &now["stopped"], &now["stopped_by"]),
        (&json!(false), &json!("ended"), &Json::Null)
    );
    assert_eq!(now["place"]["at"], 8.0);
    let told = "The song came to its end and stands at 3.";
    let said = agent.does("look", json!({}));
    assert!(said.contains(told), "{said}");
    let said = agent.does("look", json!({}));
    assert!(!said.contains("came to its end"), "{said}");
    // Once it plays again nobody has to know.
    let ask = window.asks(json!({"is": "play"}));
    assert_eq!(window.plays(ask)["playback"].get("stopped"), None);
    let said = other.does("look", json!({}));
    assert!(!said.contains("came to its end"), "{said}");
}

/// Whoever goes past the end while the song plays stops it there, and the reply says so.
#[test]
fn an_agent_that_jumps_past_the_end_reads_that_the_song_has_stopped() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let agent = Agent::joins(&place, &dawai);
    agent.does("cue", json!({"do": [{"play": true}]}));
    dawai.does(r#"{"do":"go on","samples":100000}"#);
    let jump = json!({"do": [{"play": "17|1"}], "when": "now"});
    let said = agent.does("cue", jump);
    let told = "The song came to its end and stands at 17.";
    assert!(said.contains(told), "{said}");
    assert!(said.contains(" is done. It has stopped at 17|1."), "{said}");
    assert!(!said.contains("It plays"), "{said}");
}

/// A person's click there, by what's heard: it only rings out, and the playhead stands where they clicked.
#[test]
fn a_person_who_jumps_past_the_end_stops_it_there() {
    let mut open = open();
    open.play().unwrap();
    let before = plays(&mut open, BAR);
    assert!(before.iter().any(is_loud));
    let there = Ticks(5 * 3_840);
    link::Dawai::jump(&mut open, there, by()).unwrap();
    let after = plays(&mut open, 5 * BAR);
    let now = link::Dawai::playback(&open);
    assert_eq!((now.has_ended, now.at), (true, there));
    assert!(!open.sounding().is_playing);
    assert!(!after[2 * BAR..].iter().any(is_loud), "it only rings out");
}

/// An agent's `look` that waits for its change ends when the song stops before that, and says why.
#[test]
fn a_look_that_waits_ends_when_the_song_stops() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (mut window, _) = opens(&dawai, &place);
    let agent = Agent::joins(&place, &dawai);
    let ask = window.asks(json!({"is": "play"}));
    window.plays(ask);
    let turns = json!({"steps": [{"set": {"bass.level": -9}}], "when": "bar 900"});
    agent.does("edit", turns);
    let waits = {
        let agent = agent.clone();
        std::thread::spawn(move || agent.does("look", json!({"wait": 50})))
    };
    // So that it's asleep.
    std::thread::sleep(std::time::Duration::from_millis(300));
    dawai.does(r#"{"do":"go on","samples":480000}"#);
    let said = waits.join().unwrap();
    let told = "The song came to its end and stands at 3.";
    assert!(said.contains("\n\nWaited "), "{said}");
    assert!(said.contains(told), "{said}");
    let all = hears(&mut window);
    assert_eq!(playback(&all)["stopped"], "ended");
}

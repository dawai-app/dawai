//! A person starts songs and opens others from a window of a real dawai. The rules are the same as for agents, see `songs`.
use super::agent::{Agent, listed, person};
use super::common::{Dawai, Place, window_secret};
use super::window::Window;
use super::{has, until};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;

const SONGS: [&str; 2] = ["--songs", "songs"];

/// A new window, with `hello` and the song.
pub(super) fn comes(dawai: &Dawai, place: &Place) -> (Window, Value, Value) {
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, whole) = window.greet(&window_secret(&place.at("data")), None);
    (window, hello, whole["song"].clone())
}

pub(super) fn open(name: &str) -> Value {
    json!({"is": "open_song", "name": name})
}

pub(super) fn new(name: &str) -> Value {
    json!({"is": "new_song", "name": name})
}

/// Asks for another song, and comes back to it. It's asked once, also right after the one before: the song that's still being
/// closed is waited for.
pub(super) fn goes(
    mut window: Window,
    what: Value,
    dawai: &Dawai,
    place: &Place,
) -> (Window, Value, Value) {
    let ask = window.asks(what);
    while let Some(said) = window.hear() {
        assert_ne!(said["ask"], ask, "{said}");
    }
    comes(dawai, place)
}

fn refused(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    let said = window.until(ask).pop().unwrap();
    assert_eq!(said["is"], "refused", "{said}");
    said
}

fn songs(window: &mut Window) -> Value {
    let ask = window.asks(json!({"is": "songs"}));
    window.until(ask).pop().unwrap()["songs"].clone()
}

/// A track, which stands for a bar that was written.
pub(super) fn writes(window: &mut Window, name: &str) {
    let step = json!({"do": "add_track", "name": name});
    let ask = window.asks(json!({"is": "edit", "steps": [step]}));
    let said = window.until(ask).pop().unwrap();
    assert_ne!(said["is"], "refused", "{said}");
}

#[test]
fn a_person_starts_a_song_and_goes_back_and_both_are_as_they_were() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let (mut window, hello, _) = comes(&dawai, &place);
    assert_eq!((hello.get("opened_by"), hello.get("notes")), (None, None));
    assert_eq!(
        songs(&mut window),
        json!([{"name": "First song", "open": true}])
    );
    writes(&mut window, "Lead");
    let (mut other, _) = person(&dawai, &place);
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);

    // Nobody asks them first, although it plays and an agent is here.
    let (mut window, hello, rain) = goes(window, new("Rain"), &dawai, &place);
    assert_eq!(
        (&hello["opened_by"], &hello["before"]),
        (&json!("You"), &json!("First song"))
    );
    assert!(has(&rain, "Rain") && !has(&rain, "Lead"), "{rain}");
    assert_eq!(dawai.does(r#"{"do":"what's sounding"}"#)["playing"], false);
    // The other window is sent there too, and the agent is told once.
    while other.hear().is_some() {}
    let said = fern.refused("edit", json!({"steps": [{"add": "track", "name": "Lost"}]}));
    assert!(
        said.contains("The person has opened another song, \"Rain\""),
        "{said}"
    );
    assert_eq!(listed(&dawai, &place), ["You", &fern.name]);

    writes(&mut window, "Drops");
    let both = json!([{"name": "First song"}, {"name": "Rain", "open": true}]);
    assert_eq!(songs(&mut window), both);
    let (window, hello, first) = goes(window, open("First song"), &dawai, &place);
    assert_eq!(hello["before"], "Rain");
    assert!(has(&first, "Lead") && !has(&first, "Drops"), "{first}");
    drop(window);

    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, hello, again) = comes(&dawai, &place);
    assert_eq!((again, hello.get("before")), (first, None));
    let (_, _, rain) = goes(window, open("Rain"), &dawai, &place);
    assert!(has(&rain, "Drops") && !has(&rain, "Lead"), "{rain}");
}

#[test]
fn whatever_is_wrong_the_song_stays_open_and_the_window_says_why() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (window, _, _) = goes(window, new("Rain"), &dawai, &place);
    let (mut window, _, before) = goes(window, open("First song"), &dawai, &place);
    let rain = place.at("songs/Rain.dawai/song.jsonl");
    let right = fs::read(&rain).unwrap();
    fs::write(&rain, "nonsense").unwrap();
    for (what, wrong, field) in [
        (
            new("rain"),
            "There's already a song called “rain”.",
            Some("name"),
        ),
        (
            new("a/b"),
            "A name can't have /, \\ or : in it.",
            Some("name"),
        ),
        (new(" "), "Give it a name.", Some("name")),
        (
            open("Snow"),
            "There's no song called “Snow” any more.",
            None,
        ),
        (
            open("Rain"),
            "“Rain” is damaged, so dawai can't read it. Nothing in its folder was changed.",
            None,
        ),
    ] {
        let said = refused(&mut window, what);
        assert_eq!(
            (&said["wrong"], said["field"].as_str()),
            (&json!(wrong), field)
        );
    }
    assert_eq!(fs::read(&rain).unwrap(), b"nonsense");
    fs::write(&rain, right).unwrap();

    // Its history is taken away, so nothing more can go in it.
    let (history, aside) = (
        place.at("songs/First song.dawai/history.jsonl"),
        place.at("aside"),
    );
    fs::rename(&history, &aside).unwrap();
    writes(&mut window, "Lead");
    let wrong = refused(&mut window, open("Rain"))["wrong"].to_string();
    assert!(
        wrong.contains("This song can't be saved now, so it stays open. "),
        "{wrong}"
    );
    refused(&mut window, new("Snow"));
    assert!(!place.at("songs/Snow.dawai").exists());
    let now = person(&dawai, &place).1;
    assert!(now != before && has(&now, "Lead"));

    // Once that's put right it goes on, with nothing lost.
    fs::rename(&aside, &history).unwrap();
    until("it's saved again", || {
        let how = dawai.does(r#"{"do":"how are you"}"#);
        (&how["saved"], &how["saving"]) == (&json!(true), &json!("yes"))
    });
    let (window, _, _) = goes(window, open("Rain"), &dawai, &place);
    let (_, _, first) = goes(window, open("First song"), &dawai, &place);
    assert!(has(&first, "Lead"));
}

/// Or they'd never know that a part of their song is missing.
#[test]
fn whats_wrong_with_the_other_song_reaches_every_window() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
    writes(&mut window, "Lead");
    let (window, _, _) = goes(window, open("First song"), &dawai, &place);
    // Each time in the file that's there by then: dawai puts a damaged one aside.
    let damages = || {
        let history = place.at("songs/Rain.dawai/history.jsonl");
        let mut history = OpenOptions::new().append(true).open(history).unwrap();
        history.write_all(b"nonsense\n").unwrap();
    };
    damages();
    let (window, hello, song) = goes(window, open("Rain"), &dawai, &place);
    // The rest of it is there, and it isn't said twice.
    assert!(has(&song, "Lead"));
    assert_eq!(hello["notes"], Value::Null);
    drop(window);
    let troubles = || {
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let (_, whole) = window.greet(&window_secret(&place.at("data")), None);
        whole["troubles"].clone()
    };
    let told = troubles();
    assert_eq!(told[0]["what"], "end_lost", "{told}");
    assert!(told[0]["after"].as_i64() > Some(0), "{told}");
    assert_eq!(told.as_array().map(Vec::len), Some(1), "{told}");
    assert_eq!(troubles(), told);

    // The same when dawai starts with such a song.
    dawai.stops("TERM");
    damages();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = window.greet(&window_secret(&place.at("data")), None);
    assert_eq!(whole["troubles"][0]["what"], "end_lost");
}

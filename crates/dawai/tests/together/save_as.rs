//! "Save as" in a real dawai: a window saves the open song under another name while it plays and an agent works on it. Nobody is sent
//! away, and the song before stays as it was.
use super::agent::{Agent, listed, opens};
use super::common::{Dawai, Place, until};
use super::has;
use super::moved::{is_open_alone, is_saved, really, written_down};
use super::picks::{comes, goes, new, open, writes};
use super::window::Window;
use serde_json::{Value, json};
use std::fs;

const SONGS: [&str; 2] = ["--songs", "songs"];

fn save_as(name: &str) -> Value {
    json!({"is": "save_as", "name": name})
}

fn is(all: &[Value]) -> Vec<&str> {
    all.iter().map(|one| one["is"].as_str().unwrap()).collect()
}

/// What this window hears of it until it's answered, without how far it is.
fn saves(window: &mut Window, what: Value) -> Vec<Value> {
    let ask = window.asks(what);
    let mut all = window.until(ask);
    all.retain(|one| one["is"] != "saving_as");
    all
}

fn why(window: &mut Window, what: Value) -> Value {
    let said = saves(window, what).pop().unwrap();
    assert_eq!(said["is"], "refused", "{said}");
    said
}

fn named(song: &Value) -> &str {
    let mut song = song.as_array().unwrap().iter();
    let song = song.find(|one| one["id"] == "song");
    song.unwrap()["name"].as_str().unwrap()
}

/// The name of every song among the newest ones, with its number.
fn newest(window: &mut Window) -> Vec<(u64, String)> {
    let ask = window.asks(json!({"is": "recent_songs"}));
    let said = window.until(ask).pop().unwrap();
    let all = said["recent_songs"]["songs"].as_array().unwrap().iter();
    all.map(|one| {
        let name = one["name"].as_str().unwrap().to_string();
        (one["song"].as_u64().unwrap(), name)
    })
    .collect()
}

#[test]
fn everybody_goes_on_in_the_new_song_and_the_old_one_stays_as_it_was() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, hello, _) = goes(window, new("Rain"), &dawai, &place);
    is_open_alone(&place, "songs/Rain.dawai");
    assert_eq!(hello["song"], 2);
    fern.does("look", json!({}));
    let (mut other, whole) = opens(&dawai, &place);
    assert_eq!(whole["song_number"], 2);
    writes(&mut window, "Lead");
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    dawai.does(r#"{"do":"go on","samples":1000}"#);

    // It's told what has changed before it's told that it's done.
    let said = saves(&mut window, save_as("Dusk"));
    let (answer, before) = said.split_last().unwrap();
    assert_eq!(
        (&answer["is"], &answer["song"]),
        (&json!("answer"), &json!(3))
    );
    assert_eq!(answer.get("left_out"), None);
    let number = |all: &[Value]| {
        let one = all.iter().find(|one| one["is"] == "song_number");
        one.map(|one| one["song_number"].clone())
    };
    assert_eq!(number(before), Some(json!(3)), "{before:?}");
    let change = before.iter().find(|one| one["is"] == "change").unwrap();
    assert!(change.to_string().contains("Dusk"), "{change}");
    // The other window too, and both are still here.
    let mut theirs = vec![];
    while !is(&theirs).contains(&"change") || number(&theirs).is_none() {
        theirs.push(other.hear().expect("it stays connected"));
        if theirs.last().unwrap().to_string().contains("Lead") {
            // That was before.
            theirs.clear();
        }
    }
    assert_eq!(number(&theirs), Some(json!(3)));
    assert_eq!(dawai.does(r#"{"do":"what's sounding"}"#)["playing"], true);
    // The new name is dawai's own change.
    assert_eq!(listed(&dawai, &place), ["You", &fern.name, "dawai"]);
    assert_eq!(
        newest(&mut window),
        [
            (3, "Dusk".into()),
            (2, "Rain".into()),
            (1, "First song".into())
        ]
    );

    // For the agent it's the same song, and its work is in the new one alone.
    let steps = json!([
        {"add": "track", "name": "Late"},
        {"add": "node", "is": "notes", "to": "Late", "inside": [{"is": "saw"}]},
    ]);
    let told = fern.does("edit", json!({"steps": steps}));
    assert!(!told.contains("another song"), "{told}");
    is_open_alone(&place, "songs/Dusk.dawai");
    is_saved(&mut dawai);
    until("the one before is closed", || {
        let agreed = fs::read_to_string(place.at("songs/Rain.dawai/name.json"));
        agreed.is_ok_and(|agreed| agreed.contains("Rain"))
    });
    // The next undo of the person takes back their track. The name was nobody's.
    let whole = opens(&dawai, &place).1;
    assert_eq!(named(&whole["song"]), "Dusk");
    let ask = window.asks(json!({"is": "undo", "number": whole["next"]["undo"]}));
    window.until(ask);
    let song = opens(&dawai, &place).1["song"].take();
    assert!(!has(&song, "Lead") && has(&song, "Late") && named(&song) == "Dusk");

    // After a crash it's the one that opens, and then the old one is as it was.
    is_saved(&mut dawai);
    let all = [
        really(&place, "songs/Dusk.dawai"),
        really(&place, "songs/Rain.dawai"),
    ];
    let (last, its) = written_down(&place);
    assert_eq!((&last, &its[..2]), (&all[0], &all[..]));
    dawai.dies();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    assert_eq!(dawai.song(), all[0]);
    let (window, _, dusk) = comes(&dawai, &place);
    assert_eq!(dusk, song);
    let (_, _, rain) = goes(window, open("Rain"), &dawai, &place);
    assert!(has(&rain, "Lead") && !has(&rain, "Late"), "{rain}");
    assert_eq!(named(&rain), "Rain");
}

/// It was renamed in dawai and not in Finder yet, and then it's saved under its folder's name and in another folder.
#[test]
fn whatever_it_was_called_each_folder_has_its_own_songs_name() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
    is_open_alone(&place, "songs/Rain.dawai");
    let steps = json!([{"set": "song", "field": "name", "now": "Snow"}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    window.until(ask);
    is_saved(&mut dawai);
    let said = saves(&mut window, save_as("Dusk"));
    assert_eq!(said.last().unwrap()["song"], 3, "{said:?}");
    until("the one before has its name", || {
        place.at("songs/Snow.dawai").exists() && !place.at("songs/Rain.dawai").exists()
    });
    is_open_alone(&place, "songs/Dusk.dawai");
    // Once more, from the new one.
    let said = saves(&mut window, save_as("Rain"));
    assert_eq!(said.last().unwrap()["song"], 4, "{said:?}");
    is_open_alone(&place, "songs/Rain.dawai");
    is_saved(&mut dawai);
    until("it has closed", || {
        fs::read_to_string(place.at("songs/Dusk.dawai/name.json"))
            .is_ok_and(|agreed| agreed.contains("Dusk"))
    });
    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, _, rain) = comes(&dawai, &place);
    assert_eq!(named(&rain), "Rain");
    for name in ["Snow", "Dusk"] {
        let (at, _, song) = goes(window, open(name), &dawai, &place);
        assert_eq!(named(&song), name);
        window = at;
    }
}

#[test]
fn what_cant_be_done_leaves_the_song_where_it_is() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (window, _, _) = goes(window, new("Rain"), &dawai, &place);
    let (mut window, _, _) = goes(window, open("First song"), &dawai, &place);
    is_open_alone(&place, "songs/First song.dawai");
    let all = || {
        let all = fs::read_dir(place.at("songs")).unwrap();
        let mut all: Vec<_> = all.map(|one| one.unwrap().file_name()).collect();
        all.sort();
        all
    };
    let before = all();
    for (name, wrong, field) in [
        (
            "rain",
            "There's already a song called “rain”.",
            Some("name"),
        ),
        (
            "First song",
            "There's already a song called “First song”.",
            Some("name"),
        ),
        ("a/b", "A name can't have /, \\ or : in it.", Some("name")),
    ] {
        let said = why(&mut window, save_as(name));
        assert_eq!(said["wrong"], wrong);
        assert_eq!(said["field"].as_str(), field);
    }
    let nowhere = json!({"is": "save_as", "name": "Dusk", "at": {"save_in": 99}});
    why(&mut window, nowhere);
    // Nothing goes on, so there's nothing to stop.
    let ask = window.asks(json!({"is": "stop_save_as"}));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "answer");
    assert_eq!(all(), before);
    writes(&mut window, "Lead");
    is_saved(&mut dawai);
    assert_eq!(dawai.song(), really(&place, "songs/First song.dawai"));
}

/// The song has a recording that takes a while, so there's time to think better of it.
#[test]
fn a_person_can_stop_it_and_ask_again() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
    is_open_alone(&place, "songs/Rain.dawai");
    is_saved(&mut dawai);
    // Nobody can know the size that it is before it's read, and it isn't what its name says. So it's read to the end and left.
    let samples = place.at("songs/Rain.dawai/samples");
    fs::create_dir_all(&samples).unwrap();
    let slow = samples.join(format!("{}.wav", "0".repeat(64)));
    let file = fs::File::create(&slow).unwrap();
    file.set_len(3_000_000_000).unwrap();
    let asked = window.asks(save_as("Dusk"));
    while window.hear().expect("it's told")["is"] != "saving_as" {}
    let stop = window.asks(json!({"is": "stop_save_as"}));
    let (mut answers, mut asks) = (vec![], vec![asked, stop]);
    while !asks.is_empty() {
        let said = window.hear().expect("an answer");
        if let Some(n) = asks.iter().position(|ask| said["ask"] == *ask) {
            asks.remove(n);
            answers.push((said["ask"].as_u64().unwrap(), said["is"].clone()));
        }
    }
    answers.sort_by_key(|(ask, _)| *ask);
    assert_eq!(
        answers,
        [(asked, json!("refused")), (stop, json!("answer"))]
    );
    let left = fs::read_dir(place.at("songs")).unwrap();
    assert_eq!(left.count(), 2, "only First song and Rain");
    fs::remove_file(&slow).unwrap();
    writes(&mut window, "Lead");
    let said = saves(&mut window, save_as("Dusk"));
    assert_eq!(said.last().unwrap()["is"], "answer", "{said:?}");
    is_open_alone(&place, "songs/Dusk.dawai");
}

/// Its folder is gone with a change that couldn't be saved. From memory it goes on elsewhere, and dawai stops with everything saved.
#[test]
fn a_song_that_cant_be_saved_is_saved_elsewhere() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
    is_open_alone(&place, "songs/Rain.dawai");
    writes(&mut window, "Lead");
    is_saved(&mut dawai);
    fs::remove_dir_all(place.at("songs/Rain.dawai")).unwrap();
    writes(&mut window, "Late");
    until("it can't be saved", || {
        dawai.does(r#"{"do":"how are you"}"#)["saving"] != "yes"
    });
    let said = saves(&mut window, save_as("Dusk"));
    assert_eq!(said.last().unwrap()["is"], "answer", "{said:?}");
    is_saved(&mut dawai);
    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let song = comes(&dawai, &place).2;
    assert!(has(&song, "Lead") && has(&song, "Late") && named(&song) == "Dusk");
}

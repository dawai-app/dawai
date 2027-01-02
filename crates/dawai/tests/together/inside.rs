//! What's in a song that isn't open, as a window asks a real dawai for it: its sounds, to hear them and bring them into the open
//! one, and its versions, to open it at one.
use super::albums::{Files, adds};
use super::common::{Dawai, Place, window_secret};
use super::picks::{comes, goes, new, open, writes};
use super::window::Window;
use super::{has, until};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const SONGS: [&str; 2] = ["--songs", "songs"];

/// Every file and folder in there, with what's in it and when it was changed.
fn all_of(at: &Path) -> Vec<(PathBuf, Option<Vec<u8>>, SystemTime)> {
    let (mut all, mut to_go) = (vec![], vec![at.to_path_buf()]);
    while let Some(at) = to_go.pop() {
        let seen = fs::symlink_metadata(&at).unwrap();
        let content = seen.is_file().then(|| fs::read(&at).unwrap());
        if seen.is_dir() {
            to_go.extend(fs::read_dir(&at).unwrap().map(|one| one.unwrap().path()));
        }
        all.push((at, content, seen.modified().unwrap()));
    }
    all.sort();
    all
}

/// A quiet tone, so nobody takes it for silence.
fn tone(long: usize) -> Vec<u8> {
    let sound = (0..long).map(|i| [0.5 * (i as f32 * 0.05).sin(); 2]);
    sound_files::float_wav(&sound.collect::<Vec<_>>(), 48_000).unwrap()
}

/// Has dawai read this sound for the song that's open, as far as its last word. It can be used as long as the connection is there.
fn reads(dawai: &Dawai, place: &Place, hello: &Value, sound: &Value) -> (Window, Value) {
    let secret = window_secret(&place.at("data"));
    let says = json!({"is": "hello", "version": 1, "secret": secret, "window": hello["window"], "sound": sound});
    let mut last = None;
    until("the window's last file is gone", || {
        let mut file = Window::at(dawai.window, None).expect("it's let in");
        file.say(&says);
        let mut next = file.hear().expect("it's answered");
        while next["is"] == "ready" || next["is"] == "took" {
            next = file.hear().expect("what came of it");
        }
        let is_busy = next["why"] == "busy";
        last = Some((file, next));
        !is_busy
    });
    last.unwrap()
}

/// Brings this sound into the song that's open, and gives what the sample is called.
fn brings(
    dawai: &Dawai,
    place: &Place,
    (window, hello): (&mut Window, &Value),
    sound: &Value,
) -> String {
    let (_file, read) = reads(dawai, place, hello, sound);
    assert_eq!(read["is"], "read", "{read}");
    let steps = json!([{"do": "add_sample", "as": "?sample", "file": read["file"]}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let done = window.until(ask).pop().unwrap();
    assert_ne!(done["is"], "refused", "{done}");
    read["name"].as_str().unwrap().into()
}

/// What a window is answered, past everything else it's told.
fn asks(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    window.until(ask).pop().unwrap()
}

/// Songs 1, `First song`, and 2, `Rain`, which has the sample Thud and a version from before its track Drops. The first one is open.
fn two_songs(dawai: &Dawai, place: &Place) -> (Window, Value, Value) {
    fs::create_dir(place.at("Loops")).unwrap();
    fs::write(place.at("Loops/Thud.wav"), tone(24_000)).unwrap();
    let loops = adds(dawai, place, "Loops");
    let mut files = Files::comes(dawai, place);
    files.reads(loops);
    let thud = files.asks(json!({"is": "sounds", "for": "thud"}))["sounds"][0]["sound"].take();
    let (window, _, _) = comes(dawai, place);
    let (mut window, hello, _) = goes(window, new("Rain"), dawai, place);
    assert_eq!(hello["song"], 2);
    let name = brings(dawai, place, (&mut window, &hello), &thud);
    assert_eq!(name, "Thud");
    let made = asks(&mut window, json!({"is": "new_version", "name": "First"}));
    assert_eq!(made["version"], 1, "{made}");
    writes(&mut window, "Drops");
    let now = goes(window, open("First song"), dawai, place);
    // Until then the last one is still being closed.
    let song = place.at("songs/Rain.dawai/song.jsonl");
    until("it's closed", || {
        fs::read_to_string(&song).is_ok_and(|all| all.contains("\"Drops\""))
            && is_free(&place.at("songs/Rain.dawai/in-use"))
    });
    now
}

/// Whether nobody has the song with this open.
fn is_free(in_use: &Path) -> bool {
    let file = fs::File::options().write(true).open(in_use).unwrap();
    file.try_lock().is_ok()
}

#[test]
fn a_window_hears_and_brings_in_a_sound_of_a_closed_song_and_changes_nothing_there() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (mut window, hello, _) = two_songs(&dawai, &place);
    let has_it = hello["takes"].as_array().unwrap();
    assert!(has_it.contains(&json!("inside_songs")), "{hello}");
    let rain = place.at("songs/Rain.dawai");
    let before = all_of(&rain);

    let mut files = Files::comes(&dawai, &place);
    let found = files.asks(json!({"is": "inside", "song": 2}));
    let thud = &found["sounds"][0];
    let right = json!([{"sound": thud["sound"], "name": "Thud", "length": 0.5}]);
    assert_eq!((&found["sounds"], &found["all"]), (&right, &json!(1)));
    let version = &found["versions"][0];
    assert_eq!(
        (&version["version"], &version["name"], &version["by"]),
        (&json!(1), &json!("First"), &json!("You"))
    );
    let then = files.asks(json!({"is": "inside", "song": 2, "version": 1}));
    assert_eq!((&then["sounds"], &then["versions"]), (&right, &json!([])));
    let none = files.asks(json!({"is": "inside", "song": 1}));
    assert_eq!(none["sounds"], json!([]), "{none}");

    let press = json!({"is": "try_sound", "in_folder": thud["sound"], "velocity": 100, "note": 1});
    assert_eq!(asks(&mut window, press)["is"], "answer");
    let went = dawai.does(r#"{"do":"go on","samples":12000}"#);
    let loudest = went["loudest"].as_f64().unwrap();
    assert!(loudest > 0.05 && loudest < 1.0, "{loudest}");
    asks(&mut window, json!({"is": "let_go_note", "note": 1}));

    let name = brings(&dawai, &place, (&mut window, &hello), &thud["sound"]);
    assert_eq!(name, "Thud");
    let samples = || fs::read_dir(place.at("songs/First song.dawai/samples")).unwrap();
    assert_eq!(samples().count(), 1);
    // It's in the song already, so there's no second one.
    let (file, read) = reads(&dawai, &place, &hello, &thud["sound"]);
    assert!(read.get("same").is_some(), "{read}");
    drop(file);
    assert_eq!(samples().count(), 1);
    assert_eq!(all_of(&rain), before);

    // Something else is in its file by now.
    let samples = fs::read_dir(rain.join("samples")).unwrap();
    for one in samples {
        fs::write(one.unwrap().path(), tone(23_999)).unwrap();
    }
    let (_file, no) = reads(&dawai, &place, &hello, &thud["sound"]);
    assert_eq!((&no["is"], &no["why"]), (&json!("no"), &json!("damaged")));
    let found = files.asks(json!({"is": "inside", "song": 2}));
    assert_eq!(found["sounds"][0]["missing"], true, "{found}");

    fs::write(rain.join("song.jsonl"), "nonsense").unwrap();
    let no = files.asks(json!({"is": "inside", "song": 2}));
    assert_eq!(
        (&no["is"], &no["why"]),
        (&json!("refused"), &json!("damaged"))
    );
    assert_eq!(no["versions"][0]["name"], "First");
    dawai.stops("TERM");
    let at = place.at("").display().to_string();
    for text in [found.to_string(), no.to_string(), dawai.rest()] {
        assert!(!text.contains(&at), "{text}");
    }
}

#[test]
fn a_closed_song_is_opened_at_one_of_its_versions() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, hello, _) = two_songs(&dawai, &place);
    assert_eq!(hello.get("at_version"), None);
    let at = |version: u64| json!({"is": "open_song", "song": 2, "version": version});

    // Its latest work was in none, so that's made one first.
    let (mut window, hello, rain) = goes(window, at(1), &dawai, &place);
    let went = &hello["at_version"];
    assert_eq!(
        (&went["version"], &went["made_version"], went.get("why")),
        (&json!(1), &json!(2), None),
        "{hello}"
    );
    assert!(has(&rain, "Rain") && !has(&rain, "Drops"), "{rain}");
    // One undo takes it back.
    let undone = asks(&mut window, json!({"is": "undo", "number": went["change"]}));
    assert_ne!(undone["is"], "refused", "{undone}");
    let (_, again, rain) = comes(&dawai, &place);
    assert!(has(&rain, "Drops"), "{rain}");
    assert_eq!(&again["at_version"], went, "it's said to every window");

    // It's the same as its second one already, so there's nothing to change and nothing to undo.
    let (window, _, _) = goes(window, open("First song"), &dawai, &place);
    let (window, hello, rain) = goes(window, at(2), &dawai, &place);
    assert_eq!(hello["at_version"], json!({"version": 2}));
    assert!(has(&rain, "Drops"));

    // One that can't be opened leaves the song open as it was last, and makes no other.
    let (window, _, _) = goes(window, open("First song"), &dawai, &place);
    let (window, hello, rain) = goes(window, at(9), &dawai, &place);
    let none = json!({"version": 9, "why": "not_there"});
    assert_eq!((&hello["at_version"], &hello["song"]), (&none, &json!(2)));
    assert!(has(&rain, "Drops"));
    let (window, _, _) = goes(window, open("First song"), &dawai, &place);
    let versions = place.at("songs/Rain.dawai/versions");
    fs::write(versions.join("1/song.jsonl"), "nonsense").unwrap();
    let (window, hello, rain) = goes(window, at(1), &dawai, &place);
    let damaged = json!({"version": 1, "why": "damaged"});
    assert_eq!(hello["at_version"], damaged);
    assert!(has(&rain, "Drops"));
    assert_eq!(fs::read_dir(&versions).unwrap().count(), 2);
    // Opened without one, there's nothing to say.
    let (window, _, _) = goes(window, open("First song"), &dawai, &place);
    let plain = json!({"is": "open_song", "song": 2});
    let (_, hello, _) = goes(window, plain, &dawai, &place);
    assert_eq!(hello.get("at_version"), None);
}

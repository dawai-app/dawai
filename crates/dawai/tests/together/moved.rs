//! Somebody moves or renames the open song's folder in Finder. On a Mac the answer where it is comes from macOS, and on Linux from
//! what stands in for it: see `mac::where_is`.
use super::agent::{Agent, opens};
use super::common::{Dawai, Place};
use super::picks::{comes, goes, new, open, writes};
use super::window::Window;
use super::{has, until};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SONGS: [&str; 2] = ["--songs", "songs"];
const HOW: &str = r#"{"do":"how are you"}"#;

/// Somebody does this in Finder.
fn moves(place: &Place, from: &str, to: &str) {
    fs::create_dir_all(place.at(to).parent().unwrap()).unwrap();
    fs::rename(place.at(from), place.at(to)).unwrap();
}

pub(super) fn is_saved(dawai: &mut Dawai) {
    until("it's saved", || {
        let how = dawai.does(HOW);
        (&how["saved"], &how["saving"]) == (&json!(true), &json!("yes"))
    });
}

/// What dawai's own files say, so what a start after a crash goes by: the song that was open last, and the newest songs.
pub(super) fn written_down(place: &Place) -> (PathBuf, Vec<PathBuf>) {
    let read = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(place.at("data").join(name)).unwrap()).unwrap()
    };
    let path = |one: &Value| PathBuf::from(one.as_str().unwrap());
    let all = read("newest-songs.json");
    let all = all["songs"].as_array().unwrap().iter().map(path).collect();
    (path(&read("last-song.json")["song"]), all)
}

pub(super) fn really(place: &Place, at: &str) -> PathBuf {
    fs::canonicalize(place.at(at)).unwrap()
}

/// This one is open, and the one before is closed. That goes on for a moment after the window has the new one, and until then whoever
/// moves the one before in Finder moves a song that's still being saved, so dawai knows where it went. The newest songs are written
/// down when all of it is done.
pub(super) fn is_open_alone(place: &Place, at: &str) {
    let now = really(place, at);
    until("the one before is closed", || {
        let (last, newest) = written_down(place);
        last == now && newest.first() == Some(&now)
    });
}

/// The song's own name, in a window that has just come. Nothing it's told has a path in it.
fn name(dawai: &Dawai, place: &Place) -> String {
    let whole = opens(dawai, place).1;
    let at = place.at("").display().to_string();
    assert!(!whole.to_string().contains(&at), "{whole}");
    let song = whole["song"].as_array().unwrap();
    let song = song.iter().find(|one| one["id"] == "song").unwrap();
    song["name"].as_str().unwrap().into()
}

/// Adds this track, and gives the first thing that's said of this from then on, before or after the answer.
fn adds(window: &mut Window, track: &str, hears: &str) -> Value {
    let step = json!({"do": "add_track", "name": track});
    let ask = window.asks(json!({"is": "edit", "steps": [step]}));
    let mut said = window.until(ask);
    assert_eq!(said.last().unwrap()["is"], "change", "{said:?}");
    loop {
        if let Some(one) = said.iter_mut().find(|one| one["is"] == hears) {
            return one[hears].take();
        }
        said = vec![window.hear().expect("it's told")];
    }
}

/// Another name from dawai, which the folder gets once the song is closed.
fn names(window: &mut Window, name: &str) {
    let steps = json!([{"set": "song", "field": "name", "now": name}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "change");
}

fn copies(place: &Place, from: &str, to: &str) {
    let _ = fs::remove_dir_all(place.at(to));
    let mut copies = Command::new("cp");
    copies.arg("-R").args([place.at(from), place.at(to)]);
    assert!(copies.status().unwrap().success());
}

#[test]
fn a_song_thats_moved_and_renamed_goes_on_there_with_that_name() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
    is_open_alone(&place, "songs/Rain.dawai");
    // dawai's own name for it, which the folder hasn't got yet. Whoever renamed last wins.
    names(&mut window, "Dusk");
    is_saved(&mut dawai);

    // Only moved, so it keeps its name.
    moves(&place, "songs/Rain.dawai", "Album/Rain.dawai");
    assert_eq!(adds(&mut window, "Drops", "song_in"), "Album");
    is_saved(&mut dawai);
    let (album, first) = (
        really(&place, "Album/Rain.dawai"),
        really(&place, "songs/First song.dawai"),
    );
    assert_eq!(
        written_down(&place),
        (album.clone(), vec![album, first.clone()])
    );
    assert_eq!(name(&dawai, &place), "Dusk");

    copies(&place, "Album/Rain.dawai", "Before");
    fs::copy(
        place.at("data/newest-songs.json"),
        place.at("newest before"),
    )
    .unwrap();

    // Moved once more, and renamed.
    moves(&place, "Album/Rain.dawai", "Other/Storm.dawai");
    assert_eq!(adds(&mut window, "Late", "song_in"), "Other");
    until("it has the name", || name(&dawai, &place) == "Storm");
    is_saved(&mut dawai);
    let storm = really(&place, "Other/Storm.dawai");
    assert_eq!(written_down(&place), (storm.clone(), vec![storm, first]));
    until("they agree", || {
        let agreed = fs::read_to_string(place.at("Other/Storm.dawai/name.json"));
        agreed.is_ok_and(|agreed| agreed.contains("Storm"))
    });
    assert!(!place.at("songs/Rain.dawai").exists() && !place.at("Album/Rain.dawai").exists());

    // It's no edit of the person's: their next undo takes back the track.
    let whole = opens(&dawai, &place).1;
    let ask = window.asks(json!({"is": "undo", "number": whole["next"]["undo"]}));
    window.until(ask);
    let song = opens(&dawai, &place).1["song"].take();
    assert!(has(&song, "Drops") && !has(&song, "Late"), "{song}");
    assert_eq!(name(&dawai, &place), "Storm");
    let list = fern.does("project", json!({"do": "list"}));
    assert!(
        list.lines()
            .any(|line| line.starts_with("Storm (in Other) (open)")),
        "{list}"
    );
    assert!(!list.contains("Rain") && !list.contains("Dusk"), "{list}");

    // After a crash it's found there, also if that came before the newest songs, `name.json` or the song itself was written. Where
    // the song is always comes first.
    is_saved(&mut dawai);
    dawai.dies();
    for not_written in ["", "/name.json", "/."] {
        fs::copy(
            place.at("newest before"),
            place.at("data/newest-songs.json"),
        )
        .unwrap();
        let [from, to] = ["Before", "Other/Storm.dawai"].map(|song| format!("{song}{not_written}"));
        match not_written {
            "" => {}
            "/name.json" => drop(fs::copy(place.at(&from), place.at(&to)).unwrap()),
            _ => copies(&place, "Before", "Other/Storm.dawai"),
        }
        let mut dawai = Dawai::keeps(&place, "data", &SONGS);
        assert_eq!(
            dawai.song(),
            really(&place, "Other/Storm.dawai"),
            "{not_written}"
        );
        assert_eq!(name(&dawai, &place), "Storm", "{not_written}");
        assert!(has(&opens(&dawai, &place).1["song"], "Drops"));
        is_saved(&mut dawai);
        dawai.dies();
    }
}

/// A name from dawai still goes to the folder when the song is closed, wherever that is. One from Finder that dawai doesn't allow
/// doesn't go to the song, and isn't taken from the folder.
#[test]
fn at_the_end_the_folder_has_the_name_it_should_where_it_is_now() {
    let long = "x".repeat(200);
    for (to, left) in [
        (
            "Album/Rain.dawai".to_string(),
            "Album/Dusk.dawai".to_string(),
        ),
        (format!("Album/{long}.dawai"), format!("Album/{long}.dawai")),
    ] {
        let place = Place::new();
        let mut dawai = Dawai::keeps(&place, "data", &SONGS);
        let (window, _, _) = comes(&dawai, &place);
        let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
        is_open_alone(&place, "songs/Rain.dawai");
        names(&mut window, "Dusk");
        is_saved(&mut dawai);
        moves(&place, "songs/Rain.dawai", &to);
        assert_eq!(adds(&mut window, "Drops", "song_in"), "Album");
        is_saved(&mut dawai);
        assert_eq!(name(&dawai, &place), "Dusk");
        dawai.stops("TERM");
        assert_eq!(written_down(&place).0, really(&place, &left));
    }
}

/// Another song is put where it was, and it goes into the Bin. Nothing is written in either, and out of the Bin it's saved again.
#[test]
fn in_the_bin_it_isnt_saved_and_the_song_in_its_place_is_left_alone() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (mut window, _, _) = goes(window, new("Rain"), &dawai, &place);
    writes(&mut window, "Drops");
    let (mut window, _, _) = goes(window, open("First song"), &dawai, &place);
    is_open_alone(&place, "songs/First song.dawai");
    is_saved(&mut dawai);
    moves(&place, "songs/First song.dawai", ".Trash/First song.dawai");
    moves(&place, "songs/Rain.dawai", "songs/First song.dawai");
    let read = |at: &str| fs::read(place.at(at).join("history.jsonl")).unwrap();
    let all = || {
        (
            read(".Trash/First song.dawai"),
            read("songs/First song.dawai"),
        )
    };
    let before = all();
    let saving = adds(&mut window, "Late", "saving");
    assert_eq!(saving["saving"], "failing", "{saving}");
    let said = "The song's folder isn't in “songs” any more. Put it back there, and dawai saves again by itself.";
    assert!(saving.to_string().contains(said), "{saving}");
    assert!(all() == before);
    assert_eq!(
        written_down(&place).0,
        really(&place, "songs/First song.dawai")
    );

    moves(&place, ".Trash/First song.dawai", "songs/Hail.dawai");
    until("it has the name", || name(&dawai, &place) == "Hail");
    is_saved(&mut dawai);
    assert!(read("songs/First song.dawai") == before.1);
    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    assert_eq!(dawai.song(), really(&place, "songs/Hail.dawai"));
    let song = opens(&dawai, &place).1["song"].take();
    assert!(has(&song, "Late") && !has(&song, "Drops"), "{song}");
}

/// Whoever opens that other song has the file that says which song was open last, for as long as its disk hangs. The open one is
/// saved all the same, and where it is gets written down with a later save.
#[cfg(target_os = "linux")]
#[test]
fn a_disk_that_hangs_elsewhere_doesnt_keep_a_moved_song_from_being_saved() {
    use super::anywhere::HOLDS;
    use std::io::{BufRead, BufReader};
    use std::os::unix::fs::MetadataExt;
    use std::process::Stdio;

    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (window, _, _) = comes(&dawai, &place);
    let (window, _, _) = goes(window, new("Rain"), &dawai, &place);
    let (mut window, _, _) = goes(window, open("First song"), &dawai, &place);
    is_open_alone(&place, "songs/First song.dawai");
    let was = really(&place, "songs/First song.dawai");
    let mut holds = Command::new("python3")
        .args(["-I", "-c", HOLDS])
        .arg(place.at("songs/Rain.dawai/history.jsonl"))
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3");
    let mut said = String::new();
    BufReader::new(holds.stdout.take().unwrap())
        .read_line(&mut said)
        .unwrap();
    window.asks(open("Rain"));
    // Somebody waits for that file once Linux has asked for it back.
    let file = fs::metadata(place.at("songs/Rain.dawai/history.jsonl"))
        .unwrap()
        .ino();
    until("it's being opened", || {
        let locks = fs::read_to_string("/proc/locks").unwrap();
        locks
            .lines()
            .any(|line| line.contains("BREAKING") && line.contains(&format!(":{file} ")))
    });
    let (mut other, _, _) = comes(&dawai, &place);

    moves(&place, "songs/First song.dawai", "Album/First song.dawai");
    writes(&mut other, "Lead");
    is_saved(&mut dawai);
    let now = really(&place, "Album/First song.dawai");
    assert_eq!(written_down(&place).0, was, "nobody could write it down");

    holds.kill().unwrap();
    holds.wait().unwrap();
    while other.hear().is_some() {}
    let (window, _, _) = comes(&dawai, &place);
    until("it's written down", || {
        written_down(&place).0 == really(&place, "songs/Rain.dawai")
    });
    assert!(written_down(&place).1.contains(&now));
    let (_, _, first) = goes(window, open("First song (in Album)"), &dawai, &place);
    assert!(has(&first, "Lead"), "{first}");
}

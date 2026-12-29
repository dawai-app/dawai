//! Real copies of the program, with a song each, asked what a test can ask from outside.
mod common;

use common::{Dawai, Place};
use serde_json::{Value, json};
use sound_files::SoundFile;
use std::ffi::OsString;
use std::fs;
use std::path::Path;
use std::process::{Output, Stdio};

fn render(place: &Place, words: &[&str]) -> Output {
    let words = ["render"].iter().chain(words).map(OsString::from);
    let mut command = place.command(&words.collect::<Vec<_>>());
    command.stdin(Stdio::null()).output().expect("it starts")
}

fn render_to(to: &Path) -> String {
    json!({"do": "render", "to": to}).to_string()
}

/// What the command puts in a file for this song.
fn alone(place: &Place, song: u32) -> Vec<u8> {
    let name = format!("alone-{song}.wav");
    let went = render(place, &["--test-song", &song.to_string(), "--to", &name]);
    assert!(went.status.success(), "{went:?}");
    fs::read(place.at(&name)).expect("it made it")
}

#[test]
fn one_command_makes_a_sound_file_and_stops() {
    let place = Place::new();
    let went = render(&place, &["--test-song", "1", "--to", "song.wav"]);
    assert!(went.status.success() && went.stderr.is_empty(), "{went:?}");
    let said: Value = serde_json::from_slice(&went.stdout).expect("one line");
    assert_eq!(said["switched_off"], json!([]));
    assert_eq!(said["still_sounding"], false);
    let file = SoundFile::open(&place.at("song.wav")).expect("it can be read");
    assert_eq!((file.rate, file.channels), (48_000, 2));
    assert_eq!(said["seconds"], file.frames as f64 / 48_000.0);
    // It made that, and no folder or anything else.
    let all = fs::read_dir(place.at("")).expect("it's there");
    assert_eq!(all.count(), 1);
}

#[test]
fn a_file_is_only_made_where_it_may_be() {
    let place = Place::new();
    fs::write(place.at("mine.wav"), "mine").expect("a file");
    std::os::unix::fs::symlink(".dawai", place.at("link")).expect("a link");
    for (to, says) in [
        ("mine.wav", "already something with that name"),
        (".dawai/song.wav", "belongs to another app"),
        ("dawai-safe-copies/song.wav", "belongs to another app"),
        ("link/song.wav", "belongs to another app"),
        ("not-there/song.wav", "couldn't write"),
    ] {
        let went = render(&place, &["--test-song", "1", "--to", to]);
        let why = String::from_utf8_lossy(&went.stderr);
        assert!(why.starts_with("dawai didn't render: "), "{why}");
        assert!(why.contains(says), "{to}: {why}");
        assert_eq!(went.status.code(), Some(2));
        assert!(went.stdout.is_empty());
    }
    let mine = fs::read_to_string(place.at("mine.wav"));
    assert_eq!(mine.expect("it's there"), "mine");
    let all = fs::read_dir(place.at("")).expect("it's there");
    assert_eq!(all.count(), 2, "nothing was made");
}

/// Two copies at once, each with a different song. One stops and is started again while the other goes on.
#[test]
fn two_copies_play_a_song_each() {
    // The fastest, so they're the shortest.
    const SONGS: [u32; 2] = [98, 99];
    let place = Place::new();
    let [first, second] = SONGS.map(|song| alone(&place, song));
    assert!(first != second);

    let mut one = Dawai::stepped(&place, "one", SONGS[0]);
    let mut two = Dawai::stepped(&place, "two", SONGS[1]);
    for each in [&mut one, &mut two] {
        assert_eq!(each.does(r#"{"do":"what's sounding"}"#)["playing"], false);
        each.does(r#"{"do":"play"}"#);
        let went = each.does(r#"{"do":"go on","samples":30000}"#);
        assert!(went["loudest"].as_f64().expect("a number") > 0.05);
        assert_eq!(went["landed"], json!([]));
    }
    one.does(&render_to(&place.at("one.wav")));
    one.stops("TERM");
    let before = two.does(r#"{"do":"what's sounding"}"#);
    assert_eq!(
        (&before["playing"], &before["bar"]),
        (&json!(true), &json!(1))
    );
    let clips = before["clips"].as_array().expect("a list");
    let names: Vec<_> = clips.iter().map(|clip| &clip["name"]).collect();
    assert_eq!(names, ["Bass", "Tune"]);

    // It's a song from the start again: nobody saves one for tests.
    let mut one = Dawai::stepped(&place, "one", SONGS[0]);
    one.does(&render_to(&place.at("again.wav")));
    let now = one.does(r#"{"do":"what's sounding"}"#);
    assert_eq!((&now["bar"], &now["beat"]), (&json!(1), &json!(1.0)));
    two.does(r#"{"do":"go on","samples":100000}"#);
    let after = two.does(r#"{"do":"what's sounding"}"#);
    assert!(after["bar"].as_i64() > before["bar"].as_i64(), "{after}");
    two.does(&render_to(&place.at("two.wav")));
    for (name, want) in [("one", &first), ("again", &first), ("two", &second)] {
        let made = fs::read(place.at(&format!("{name}.wav")));
        assert!(made.expect("it made it") == *want, "{name}");
    }
    one.stops("TERM");
    two.stops("TERM");
}

#[test]
fn it_answers_every_line_and_a_wrong_one_changes_nothing() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    dawai.does(r#"{"do":"play"}"#);
    dawai.does(r#"{"do":"go on","samples":10000}"#);
    let before = dawai.does(r#"{"do":"what's sounding"}"#);
    for line in ["", "play", "{}", r#"{"do":"stop"}"#, r#"{"do":"go on"}"#] {
        let answer = dawai.answers(line);
        assert_eq!(answer["ok"], false, "{line}");
        assert!(answer["why"].is_string());
    }
    let theirs = dawai.answers(&render_to(&place.at(".dawai/x.wav")));
    let why = theirs["why"].as_str().expect("it says why");
    assert!(why.contains("belongs to another app"), "{why}");
    assert_eq!(dawai.does(r#"{"do":"what's sounding"}"#), before);

    assert_eq!(
        dawai.does(r#"{"do":"has everything landed"}"#)["landed"],
        true
    );
    let how = json!({
        "ok": true,
        "saved": false,
        "saving": "never",
        "notes": [],
        "switched_off": [],
        "recordings": [],
        "cant_be_heard": null,
        "device": "none is used",
        "dropouts": "not known",
        "overloads": "not known",
        "longest_wait": "not known",
        "memory_reserved": "not known",
        "busy": "not known",
        "late": { "plans": 0, "tempos": 0, "most_ms": 0.0 },
        "sound": "not known",
        "kept": null,
    });
    assert_eq!(dawai.does(r#"{"do":"how are you"}"#), how);
    dawai.does(r#"{"do":"pause"}"#);
    assert_eq!(dawai.does(r#"{"do":"what's sounding"}"#)["playing"], false);
    dawai.stops("TERM");
}

/// Whoever was asking is gone. The music plays on.
#[test]
fn it_runs_on_when_nobody_asks_any_more() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    dawai.does(r#"{"do":"play"}"#);
    dawai.is_left_alone();
    std::thread::sleep(std::time::Duration::from_millis(100));
    assert!(dawai.is_running());
    dawai.stops("TERM");
}

#[test]
fn it_stops_when_asked_even_while_it_is_busy() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    dawai.does(r#"{"do":"play"}"#);
    // A day of music, which takes longer than any test waits.
    dawai.asks(r#"{"do":"go on","samples":4147200000}"#);
    dawai.stops("TERM");
}

/// Whoever starts it for a try asks it this first, to see that it knows the word that keeps it silent.
#[test]
fn stepped_and_muted_together_are_refused_before_anything_is_made() {
    let place = Place::new();
    // `both` has the other one.
    let mut words = common::both(&place.at("data"), (0, 0));
    words.push("--stepped".into());
    let went = place.command(&words).output().expect("it runs");
    let why = String::from_utf8_lossy(&went.stderr);
    assert_eq!(went.status.code(), Some(2), "{why}");
    assert!(
        why.contains("there's nothing for --muted to keep silent"),
        "{why}"
    );
    assert!(went.stdout.is_empty() && !place.at("data").exists());
}

//! Sound files from the Mac, in a real dawai with a made-up home folder.
use super::agent::{Agent, number, opens, song};
use super::common::{Dawai, Place, until};
use super::has;
use serde_json::{Value, json};
use sound_files::float_wav;
use std::fs;
use tools::Example;

const SONGS: [&str; 2] = ["--songs", "songs"];
const RATE: u32 = 48_000;

/// Two seconds with a hit on each beat of 120 bpm.
fn break_wav() -> Vec<u8> {
    let sound: Vec<[f32; 2]> = (0..2 * RATE as usize)
        .map(|i| {
            let since = (i % (RATE as usize / 2)) as f32;
            [0.5 * (-since / 400.0).exp() * (since * 0.9).cos(); 2]
        })
        .collect();
    float_wav(&sound, RATE).unwrap()
}

/// As an agent does it: in, cut, played, and there again after a restart.
#[test]
fn a_file_is_cut_and_played_and_still_there_after_a_restart() {
    let place = Place::new();
    let file = place.at("Music/break_120bpm.wav");
    fs::create_dir(place.at("Music")).unwrap();
    fs::write(&file, break_wav()).unwrap();
    let is_now = || {
        (
            fs::read(&file).unwrap(),
            fs::metadata(&file).unwrap().modified().unwrap(),
        )
    };
    let before = is_now();

    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let said = fern.does("edit", json!({"steps": [
        {"add": "sample", "file": "~/Music/break_120bpm.wav", "name": "Break"},
        {"set": {"break.slices": "hits"}},
        {"add": "track", "name": "Chops"},
        {"add": "node", "is": "notes", "name": "Kit", "to": "chops", "inside": [
            {"is": "sampler", "set": {"samples": [{"slices": "break", "from": "C2"}]}}
        ]},
        {"add": "clip", "to": "chops", "name": "Cut", "at": "1|1", "for": "1 bar", "notes": "1|1 C2 1\n1|3 C#2 1"}
    ]}));
    assert!(said.contains("a sample: 2 s, 4 beats long"), "{said}");
    let heard = |agent: &Agent| agent.does("hear", json!({"what": ["chops"], "bars": "1"}));
    let sounds = heard(&fern);
    assert!(sounds.contains("LUFS"), "{sounds}");

    let whole = song(&dawai, &place);
    assert!(has(&whole, "Break"));
    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    assert!(song(&dawai, &place) == whole);
    let fern = Agent::again(&place, &dawai, &fern.name);
    fern.does("look", json!({}));
    // It's read again on the way.
    until("the recording is there", || {
        !heard(&fern).contains("is still loading")
    });
    assert_eq!(heard(&fern), sounds);
    assert!(before == is_now());
}

/// It says which one everywhere an agent looks and to the window, and the same file brought in again is heard where it was.
#[test]
#[ignore = "it starts dawai twice"]
fn a_missing_recording_is_named_and_comes_back_with_its_file() {
    let place = Place::new();
    fs::create_dir(place.at("Music")).unwrap();
    fs::write(place.at("Music/break.wav"), break_wav()).unwrap();
    let mut other = break_wav();
    let last = other.len() - 4;
    other[last..].copy_from_slice(&0.5f32.to_le_bytes());
    fs::write(place.at("Music/other.wav"), other).unwrap();

    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let bring = |name: &str, file: &str| json!({"add": "sample", "name": name, "file": file});
    fern.does("edit", json!({"steps": [
        bring("Break", "~/Music/break.wav"),
        {"add": "track", "name": "Chops"},
        {"add": "node", "is": "notes", "name": "Kit", "to": "chops", "inside": [
            {"is": "sampler", "set": {"samples": [{"sample": "break"}]}}
        ]},
        {"add": "clip", "to": "chops", "name": "Cut", "at": "1|1", "for": "1 bar", "notes": "1|1 C4 1"}
    ]}));
    let bar = || json!({"what": ["chops"], "bars": "1"});
    let sounds = fern.does("hear", bar());
    assert!(sounds.contains("LUFS"), "{sounds}");
    let spare = fern.does(
        "edit",
        json!({"steps": [bring("Spare", "~/Music/other.wav")]}),
    );
    let gone = number(&fern.does("undo", json!({"change": number(&spare)})));

    // All but the one that was undone.
    let samples = dawai.song().join("samples");
    dawai.stops("TERM");
    let spare = fs::read(place.at("Music/other.wav")).unwrap();
    for file in fs::read_dir(&samples).unwrap() {
        let path = file.unwrap().path();
        if fs::read(&path).unwrap() != spare {
            fs::remove_file(path).unwrap();
        }
    }
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::again(&place, &dawai, &fern.name);
    let missing = "\nThe recording Break can't be heard: it's missing. Ask the person where the file is, and bring it in again: see \"sound file\" in find.\n";
    let look = || fern.does("look", json!({}));
    until("it's known to be missing", || look().contains(missing));
    let sample = fern.does("look", json!({"at": ["break"]}));
    let end = "2 channels. It's missing, so what plays it is silent";
    assert!(sample.contains(end), "{sample}");
    let silent = fern.does("hear", bar());
    for says in [
        "Chops: silent. The recording \"Break\", which its notes play, is missing",
        "\n\nThe recording \"Break\" is missing, so it's silent here.",
    ] {
        assert!(silent.contains(says), "{silent}");
    }
    let (mut window, whole) = opens(&dawai, &place);
    let [one] = &whole["not_loaded"].as_array().unwrap()[..] else {
        panic!("{}", whole["not_loaded"]);
    };
    assert_eq!(one["how"], "missing");

    // Nobody has read this one yet, so its undo has to wait for it.
    let waits = fern.does("undo", json!({"change": gone}));
    let says = " waits for the recording \"Spare\" to load.";
    assert!(waits.lines().next().unwrap().ends_with(says), "{waits}");

    fern.does(
        "edit",
        json!({"steps": [bring("Again", "~/Music/break.wav")]}),
    );
    let again = fern.does("hear", bar());
    let line = |said: &str| {
        said.lines()
            .find(|line| line.starts_with("Chops: "))
            .map(String::from)
    };
    assert!(line(&sounds).is_some(), "{sounds}");
    assert_eq!(line(&again), line(&sounds));
    assert!(!look().contains("can't be heard"));
    loop {
        let next = window.hear().expect("it's still connected");
        if next["is"] == "not_loaded" && next["not_loaded"] == json!([]) {
            break;
        }
    }
}

#[test]
fn every_file_in_the_help_comes_in() {
    let place = Place::new();
    fs::create_dir(place.at("Music")).unwrap();
    fs::write(place.at("Music/break.wav"), break_wav()).unwrap();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let mut tried = 0;
    for page in tools::pages() {
        for example in page.examples() {
            if let Example::Edit(steps) = example
                && steps.iter().any(|step| step.contains("\"file\":"))
            {
                let steps: Value = serde_json::from_str(&format!("[{}]", steps.join(","))).unwrap();
                fern.does("edit", json!({"steps": steps}));
                tried += 1;
            }
        }
    }
    assert!(tried > 0);
}

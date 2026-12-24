//! Sound files from the Mac, in a real dawai with a made-up home folder.
use super::agent::{Agent, song};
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
        !heard(&fern).contains("isn't loaded")
    });
    assert_eq!(heard(&fern), sounds);
    assert!(before == is_now());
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

//! "Turn into a sample" and "Cut into slices" in the window: a person has it done by the code that agents use.
use super::agent::{Agent, person};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};
use std::fs;

/// What was said up to the answer, and the answer.
fn asks(window: &mut Window, what: Value) -> (Vec<Value>, Value) {
    let ask = window.asks(what);
    let mut said = window.until(ask);
    let answer = said.pop().unwrap();
    (said, answer)
}

/// Every record of this kind in the song, as a window that's just opened is sent it.
fn all(dawai: &Dawai, place: &Place, kind: &str) -> Vec<Value> {
    let (_, song) = person(dawai, place);
    let song = song.as_array().unwrap().iter();
    song.filter(|one| one["kind"] == kind).cloned().collect()
}

#[test]
fn a_person_turns_a_track_and_a_box_into_samples() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Line"}));
    fern.does("look", json!({}));
    fern.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
            {"add": "clip", "to": "lead", "name": "Hook", "at": "1|1", "for": "2 bars", "notes": "1|1 C4 1"}
        ]}),
    );
    let id = |kind: &str, name: &str| {
        let found = all(&dawai, &place, kind);
        let found = found.iter().find(|one| one["name"] == name);
        found.unwrap_or_else(|| panic!("there's no {name}"))["id"].clone()
    };
    let (lead, voice) = (id("track", "Lead"), id("node", "Voice"));
    let bars = |of: &Value, first, last| json!({"is": "make_sample", "of": of, "bars": {"first": first, "last": last}});

    let (mut window, _) = person(&dawai, &place);
    let (_, made) = asks(&mut window, bars(&lead, 1, 2));
    assert_eq!(made["is"], "answer", "{made}");
    let (_, dry) = asks(&mut window, bars(&voice, 1, 1));
    assert_eq!(dry["is"], "answer", "{dry}");
    let samples = all(&dawai, &place, "sample");
    let names: Vec<_> = samples.iter().map(|one| &one["name"]).collect();
    assert_eq!(names, ["Lead bars 1-2", "Lead Voice bar 1"]);
    assert_eq!(
        [&samples[0]["id"], &samples[1]["id"]],
        [&made["sample"], &dry["sample"]]
    );

    // Nothing plays there.
    let (_, no) = asks(&mut window, bars(&voice, 9, 9));
    assert_eq!(no["is"], "refused");
    let wrong = no["wrong"].as_str().unwrap();
    assert!(
        wrong.starts_with("Nothing comes out of Lead/Voice in bar 9."),
        "{wrong}"
    );

    // How it should end goes along, and what came of it is said.
    let mut rings = bars(&voice, 1, 1);
    rings["tail"] = "keep".into();
    let (_, long) = asks(&mut window, rings);
    let nothing = json!(["Nothing rang on after the bars"]);
    assert_eq!(long["notes"], nothing, "{long}");
    let undo = json!({"is": "undo", "number": long["number"]});
    asks(&mut window, undo);

    // It's one change, and the person's own.
    let undo = json!({"is": "undo", "number": dry["number"]});
    let (_, undone) = asks(&mut window, undo);
    assert_ne!(undone["is"], "refused", "{undone}");
    let left = all(&dawai, &place, "sample");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["id"], made["sample"]);

    // What an agent changed for later is in it, and the person is told.
    dawai.does(r#"{"do":"play"}"#);
    dawai.does(r#"{"do":"go on","samples":4800}"#);
    let later = json!({"steps": [{"set": {"lead.level": "-6 dB"}}], "when": "bar 9"});
    fern.does("edit", later);
    let (_, early) = asks(&mut window, bars(&lead, 1, 1));
    let unheard = json!(["A change that hasn't been heard yet is in it"]);
    assert_eq!(early["notes"], unheard, "{early}");
}

/// A copy in Clips has the name of what it was copied from. A sample of it is still called by that name, not by an id.
#[test]
fn a_clip_that_shares_its_name_gives_a_sample_that_can_be_told() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Line"}));
    fern.does("look", json!({}));
    fern.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
            {"add": "row", "name": "Chorus"},
            {"add": "row", "name": "Again"},
            {"add": "section", "name": "Chorus", "at": "1|1"},
            {"add": "clip", "to": "lead", "name": "Hook", "row": "Chorus", "loop": "1 bar", "notes": "1|1 C4 1"}
        ]}),
    );
    let (mut window, _) = person(&dawai, &place);
    let rows = all(&dawai, &place, "row");
    let chorus = rows.iter().find(|row| row["name"] == "Chorus").unwrap();
    let again = rows.iter().find(|row| row["name"] == "Again").unwrap();
    let hook = &all(&dawai, &place, "clip")[0];
    // As "Duplicate" asks it.
    let to = json!({"in": hook["in"], "row": again["id"]});
    let steps =
        json!([{"do": "copy_clips", "as": ["?copy0"], "copies": [{"id": hook["id"], "to": to}]}]);
    let (_, copied) = asks(&mut window, json!({"is": "edit", "steps": steps}));
    assert_ne!(copied["is"], "refused", "{copied}");
    let clips = all(&dawai, &place, "clip");
    assert_eq!(clips.len(), 2);
    assert!(clips.iter().all(|clip| clip["name"] == "Hook"), "{clips:?}");
    for of in [&clips[1]["id"], &chorus["id"]] {
        let (_, made) = asks(&mut window, json!({"is": "make_sample", "of": of}));
        assert_eq!(made["is"], "answer", "{made}");
    }
    let samples = all(&dawai, &place, "sample");
    let names: Vec<_> = samples
        .iter()
        .map(|one| one["name"].as_str().unwrap())
        .collect();
    assert_eq!(names[0], "Lead Hook");
    assert!(names[1].starts_with("Chorus"), "{names:?}");
}

#[test]
fn a_person_cuts_a_sample_into_equal_parts() {
    let place = Place::new();
    fs::create_dir(place.at("Music")).unwrap();
    let sound: Vec<[f32; 2]> = (0..48_000)
        .map(|i| [0.5 * (i as f32 * 0.05).sin(); 2])
        .collect();
    let file = sound_files::float_wav(&sound, 48_000).unwrap();
    fs::write(place.at("Music/hum.wav"), file).unwrap();
    let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let fern = Agent::joins(&place, &dawai);
    let bring = json!({"steps": [{"add": "sample", "file": "~/Music/hum.wav", "name": "Hum"}]});
    fern.does("edit", bring);
    let hum = all(&dawai, &place, "sample")[0]["id"].clone();
    let slices = || {
        let entries = all(&dawai, &place, "entry");
        let its = entries.iter().filter(|one| one["in"] == hum);
        let mut at: Vec<_> = its.map(|one| one["set"]["at"].as_i64().unwrap()).collect();
        at.sort_unstable();
        at
    };

    let (mut window, _) = person(&dawai, &place);
    let cut = json!({"is": "cut", "sample": hum, "into": 4});
    let (said, answer) = asks(&mut window, cut.clone());
    assert_eq!(answer["is"], "answer", "{answer}");
    assert_eq!(answer["sample"], hum);
    assert_eq!(slices(), [0, 12_000, 24_000, 36_000]);
    let is_it = |one: &&Value| one["change"]["edit"] == answer["number"];
    let change = said.iter().find(is_it).expect("the window is told of it");

    let (_, no) = asks(&mut window, cut);
    assert_eq!(no["is"], "refused");
    assert_eq!(no["wrong"], "It's cut there already.");

    let undo = json!({"is": "undo", "number": answer["number"]});
    let (_, undone) = asks(&mut window, undo);
    assert_eq!(undone["is"], "change", "{undone}");
    assert_eq!(undone["change"]["who"], change["change"]["who"]);
    assert!(slices().is_empty(), "one undo takes back all of them");
}

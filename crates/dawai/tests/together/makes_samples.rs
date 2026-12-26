//! "Turn into a sample" in the window: a person has bars of a track or a box recorded, by the code that agents use.
use super::agent::{Agent, person};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};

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

    // Rung out, it's longer than its bar, and says so.
    let mut rings = bars(&voice, 1, 1);
    rings["tail"] = "keep".into();
    let (_, long) = asks(&mut window, rings);
    let note = long["notes"][0].as_str().unwrap_or_default();
    assert!(note.starts_with("It rings on for "), "{long}");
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

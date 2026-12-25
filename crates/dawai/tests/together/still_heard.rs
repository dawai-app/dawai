//! One agent removes a track at a later bar, and until then another can still work it by its name (#1220). Judged by the sound.
use super::agent::Agent;
use super::common::{Dawai, Place};
use serde_json::{Value, json};

/// At 300 beats a minute and 48,000 samples a second.
const BAR: u32 = 38_400;

/// The loudest in the second of two bars, once echoes and fades are over.
fn heard(dawai: &mut Dawai) -> f64 {
    let bar = json!({"do": "go on", "samples": BAR}).to_string();
    dawai.does(&bar);
    dawai.does(&bar)["loudest"].as_f64().expect("a number")
}

fn now(what: Value) -> Value {
    json!({"do": [what], "when": "now"})
}

#[test]
fn a_track_that_another_agent_removes_later_can_be_soloed_and_stopped() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let marlow = Agent::joins(&place, &dawai);
    juniper.does("edit", json!({"steps": [
        {"set": {"song.tempo": 300}},
        {"add": "track", "name": "Lead"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "lead", "name": "Hook", "at": "1|1", "loop": "1 bar", "for": "40 bars", "notes": "1|1 C4 4"}
    ]}));
    dawai.does(r#"{"do":"play"}"#);
    heard(&mut dawai);
    let removes = json!({"steps": [{"remove": "lead"}], "when": "bar 30"});
    juniper.does("edit", removes);

    // Only it is heard then, so all that sounds is its own.
    let said = marlow.does("cue", now(json!({"solo": "lead"})));
    println!("=== {said}");
    assert!(said.contains("Soloed now: Lead by"), "{said}");
    let alone = heard(&mut dawai);
    println!("=== soloed: {alone}");
    assert!(alone > 0.01, "{alone}");
    let said = marlow.does("cue", now(json!({"stop": "lead"})));
    println!("=== {said}");
    assert!(said.contains("stop Lead"), "{said}");
    let stopped = heard(&mut dawai);
    println!("=== stopped: {stopped}");
    assert!(stopped < 0.0001, "{stopped}");
    let said = marlow.does("cue", now(json!({"back": "lead"})));
    println!("=== {said}");
    let back = heard(&mut dawai);
    println!("=== back: {back}");
    assert!(back > 0.01, "{back}");
}

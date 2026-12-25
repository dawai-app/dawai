//! A throwaway try of #1159 and #1160.
mod common;
use common::{Dawai, Place};
use serde_json::json;
#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::Agent;

fn say(who: &Agent, tool: &str, what: serde_json::Value) {
    println!("=== {} {what} -> {}", who.name, who.told(tool, what.clone()).replace('\n', " / "));
}

fn quiet(two: &Agent) {
    two.told("look", json!({}));
    for track in ["Kick", "Drums", "Bass", "Chord", "Echo", "Metal", "Pad"] { two.told("edit", json!({"steps": [{"set": {format!("{track}.mute"): "on"}}]})); }
    two.told("look", json!({}));
}

/// Half a bar at a time, in small steps so that players can answer.
fn plays(dawai: &mut Dawai, halves: std::ops::Range<i64>) {
    let at = |half: i64| half * 320_000 / 7;
    for half in halves {
        let (mut played, end, mut loudest) = (at(half), at(half + 1), 0.0f64);
        while played < end {
            let next = (played + 4_800).min(end);
            let said = dawai.does(&format!("{{\"do\":\"go on\",\"samples\":{}}}", next - played));
            loudest = loudest.max(said["loudest"].as_f64().unwrap());
            played = next;
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        println!("=== bar {}.{}: {loudest:.3}", half / 2 + 1, if half % 2 == 0 { "0" } else { "5" });
    }
}

#[test]
fn a_launch() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let one = Agent::joins(&place, &dawai);
    let two = Agent::joins(&place, &dawai);
    say(&one, "edit", json!({"steps": [
        {"add": "track", "name": "Try"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "Try", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "Try", "name": "Answer", "row": "Main", "loop": "1 bar", "notes": "1|1 C3 4 v100"}]}));
    quiet(&two);
    dawai.does(r#"{"do":"play"}"#);
    plays(&mut dawai, 0..1);
    one.told("look", json!({}));
    say(&one, "cue", json!({"do": [{"launch": "Try/Answer"}], "when": "bar 3"}));
    two.told("look", json!({}));
    say(&two, "edit", json!({"when": "bar 3", "steps": [{"remove": "Try/Answer"}]}));
    say(&two, "undo", json!({"when": "bar 8"}));
    plays(&mut dawai, 1..16);
}

#[test]
fn a_player() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let one = Agent::joins(&place, &dawai);
    let two = Agent::joins(&place, &dawai);
    say(&one, "edit", json!({"steps": [
        {"add": "track", "name": "Try"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "Try", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "Try", "name": "Drone", "at": "1|1", "loop": "1 bar", "for": "8 bars", "notes": "1|1 C3 4 v100"},
        {"add": "track", "name": "Other"},
        {"add": "node", "is": "notes", "name": "Low", "to": "Other", "inside": [{"is": "saw"}]},
        {"set": {"Other.mute": "on"}},
        {"add": "clip", "to": "Other", "name": "Line", "at": "3|1", "loop": "2 bars", "for": "2 bars", "notes": "1|1 C3 1 v100"},
        {"add": "player", "name": "fades", "to": "Other/Line", "code": "function loop({notes}) { return {notes, set: {\"Try.level\": [{at: 0, value: 0, then: 'line'}, {at: 8, value: -40}]}} }"}]}));
    quiet(&two);
    one.told("look", json!({}));
    say(&one, "cue", json!({"do": [{"start": "fades"}, {"loop": "bars 2-3"}]}));
    dawai.does(r#"{"do":"play"}"#);
    for eighth in 0..48i64 {
        let at = |n: i64| n * 80_000 / 7;
        let (mut played, end, mut loudest) = (at(eighth), at(eighth + 1), 0.0f64);
        while played < end {
            let next = (played + 2_400).min(end);
            let said = dawai.does(&format!("{{\"do\":\"go on\",\"samples\":{}}}", next - played));
            loudest = loudest.max(said["loudest"].as_f64().unwrap());
            played = next;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        println!("=== played bar {} part {}: {loudest:.4}", eighth / 8 + 1, eighth % 8 + 1);
    }
}

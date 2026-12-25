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
fn a_persons_window() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let one = Agent::joins(&place, &dawai);
    let two = Agent::joins(&place, &dawai);
    say(&one, "edit", json!({"steps": [
        {"add": "track", "name": "Try"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "Try", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "Try", "name": "Drone", "at": "1|1", "loop": "1 bar", "for": "12 bars", "notes": "1|1 C3 4 v100"}]}));
    quiet(&two);
    let said = one.told("look", json!({"at": ["Try"]}));
    let at = said.find("(t").unwrap() + 1;
    let track = said[at..].split(')').next().unwrap().to_string();
    dawai.does(r#"{"do":"play"}"#);
    plays(&mut dawai, 0..2);
    two.told("look", json!({}));
    say(&two, "edit", json!({"when": "bar 20", "steps": [{"remove": "Try"}]}));
    plays(&mut dawai, 2..4);
    let mut window = window::Window::at(dawai.window, None).unwrap();
    window.greet(&common::window_secret(&place.at("data")), None);
    let mut half = 4;
    for ask in [
        json!({"is": "stop", "track": track, "when": "now"}),
        json!({"is": "back", "track": track, "when": "now"}),
        json!({"is": "stop", "all": true, "when": "now"}),
    ] {
        let number = window.asks(ask.clone());
        let all = window.until(number);
        let end = all.iter().filter(|one| one["is"] == "answer" || one["is"] == "refused");
        println!("=== the window asks {ask} -> {}", end.map(|one| one.to_string()).collect::<String>());
        plays(&mut dawai, half..half + 2);
        half += 2;
    }
}

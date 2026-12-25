//! A throwaway try of #853.
mod common;
use common::{Dawai, Place};
use serde_json::json;
#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::Agent;

#[test]
fn a_clip_cut_twice() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let one = Agent::joins(&place, &dawai);
    let two = Agent::joins(&place, &dawai);
    let say = |who: &Agent, what: serde_json::Value| {
        println!("{} {what}\n   -> {}", who.name, who.told("edit", what.clone()).replace('\n', "\n      "));
    };
    say(&one, json!({"steps": [
        {"add": "track", "name": "Try"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "Try", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "Try", "name": "Line", "at": "1|1", "loop": "1 bar", "for": "16 bars", "notes": "1|1 C3 .5 v100"}]}));
    say(&two, json!({"steps": []}));
    two.told("look", json!({}));
    for track in ["Kick", "Drums", "Bass", "Chord", "Echo", "Metal", "Pad"] { say(&two, json!({"steps": [{"set": {format!("{track}.mute"): "on"}}]})); }
    two.told("look", json!({}));
    dawai.does(r#"{"do":"play"}"#);
    // 120 beats a minute: a bar is 96,000 samples.
    dawai.does(r#"{"do":"go on","samples":10000}"#);
    say(&one, json!({"when": "bar 9", "steps": [{"notes": "Try/Line", "also": "1|3 C3 1 v127"}]}));
    two.told("look", json!({}));
    say(&two, json!({"when": "bar 3", "steps": [{"clear": ["Try"], "bars": "4"}]}));
    say(&two, json!({"when": "bar 3", "steps": [{"clear": ["Try"], "bars": "6"}]}));
    two.told("look", json!({}));
    
    say(&two, json!({"when": "bar 3", "steps": [{"remove": "Try@5"}]}));
    let line = |samples: i64| format!("{{\"do\":\"go on\",\"samples\":{samples}}}");
    let at = |bar: i64| (bar - 1) * 640_000 / 7;
    let mut played = 10_000;
    for bar in 1..=11 {
        if bar == 7 {
            let said = two.told("look", json!({}));
            for l in said.lines().filter(|l| l.starts_with("#20") || l.contains("Clips: Line")) { println!("in bar 7: {l}"); }
        }
        let loudest = dawai.does(&line(at(bar + 1) - played))["loudest"].clone();
        played = at(bar + 1);
        println!("bar {bar}: {loudest}");
    }
}

#[test]
fn a_first_part_removed() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let one = Agent::joins(&place, &dawai);
    let two = Agent::joins(&place, &dawai);
    let say = |who: &Agent, what: serde_json::Value| {
        println!("{} {what}\n   -> {}", who.name, who.told("edit", what.clone()).replace('\n', "\n      "));
    };
    say(&one, json!({"steps": [
        {"add": "track", "name": "Try"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "Try", "inside": [{"is": "saw"}]},
        {"add": "clip", "to": "Try", "name": "Line", "at": "1|1", "loop": "1 bar", "for": "16 bars", "notes": "1|1 C3 .5 v100"}]}));
    say(&two, json!({"steps": []}));
    two.told("look", json!({}));
    for track in ["Kick", "Drums", "Bass", "Chord", "Echo", "Metal", "Pad"] { say(&two, json!({"steps": [{"set": {format!("{track}.mute"): "on"}}]})); }
    two.told("look", json!({}));
    dawai.does(r#"{"do":"play"}"#);
    // 120 beats a minute: a bar is 96,000 samples.
    dawai.does(r#"{"do":"go on","samples":10000}"#);
    say(&one, json!({"when": "bar 9", "steps": [{"notes": "Try/Line", "also": "1|3 C3 1 v127"}]}));
    two.told("look", json!({}));
    say(&two, json!({"when": "bar 3", "steps": [{"clear": ["Try"], "bars": "4"}]}));
    two.told("look", json!({}));
    
    say(&two, json!({"when": "bar 3", "steps": [{"remove": "Try@1"}]}));
    let line = |samples: i64| format!("{{\"do\":\"go on\",\"samples\":{samples}}}");
    let at = |bar: i64| (bar - 1) * 640_000 / 7;
    let mut played = 10_000;
    for bar in 1..=11 {
        if bar == 7 {
            let said = two.told("look", json!({}));
            for l in said.lines().filter(|l| l.starts_with("#20") || l.contains("Clips: Line")) { println!("in bar 7: {l}"); }
        }
        let loudest = dawai.does(&line(at(bar + 1) - played))["loudest"].clone();
        played = at(bar + 1);
        println!("bar  {bar}: {loudest}");
    }
}

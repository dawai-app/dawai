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
        {"add": "clip", "to": "Try", "name": "Line", "at": "1|1", "loop": "1 bar", "for": "16 bars", "notes": "1|1 C3 .25 v1"}]}));
    println!("{}", two.told("look", json!({})));
    dawai.does(r#"{"do":"play"}"#);
    // 120 beats a minute: a bar is 96,000 samples.
    dawai.does(r#"{"do":"go on","samples":10000}"#);
    say(&one, json!({"when": "bar 9", "steps": [{"notes": "Try/Line", "also": "1|3 C3 1 v127"}]}));
    two.told("look", json!({}));
    say(&two, json!({"when": "bar 3", "steps": [{"clear": ["Try"], "bars": "4"}]}));
    say(&two, json!({"when": "bar 3", "steps": [{"clear": ["Try"], "bars": "6"}]}));
    println!("{}", two.told("look", json!({})));
    println!("{}", two.told("look", json!({"at": "Try"})));
    say(&two, json!({"when": "bar 3", "steps": [{"remove": "Try@5"}]}));
    dawai.does(r#"{"do":"go on","samples":86000}"#);
    for bar in 2..=11 {
        if bar == 5 { println!("in bar 5: {}", two.told("look", json!({}))); }
        let mut loudest = vec![];
        for _ in 0..4 { loudest.push(dawai.does(r#"{"do":"go on","samples":24000}"#)["loudest"].clone()); }
        println!("bar {bar}, each beat: {loudest:?}");
    }
}

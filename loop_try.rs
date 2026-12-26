//! A throwaway try of #1162.
mod common;
use common::{Dawai, Place};
use serde_json::json;
#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::Agent;

#[test]
fn a_loop_whose_bars_moved() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let one = Agent::joins(&place, &dawai);
    let say = |tool: &str, what: serde_json::Value| {
        println!("{tool} {what}\n   -> {}", one.told(tool, what.clone()).replace('\n', "\n      "));
    };
    one.told("look", json!({}));
    dawai.does(r#"{"do":"play"}"#);
    let line = |samples: i64| format!("{{\"do\":\"go on\",\"samples\":{samples}}}");
    let beat = 640_000 / 7 * 2 / 7;
    dawai.does(&line(1_000));
    say("cue", json!({"when": "now", "do": [{"play": "5|1"}]}));
    say("cue", json!({"when": "now", "do": [{"loop": "bars 5-5"}]}));
    dawai.does(&line(1_000));
    say("edit", json!({"when": "now", "steps": [{"set": {"song.signature": "16/4"}}]}));
    // Six beats on: past bar 5 of 4/4, inside bar 2 of 16/4.
    println!("{}", dawai.does(&line(beat * 6)));
    say("cue", json!({"when": "bar 40", "do": [{"loop": "bars 20-21"}]}));
    say("edit", json!({"when": "now", "steps": [{"set": {"song.signature": "4/4"}}]}));
    for half in 1..=8 {
        let said = one.told("look", json!({}));
        let is = |l: &&str| ["Playing", "laying", "Looping", "loop", "Waiting", "waiting"].iter().any(|w| l.contains(w));
        for l in said.lines().filter(is).take(5) { println!("after {} half bars: {l}", half - 1); }
        println!("   {}", dawai.does(&line(beat * 2)));
    }
}

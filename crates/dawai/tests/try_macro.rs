//! A try, for a throwaway branch.
mod common;
#[allow(unused_imports)]
use common::{Dawai, Place, both};
use nodes as _;
use serde_json::{Value, json};
#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;
#[path = "common/agent.rs"]
mod agent;
use agent::Agent;

fn goes(dawai: &mut Dawai, agent: &Agent, what: &str, samples: u32) {
    let went = dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
    let said = agent.does("look", json!({}));
    let tempo: Vec<_> = said
        .lines()
        .filter(|l| l.to_lowercase().contains("tempo"))
        .collect();
    println!("{what}: {went}\n    look: {tempo:#?}");
}

#[test]
fn tries_it() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--first-song", "--songs", "songs"]);
    let agent = Agent::joins(&place, &dawai);
    let (mut window, _) = agent::person(&dawai, &place);
    let asks = |window: &mut Window, what: Value| -> Value {
        let ask = window.asks(what.clone());
        let all = window.until(ask);
        for m in &all {
            if ["tempo_taken", "refused", "change"].contains(&m["is"].as_str().unwrap_or("")) {
                println!("  {what} -> {m}");
            }
        }
        all.last().unwrap().clone()
    };
    println!("{}", agent.does("edit", json!({"steps": [{"add": "macro", "name": "Energy"}, {"connect": "energy", "to": "song.tempo", "by": "-30 bpm"}, {"add": "node", "is": "lfo", "name": "Slow", "to": "bass"}]})));
    println!(
        "{}",
        agent.refused(
            "edit",
            json!({"steps": [{"connect": "bass/slow", "to": "song.tempo", "by": "-30 bpm"}]})
        )
    );
    println!("{}", agent.does("look", json!({"at": ["macros"]})));
    println!("{}", agent.does("find", json!({"for": "macro tempo"})));
    let (_, whole) = agent::person(&dawai, &place);
    let id = whole
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["is"] == "macro")
        .expect("a macro")["id"]
        .as_str()
        .unwrap()
        .to_string();
    asks(&mut window, json!({"is": "play"}));
    goes(&mut dawai, &agent, "at the song's own", 48_000);
    for x in [10, 20, 50] {
        asks(
            &mut window,
            json!({"is": "turn", "set": id, "field": "set.value", "group": "t1", "now": x}),
        );
        goes(&mut dawai, &agent, "a bit later", 4_800);
    }
    asks(
        &mut window,
        json!({"is": "let_go", "set": id, "field": "set.value", "group": "t1", "now": 50}),
    );
    goes(&mut dawai, &agent, "half up", 48_000);
    let cued = agent.does(
        "cue",
        json!({"do": [{"ramp": "energy", "to": "100 %", "over": "1 bar"}], "when": "bar"}),
    );
    println!("cue: {cued}");
    for _ in 0..5 {
        goes(&mut dawai, &agent, "the agent's ramp", 48_000);
    }
    asks(
        &mut window,
        json!({"is": "turn", "set": id, "field": "set.value", "group": "t2", "now": 0}),
    );
    goes(&mut dawai, &agent, "back at 0", 9_600);
    println!(
        "{}",
        agent.does(
            "edit",
            json!({"steps": [{"disconnect": "energy", "from": "song.tempo"}]})
        )
    );
    dawai.stops("TERM");
}

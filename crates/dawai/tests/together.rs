//! Several agents and a person work on one song, each connected to a real dawai as they would be. The jobs that go all
//! the way through are here, in one test program, because each program takes long to link.

mod common;

use common::{Dawai, Place};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};

#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::{Agent, number, person, song};

fn level(db: &str) -> Value {
    json!({"steps": [{"set": {"bass.level": db}}]})
}

fn has(song: &Value, name: &str) -> bool {
    let all = song.as_array().expect("records");
    all.iter().any(|record| record["name"] == name)
}

#[test]
fn two_agents_each_take_back_their_own() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let marlow = Agent::joins(&place, &dawai);
    assert_ne!(juniper.name, marlow.name);
    let new = song(&dawai, &place);

    juniper.does("edit", level("-9 dB"));
    let softer = song(&dawai, &place);
    assert_ne!(softer, new);
    marlow.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
            {"add": "clip", "to": "lead", "name": "Hook", "at": "1|1", "loop": "1 bar", "for": "2 bars", "notes": "1|1 C4 1"}
        ]}),
    );
    let both = song(&dawai, &place);
    assert!(has(&both, "Lead") && has(&both, "Hook"));
    assert!(
        juniper
            .does("look", json!({"at": ["bass.level"]}))
            .contains("-9 dB")
    );

    // The older one is undone, and the newer one stays.
    juniper.does("undo", json!({}));
    let only_marlows = song(&dawai, &place);
    assert!(has(&only_marlows, "Lead") && has(&only_marlows, "Hook"));
    assert_ne!(only_marlows, both);
    let bass = marlow.does("look", json!({"at": ["bass.level"]}));
    assert!(!bass.contains("-9 dB"), "{bass}");
    marlow.does("undo", json!({}));
    assert!(song(&dawai, &place) == new, "something stayed behind");
}

#[test]
fn an_agent_cant_undo_past_the_person_until_they_do() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let new = song(&dawai, &place);
    juniper.does("edit", level("-9 dB"));
    let (mut window, softer) = person(&dawai, &place);

    // The person takes hold of the same knob: the one record that isn't as it was.
    let changed = |one: &&Value| !new.as_array().expect("records").contains(one);
    let all = softer.as_array().expect("records");
    let node = &all.iter().find(changed).expect("it changed")["id"];
    let steps = json!([{"set": node, "field": "set.level", "now": -3}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let answer = window.until(ask).pop().expect("an answer");
    let theirs = answer["change"]["edit"].clone();
    assert!(theirs.is_number(), "{answer}");

    let why = juniper.refused("undo", json!({}));
    assert!(why.contains(&format!("#{theirs} the person: ")), "{why}");
    let ask = window.asks(json!({"is": "undo", "number": theirs}));
    window.until(ask);
    assert!(
        song(&dawai, &place) == softer,
        "the person's undo left something"
    );
    juniper.does("undo", json!({}));
    assert!(song(&dawai, &place) == new, "something stayed behind");
}

#[test]
fn an_edit_while_it_plays_lands_on_the_next_bar() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    dawai.does(r#"{"do":"play"}"#);
    let mut goes_on = |samples: u32| {
        let line = json!({"do": "go on", "samples": samples});
        dawai.does(&line.to_string())["landed"].clone()
    };
    goes_on(1_000);
    let edit = number(&juniper.does("edit", level("-9 dB")));
    // Song 1 has 91 beats a minute, so its second bar begins after 126,593 samples.
    assert_eq!(goes_on(125_000), json!([]));
    assert_eq!(goes_on(1_000), json!([edit]));
}

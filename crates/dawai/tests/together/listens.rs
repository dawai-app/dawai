//! An agent changes what a compressor listens to for a later bar, and a person picks the same in a window first (#1711).
use super::agent::{Agent, number, person};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};

/// At 120 beats a minute and 48,000 samples a second.
const BAR: u32 = 96_000;

/// A track with one long note, its sound at `level`.
fn held(name: &str, level: &str) -> [Value; 3] {
    let clip = json!({"add": "clip", "to": name, "name": name, "at": "1|1", "loop": "16 bars", "for": "16 bars",
        "notes": "1|1 C3 64 v110"});
    let saw = json!({"is": "saw", "set": {"level": level}});
    [
        json!({"add": "track", "name": name}),
        json!({"add": "node", "is": "notes", "name": "Voice", "to": name, "inside": [saw]}),
        clip,
    ]
}

/// `Loud` and `Faint` can't be heard, but the compressor on the pad hears them before their tracks' level. With `Loud` it
/// turns the pad far down.
fn song(agent: &Agent) {
    let tempo = json!({"set": {"song.tempo": 120}});
    let mut steps = vec![tempo, json!({"remove": "bass"}), json!({"remove": "tune"})];
    for (name, level) in [("Pad", "-6 dB"), ("Loud", "-6 dB"), ("Faint", "-60 dB")] {
        steps.extend(held(name, level));
    }
    steps.extend([
        json!({"set": {"loud.level": "-60 dB", "faint.level": "-60 dB"}}),
        json!({"add": "node", "is": "compressor", "to": "pad", "set": {"threshold": "-40 dB", "ratio": "20:1"}}),
        json!({"connect": "faint", "to": "pad/compressor.trigger"}),
    ]);
    agent.does("edit", json!({"steps": steps}));
}

fn does(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    let answer = window.until(ask).pop().expect("an answer");
    assert_ne!(answer["is"], "refused", "{answer}");
    answer
}

/// The loudest in the second half of the next bar, once the slides are over.
fn loudest(dawai: &mut Dawai) -> f64 {
    let half = json!({"do": "go on", "samples": BAR / 2}).to_string();
    dawai.does(&half);
    dawai.does(&half)["loudest"].as_f64().expect("a number")
}

#[test]
fn a_person_who_picks_the_source_that_waits_hears_only_that_and_undo_gives_back_what_was() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let agent = Agent::joins(&place, &dawai);
    song(&agent);
    dawai.does(r#"{"do":"play"}"#);
    let free = loudest(&mut dawai);
    let steps = json!([
        {"disconnect": "faint", "from": "pad/compressor.trigger"},
        {"connect": "loud", "to": "pad/compressor.trigger"},
        {"set": {"pad.level": "+3 dB"}},
    ]);
    let edit = json!({"steps": steps, "when": "bar 7"});
    let waits = number(&agent.does("edit", edit));
    let is_free = |now: f64| (now / free - 1.0).abs() < 0.05;
    let still = loudest(&mut dawai);
    assert!(is_free(still), "{still} after {free}");

    // What the window sends when that source is picked.
    let (mut window, all) = person(&dawai, &place);
    let mut all = all.as_array().expect("records").iter();
    let is_loud = |one: &&Value| one["kind"] == "track" && one["name"] == "Loud";
    let loud = all.clone().find(is_loud).expect("it's there")["id"].clone();
    let cable = all.find(|one| one["into"] == "trigger").expect("one");
    assert_eq!((&cable["from"], &cable["tap"]), (&loud, &json!("raw")));
    let cable = &cable["id"];
    let steps = json!([{"set": cable, "field": "from", "now": loud}, {"set": cable, "field": "tap", "now": "raw"}]);
    let picked = does(&mut window, json!({"is": "edit", "steps": steps}));
    let picked = picked["change"]["edit"].clone();
    let ducked = loudest(&mut dawai);
    println!("free {free}, ducked {ducked}, #{waits} waits, #{picked} picked");
    assert!(ducked < free * 0.5, "{ducked} after {free}");
    let told = agent.does("look", json!({"at": ["loud"]}));
    println!("{told}");

    does(&mut window, json!({"is": "undo", "number": picked}));
    let again = loudest(&mut dawai);
    assert!(is_free(again), "{again} after {free}");
    let told = agent.does("look", json!({"at": ["loud"]}));
    println!("{told}");
    // Bars 5 and 6 go by, and then all of the agent's edit is heard.
    loudest(&mut dawai);
    loudest(&mut dawai);
    let louder = 10f64.powf(3.0 / 20.0);
    let landed = loudest(&mut dawai);
    println!("again {again}, landed {landed}");
    assert!(
        (landed / (ducked * louder) - 1.0).abs() < 0.05,
        "{landed} after {ducked}"
    );
    dawai.stops("TERM");
}

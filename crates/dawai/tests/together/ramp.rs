//! A 16-bar ramp, and a person who takes the knob halfway (#49). Once with a knob that has no automation, and once with one
//! that has some, because each comes back in its own way.
use super::agent::{Agent, person, song};
use super::common::{Dawai, Place};
use serde_json::{Value, json};
use std::thread;

/// At 300 beats a minute and 48,000 samples a second.
const BAR: u32 = 38_400;

fn goes_on(dawai: &mut Dawai, samples: u32) {
    dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
}

fn a_ramp(knob: &str) -> Value {
    json!({"do": [{"ramp": knob, "to": "90 %", "over": "16 bars"}]})
}

fn at(agent: &Agent, knob: &str) -> String {
    agent.does("look", json!({"at": [knob]}))
}

#[test]
fn a_hand_takes_a_ramping_knob_that_has_no_automation() {
    a_hand_takes("Energy", false);
}

#[test]
fn a_hand_takes_a_ramping_knob_that_has_automation() {
    a_hand_takes("Air", true);
}

fn a_hand_takes(knob: &str, is_automated: bool) {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let marlow = Agent::joins(&place, &dawai);
    let mut steps = vec![
        json!({"set": {"song.tempo": 300}}),
        json!({"add": "node", "is": "macro", "name": knob, "to": "song", "set": {"value": "40 %"}}),
    ];
    if is_automated {
        steps.push(json!({"curve": knob, "are": "1|1 20 %"}));
    }
    juniper.does("edit", json!({"steps": steps}));
    let (mut window, new) = person(&dawai, &place);
    let all = new.as_array().expect("records");
    let id = all
        .iter()
        .find(|one| one["name"] == knob)
        .expect("it's there")["id"]
        .clone();

    dawai.does(r#"{"do":"play"}"#);
    goes_on(&mut dawai, 1_000);
    println!("{}", juniper.does("cue", a_ramp(knob)));
    // It begins at bar 2, so eight and a half bars on it's halfway, in bar 10.
    goes_on(&mut dawai, 9 * BAR);
    let moving = at(&juniper, knob);
    println!("{moving}");
    assert!(moving.contains("on a ramp"), "{moving}");
    assert!(
        song(&dawai, &place) == new,
        "a ramp doesn't change the song"
    );

    let waits = {
        let (juniper, knob) = (juniper.clone(), knob.to_string());
        thread::spawn(move || juniper.told("look", json!({"wait": 50, "at": [knob]})))
    };
    let hand =
        |is: &str| json!({"is": is, "set": id, "field": "set.value", "group": "drag 1", "now": 57});
    let ask = window.asks(hand("turn"));
    window.until(ask);
    let name = knob.to_lowercase();
    for refused in [
        a_ramp(knob),
        json!({"do": [{"back": name}]}),
        json!({"do": [{"automation_on": name}]}),
    ] {
        let why = marlow.refused("cue", refused);
        println!("{why}");
    }
    let ask = window.asks(hand("let_go"));
    let answer = window.until(ask).pop().expect("an answer");
    let theirs = answer["change"]["number"].clone();
    println!("{answer}");
    let told = waits.join().expect("it's answered");
    println!("{told}");

    // It stays where they left it, also once the sixteen bars are over.
    let left = song(&dawai, &place);
    assert!(left != new, "the turn is an edit of theirs");
    goes_on(&mut dawai, 12 * BAR);
    let stays = at(&juniper, knob);
    println!("{stays}");
    assert!(stays.contains("57 %"), "{stays}");
    assert!(song(&dawai, &place) == left, "something changed by itself");

    let back = json!({"do": [{"back": name}]});
    let on = json!({"do": [{"automation_on": name}]});
    let (right, wrong) = match is_automated {
        true => (on.clone(), back.clone()),
        false => (back.clone(), on.clone()),
    };
    println!("{}", juniper.refused("cue", wrong));
    println!("{}", juniper.told("cue", right));
    goes_on(&mut dawai, BAR);
    let after = at(&juniper, knob);
    println!("{after}");

    // A new ramp starts from there, and `back` gives back what nobody took over.
    println!("{}", juniper.does("cue", a_ramp(knob)));
    goes_on(&mut dawai, 9 * BAR);
    println!("{}", at(&juniper, knob));
    println!(
        "{}",
        juniper.told("cue", if is_automated { on } else { back })
    );
    goes_on(&mut dawai, BAR);
    println!("{}", at(&juniper, knob));

    let ask = window.asks(json!({"is": "undo", "number": theirs}));
    window.until(ask);
    assert!(
        song(&dawai, &place) == new,
        "the person's undo left something"
    );
}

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
    let name = knob.to_lowercase();
    let mut steps = vec![
        json!({"set": {"song.tempo": 300}}),
        // The clips last for two bars, and after its end a song stops by itself.
        json!({"set": {"song.end": "200|1"}}),
        json!({"add": "macro", "name": knob}),
        json!({"set": {name.as_str(): "40 %"}}),
    ];
    if is_automated {
        steps.push(json!({"curve": name, "are": "1|1 20 %"}));
    }
    juniper.does("edit", json!({"steps": steps}));
    let (mut window, new) = person(&dawai, &place);
    let all = new.as_array().expect("records");
    let knobs = all.iter().find(|one| one["name"] == knob);
    let id = knobs.expect("it's there")["id"].clone();

    dawai.does(r#"{"do":"play"}"#);
    goes_on(&mut dawai, 1_000);
    juniper.does("cue", a_ramp(&name));
    // It begins at bar 2, so eight and a half bars on it's halfway, in bar 10. A curve at 20 % is where the second knob
    // is, and the value in the song is where the first one is.
    goes_on(&mut dawai, 9 * BAR);
    let halfway = if is_automated { "55.2 %" } else { "65.1 %" };
    let moving = at(&juniper, &name);
    says(&moving, &format!("{halfway} now"));
    says(&moving, "is taking it to 90 %, since bar 2");
    assert!(
        song(&dawai, &place) == new,
        "a ramp doesn't change the song"
    );

    let waits = {
        let (juniper, name) = (juniper.clone(), name.clone());
        thread::spawn(move || juniper.told("look", json!({"wait": 50, "at": [name]})))
    };
    let hand = |is: &str, now: u32| json!({"is": is, "group": "drag 1", "all": [{"set": id, "field": "set.value", "now": now}]});
    let ask = window.asks(hand("turn", 57));
    window.until(ask);
    // The hand has it at once, and while it does nobody else moves it.
    says(
        &at(&marlow, &name),
        "57 % now [the person has a hand on it, since bar 10;",
    );
    // All three are refused. The word that isn't this knob's way back says so instead, as it would at any time.
    let (back, on) = (
        json!({"do": [{"back": name}]}),
        json!({"do": [{"automation_on": name}]}),
    );
    let (right, wrong) = match is_automated {
        true => (on.clone(), back.clone()),
        false => (back.clone(), on.clone()),
    };
    for act in [a_ramp(&name), right.clone()] {
        says(&marlow.refused("cue", act), "the person has a hand on");
    }
    marlow.refused("cue", wrong.clone());
    // They go on turning it for three bars. What counts is the bar they took it at (#1203).
    // Marlow asks, because Juniper's next reply is the one that tells of the ramp, and that's the waiting one.
    goes_on(&mut dawai, 3 * BAR);
    let ask = window.asks(hand("turn", 61));
    window.until(ask);
    says(
        &at(&marlow, &name),
        "61 % now [the person has a hand on it, since bar 10;",
    );
    let ask = window.asks(hand("let_go", 57));
    let answer = window.until(ask).pop().expect("an answer");
    let theirs = answer["change"]["edit"].clone();
    assert!(theirs.is_number(), "{answer}");
    // Who, and how far the ramp had got.
    let told = waits.join().expect("it's answered");
    says(
        &told,
        &format!("has ended at {halfway}, on its way to 90 %: the person took hold of it"),
    );

    says(
        &at(&juniper, &name),
        "57 % now [the person moved it by hand at bar 10;",
    );

    // It stays where they left it, also once the sixteen bars are over.
    let left = song(&dawai, &place);
    assert!(left != new, "the turn is an edit of theirs");
    goes_on(&mut dawai, 12 * BAR);
    says(
        &at(&juniper, &name),
        "57 % now [the person moved it by hand at bar 10",
    );
    assert!(song(&dawai, &place) == left, "something changed by itself");

    let goes = |dawai: &mut Dawai, act: &Value| {
        let said = juniper.does("cue", act.clone());
        goes_on(dawai, BAR);
        said
    };
    let why = juniper.refused("cue", wrong);
    if is_automated {
        says(&why, r#"Turn it back on with {"automation_on": "air"}"#);
        says(&goes(&mut dawai, &right), "re-enable the automation of Air");
        says(&at(&juniper, "air.value"), "these points are heard instead");
    } else {
        says(&why, r#"use {"back": "energy"}"#);
        // Their value is the song's, so there's nothing for `back` to change.
        let said = goes(&mut dawai, &right);
        says(&said, "give Energy back to the song.");
        assert!(
            !said.contains('%'),
            "it names no value it gave back: {said}"
        );
        says(&at(&juniper, &name), "57 %, moves nothing");
        assert!(song(&dawai, &place) == left, "`back` changed the song");
    }

    // A new ramp starts from where it is: where the person left it, or back on its curve at 20 %.
    juniper.does("cue", a_ramp(&name));
    goes_on(&mut dawai, 9 * BAR);
    let halfway = if is_automated { "55.2 %" } else { "73.6 %" };
    says(&at(&juniper, &name), &format!("{halfway} now"));
    // Nobody took this one over, and it goes back.
    goes(&mut dawai, &right);
    let back_at = if is_automated {
        "[automated in the song]"
    } else {
        "57 %, moves nothing"
    };
    says(&at(&juniper, &name), back_at);

    let ask = window.asks(json!({"is": "undo", "number": theirs}));
    window.until(ask);
    assert!(
        song(&dawai, &place) == new,
        "the person's undo left something"
    );
}

fn says(said: &str, so: &str) {
    assert!(said.contains(so), "{so:?} isn't in:\n{said}");
}

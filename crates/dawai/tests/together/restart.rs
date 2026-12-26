//! Two agents and a person change one song, dawai is closed or killed, and after it's opened again each of them takes back
//! their own, to the start (#32).
use super::agent::{Agent, person, song};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};

const SONGS: [&str; 2] = ["--songs", "songs"];

fn opened(place: &Place) -> Dawai {
    Dawai::keeps(place, "data", &SONGS)
}

/// The window's edit or undo, which has to be done. Gives the number of the change.
fn asks(window: &mut Window, ask: Value) -> u64 {
    let ask = window.asks(ask);
    let answer = window.until(ask).pop().expect("an answer");
    let number = answer["change"]["edit"].as_u64();
    number.unwrap_or_else(|| panic!("{answer}"))
}

/// Who did what, and what the song was at the start.
struct Done {
    agents: [String; 2],
    theirs: [u64; 2],
    start: Value,
}

/// Each of them changes the song twice, taking turns.
fn changes(place: &Place, dawai: &Dawai) -> Done {
    let setting_up = Agent::joins(place, dawai);
    let track = |name: &str| {
        [
            json!({"add": "track", "name": name}),
            json!({"add": "node", "is": "notes", "to": name, "inside": [{"is": "saw"}]}),
        ]
    };
    let steps = [track("One"), track("Two"), track("Three")].concat();
    setting_up.does("edit", json!({"steps": steps}));
    // They join after it, so they've seen the tracks.
    let juniper = Agent::joins(place, dawai);
    let marlow = Agent::joins(place, dawai);
    let start = song(dawai, place);
    let records = start.as_array().expect("records");
    let three = records.iter().find(|one| one["name"] == "Three");
    let three = three.expect("it's there")["id"].clone();
    let (mut window, _) = person(dawai, place);
    let set = |agent: &Agent, what: &str, to: Value| {
        agent.does("edit", json!({"steps": [{"set": {what: to}}]}));
    };
    let mut rename = |name: &str| {
        let steps = json!([{"set": three, "field": "name", "now": name}]);
        asks(&mut window, json!({"is": "edit", "steps": steps}))
    };
    set(&juniper, "one.level", "-9 dB".into());
    let first = rename("Mine");
    set(&marlow, "two.level", "-12 dB".into());
    set(&juniper, "one.pan", 20.into());
    let second = rename("Still mine");
    set(&marlow, "two.pan", (-20).into());
    Done {
        agents: [juniper.name, marlow.name],
        theirs: [first, second],
        start,
    }
}

/// Each takes back their own two, and then the song is as at the start.
fn takes_back(place: &Place, dawai: &Dawai, done: &Done) {
    for name in &done.agents {
        let agent = Agent::again(place, dawai, name);
        agent.does("look", json!({}));
        agent.does("undo", json!({}));
        agent.does("undo", json!({}));
    }
    let (mut window, _) = person(dawai, place);
    for number in done.theirs.iter().rev() {
        asks(&mut window, json!({"is": "undo", "number": number}));
    }
    assert!(song(dawai, place) == done.start, "something stayed behind");
}

#[test]
fn after_its_closed_each_takes_back_their_own_to_the_start() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let done = changes(&place, &dawai);
    let whole = song(&dawai, &place);
    dawai.stops("TERM");
    let dawai = opened(&place);
    assert!(song(&dawai, &place) == whole);
    takes_back(&place, &dawai, &done);
}

/// What was saved is all there after a crash. What came in the last second may be gone, and the rest is still undone.
#[test]
fn after_its_killed_whats_left_is_taken_back_to_the_start() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let done = changes(&place, &dawai);
    let (mut window, saved) = person(&dawai, &place);
    let ask = window.asks(json!({"is": "save"}));
    assert_eq!(window.until(ask).pop().expect("an answer")["is"], "answer");
    let juniper = Agent::again(&place, &dawai, &done.agents[0]);
    juniper.does("edit", json!({"steps": [{"set": {"one.level": "-15 dB"}}]}));
    let last = song(&dawai, &place);
    dawai.dies();

    let dawai = opened(&place);
    let now = song(&dawai, &place);
    if now != saved {
        assert!(now == last, "neither what was saved nor with the last one");
        let juniper = Agent::again(&place, &dawai, &done.agents[0]);
        juniper.does("look", json!({}));
        juniper.does("undo", json!({}));
        assert!(song(&dawai, &place) == saved);
    }
    takes_back(&place, &dawai, &done);
}

//! What the person has chosen in the window, on its way to an agent.
use super::agent::Agent;
use super::common::{Dawai, Place, window_secret};
use super::window::Window;
use serde_json::{Value, json};

fn sits_down(place: &Place, dawai: &Dawai) -> (Window, Value) {
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, whole) = window.greet(&window_secret(&place.at("data")), None);
    let takes = hello["takes"].as_array().expect("a list");
    assert!(takes.contains(&json!("chosen")));
    (window, whole)
}

/// It gets no answer, so something that does comes after it.
fn chooses(window: &mut Window, what: Value) {
    window.say(&what);
    let ask = window.asks(json!({"is": "find", "for": "filter"}));
    window.until(ask);
}

/// What an agent reads of it.
fn reads(agent: &Agent) -> Option<String> {
    let text = agent.does("look", json!({}));
    let line = text.lines().find(|line| line.starts_with("The person has"));
    line.map(String::from)
}

#[test]
fn an_agent_reads_what_the_person_has_chosen_until_the_window_closes() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let (mut window, whole) = sits_down(&place, &dawai);
    assert_eq!(reads(&juniper), None, "nobody has chosen anything");

    let song = whole["song"].as_array().expect("a list");
    let clip = song.iter().find(|one| one["kind"] == "clip");
    let clip = clip.expect("a clip")["id"].clone();
    // What dawai doesn't know is left out.
    let this = json!({"is": "chosen", "ids": ["c9999", "nonsense", 4, clip]});
    chooses(&mut window, this.clone());
    let line = reads(&juniper).expect("a line");
    let after = "If they say \"this\" or \"here\", it's probably that. By itself it doesn't ask you to change anything.";
    assert!(line.ends_with(after), "{line}");
    assert!(!line.contains("9999"), "{line}");

    let steps = json!([{"set": clip, "field": "name", "now": "Riff"}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    window.until(ask);
    let line = reads(&juniper).expect("a line");
    assert!(line.contains("/Riff chosen."), "{line}");
    let ask = window.asks(json!({"is": "edit", "steps": [{"remove": clip}]}));
    window.until(ask);
    assert_eq!(reads(&juniper), None, "it's gone from the song");

    // Another window says something later, so that's what counts, until it closes.
    let track = song
        .iter()
        .find(|one| one["kind"] == "track" && one["id"] != "main");
    let track = json!({"is": "chosen", "ids": [track.expect("a track")["id"]]});
    let (mut other, _) = sits_down(&place, &dawai);
    chooses(&mut other, track.clone());
    assert!(reads(&juniper).expect("a line").contains(" open. If"));
    chooses(&mut window, json!({"is": "chosen", "ids": []}));
    assert_eq!(reads(&juniper), None, "nothing is chosen any more");
    chooses(&mut window, track);
    assert!(reads(&juniper).is_some());
    other.close();
    while other.text().is_some() {}
    assert!(
        reads(&juniper).is_some(),
        "the one that said it is still open"
    );
    window.close();
    while window.text().is_some() {}
    super::until("it goes with the window", || reads(&juniper).is_none());
    // Nothing of it was ever an edit.
    let (_, whole) = sits_down(&place, &dawai);
    assert!(!whole.to_string().contains("chosen"), "{whole}");
}

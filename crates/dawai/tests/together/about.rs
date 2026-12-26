//! The short text about a song is saved in it, and a new agent is given it without asking.
use super::agent::{Agent, number, person};
use super::common::{Dawai, Place};
use serde_json::{Value, json};

const SONGS: [&str; 2] = ["--songs", "songs"];

fn about(text: &str) -> Value {
    json!({"steps": [{"set": {"song.about": text}}]})
}

#[test]
fn whoever_comes_next_reads_what_the_last_one_wrote() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let mut nobody = Agent::again(&place, &dawai, "");
    let first = nobody.told("look", json!({}));
    assert!(
        first.contains("Nothing is written about this song yet."),
        "{first}"
    );
    let juniper = Agent::joins(&place, &dawai);
    let marlow = Agent::joins(&place, &dawai);
    juniper.does("edit", about("Going for: quiet and slow."));
    let no = marlow.refused("edit", about("Mine."));
    assert!(no.contains("\n> Going for: quiet and slow.\n"), "{no}");
    let edit = marlow.does("edit", about("Going for: quiet.\nNext: the ending."));
    let given = format!(
        "Last changed by {}, #{}:\n> Going for: quiet.\n> Next: the ending.\n",
        marlow.name,
        number(&edit)
    );
    // It's saved, and dawai isn't closed but killed.
    let (mut window, _) = person(&dawai, &place);
    let ask = window.asks(json!({"is": "save"}));
    assert_eq!(window.until(ask).pop().expect("an answer")["is"], "answer");
    dawai.dies();
    drop(dawai);
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    nobody = Agent::again(&place, &dawai, "");
    let juniper = Agent::again(&place, &dawai, &juniper.name);
    for agent in [nobody, juniper] {
        let said = agent.told("look", json!({}));
        assert!(said.contains(&given), "{said}");
    }
}

//! Players on a real dawai, whose code runs in a program of its own.
use super::*;

const SONGS: [&str; 2] = ["--songs", "songs"];

/// The call has the song twice, with the player's code run in between.
#[test]
fn an_agent_measures_a_player_that_nobody_hears() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let half = "function loop({notes}) { return notes.filter((x, i) => i % 2 == 0) }";
    fern.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Kicks"},
            {"add": "node", "is": "notes", "name": "Kick", "to": "kicks", "inside": [{"is": "kick"}]},
            {"add": "clip", "to": "kicks", "name": "Four", "at": "1|1", "loop": "1 bar", "for": "4 bars",
             "notes": "1|1 C2 .25\n1|2 C2 .25\n1|3 C2 .25\n1|4 C2 .25"},
            {"add": "player", "name": "gaps", "to": "kicks/Four", "code": half}
        ]}),
    );
    let said = fern.does("hear", json!({"what": ["gaps"]}));
    assert!(said.contains(", 8 notes C2"), "{said}");
    let breaks = json!([{"set": {"gaps.code": "function loop() { return nots }"}}]);
    let no = fern.refused("hear", json!({"what": ["gaps"], "steps": breaks}));
    assert!(no.starts_with("The code of gaps fails in loop 1: "), "{no}");
}

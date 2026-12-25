//! A jam, turned into part of the song (#50): clips are launched and stopped and a knob is ramped, the last 8 bars are kept,
//! and then they're played back.
use super::agent::{Agent, song};
use super::common::{Dawai, Place};
use serde_json::{Value, json};

/// At 300 beats a minute and 48,000 samples a second.
const BAR: u32 = 38_400;

fn goes_on(dawai: &mut Dawai, samples: u32) {
    dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
}

fn clip(track: &str, name: &str, row: &str, notes: &str) -> Value {
    json!({"add": "clip", "to": track, "name": name, "row": row, "loop": "1 bar", "notes": notes})
}

fn cue(agent: &Agent, acts: Value) -> String {
    let said = agent.does("cue", json!({"do": acts}));
    println!("{said}");
    said
}

fn look(agent: &Agent, at: &[&str]) -> String {
    let said = agent.does("look", json!({"at": at}));
    println!("{said}");
    said
}

#[test]
fn an_agent_keeps_its_jam_and_the_kept_bars_play_as_performed() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let made = juniper.does(
        "edit",
        json!({"steps": [
            {"set": {"song.tempo": 300}},
            {"add": "row", "name": "Row 1"},
            {"add": "row", "name": "Row 2"},
            clip("bass", "Low", "Row 1", "1|1 C2 1\n1|3 C2 1"),
            clip("bass", "High", "Row 2", "1|1 G2 1\n1|2 A2 1\n1|4 G2 1"),
            clip("tune", "Call", "Row 1", "1|2 E4 1\n1|4 G4 1")
        ]}),
    );
    println!("{made}");
    cue(&juniper, json!([{"launch": "Row 1"}, {"play": true}]));
    // Four bars of the first row, then another clip on one track, the other stopped, and a knob on its way.
    goes_on(&mut dawai, 3 * BAR + BAR / 2);
    cue(
        &juniper,
        json!([{"launch": "bass/High"}, {"stop": "tune"},
            {"ramp": "bass/filter.cutoff", "to": "2 kHz", "over": "2 bars"}]),
    );
    goes_on(&mut dawai, 5 * BAR);
    let before = song(&dawai, &place);
    let kept = juniper.does(
        "edit",
        json!({"steps": [{"keep": "last 8 bars", "at": "17|1"}]}),
    );
    println!("{kept}");
    let both = ["bass@17", "tune@17", "bass/filter.cutoff"];
    let written = look(&juniper, &both);
    let heard = juniper.does("hear", json!({"what": ["bass", "tune"], "bars": "17-24"}));
    println!("{heard}");

    cue(&juniper, json!([{"back": true}, {"play": "17|1"}]));
    goes_on(&mut dawai, 6 * BAR);
    let left = look(&juniper, &["bass/filter.cutoff"]);
    cue(&juniper, json!([{"automation_on": true}, {"play": "17|1"}]));
    goes_on(&mut dawai, BAR);
    let first = look(&juniper, &["bass/filter.cutoff"]);
    goes_on(&mut dawai, 6 * BAR);
    let last = look(&juniper, &["bass/filter.cutoff"]);
    assert!(left != first && first != last, "{written}");

    println!("{}", juniper.does("undo", json!({})));
    assert!(song(&dawai, &place) == before, "the undo left something");
}

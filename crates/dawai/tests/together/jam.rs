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
    agent.does("cue", json!({"do": acts}))
}

fn look(agent: &Agent, at: &[&str]) -> String {
    agent.does("look", json!({"at": at}))
}

#[test]
fn an_agent_keeps_its_jam_and_the_kept_bars_play_as_performed() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    juniper.does(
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
    says(
        &kept,
        "Kept 8 bars of what was heard, as bars 17-24 of Bass and Tune.",
    );
    says(&kept, "It wrote automation for Bass/filter.cutoff.");
    says(&kept, r#"cue {"automation_on": "bass/filter.cutoff"}"#);
    // Four bars of each, as they were launched.
    let written = look(
        &juniper,
        &["bass@17", "bass@21", "tune@17", "bass/filter.cutoff"],
    );
    for clip in [
        "on Bass at 17|1, for 4 bars. It goes round every bar. It counts in 4/4. 2 notes:\n1|1 C2 1 v96\n1|3 C2 1 v96\n",
        "on Bass at 21|1, for 4 bars. It goes round every bar. It counts in 4/4. 3 notes:\n1|1 G2 1 v96\n1|2 A2 1 v96\n1|4 G2 1 v96\n",
        "on Tune at 17|1, for 4 bars. It goes round every bar. It counts in 4/4. 2 notes:\n1|2 E4 1 v96\n1|4 G4 1 v96\n",
    ] {
        says(&written, clip);
    }
    // The ramp went from bar 5 to bar 7 of the jam: the fifth and sixth of the kept bars.
    says(
        &written,
        "17|1 400 Hz hold\n21|1 400 Hz line\n23|1 2 kHz hold\n25|1 400 Hz hold",
    );
    // Twenty notes on the bass: two in each of four bars, then three in each of four. The other track stopped after four.
    let heard = juniper.does("hear", json!({"what": ["bass", "tune"], "bars": "17-24"}));
    says(&heard, "20 notes C2 to A2");
    says(&heard, "8 notes E4 to G4");

    // `back` gives the tracks to the song, and leaves the knob where it is.
    let back = cue(&juniper, json!([{"back": true}, {"play": "17|1"}]));
    says(
        &back,
        r#"Automation is still off for Bass/filter.cutoff. To turn it back on: {"automation_on": "bass/filter.cutoff"}."#,
    );
    goes_on(&mut dawai, 6 * BAR);
    let left = look(&juniper, &["bass/filter.cutoff"]);
    says(&left, "Bass/filter.cutoff is 2 kHz now");
    says(&left, "its automation in the song is off");
    let on = cue(&juniper, json!([{"automation_on": true}, {"play": "17|1"}]));
    says(&on, "That turns automation back on for Bass/filter.cutoff.");
    goes_on(&mut dawai, 2 * BAR);
    let follows = look(&juniper, &["bass/filter.cutoff"]);
    says(
        &follows,
        "It's automated in the song, and these points are heard",
    );

    juniper.does("undo", json!({}));
    assert!(song(&dawai, &place) == before, "the undo left something");
}

fn says(said: &str, so: &str) {
    assert!(said.contains(so), "{so:?} isn't in:\n{said}");
}

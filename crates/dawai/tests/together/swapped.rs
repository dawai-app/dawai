//! What `look` says while a swap waits (#1401). The old node is still heard, so a number that a hand, a ramp or the song
//! left on it is in its unit: a multiply's in %, though the drive that comes has its amount in dB.
use super::agent::{Agent, person};
use super::common::{Dawai, Place};
use serde_json::{Value, json};

/// At 300 beats a minute and 48,000 samples a second.
const BAR: u32 = 38_400;

fn goes_on(dawai: &mut Dawai, samples: u32) {
    dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
}

#[test]
fn a_number_on_a_node_that_waits_to_be_swapped_is_named_in_its_unit() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let node = |name: &str| json!({"add": "node", "is": "multiply", "name": name, "to": "main", "set": {"amount": "50 %"}});
    let steps = [
        json!({"set": {"song.tempo": 300, "song.end": "200|1"}}),
        node("Hand"),
        node("Ramp"),
        node("Plain"),
    ];
    juniper.does("edit", json!({"steps": steps}));
    let (mut window, new) = person(&dawai, &place);
    let all = new.as_array().expect("records");
    let hand = all.iter().find(|one| one["name"] == "Hand");
    let id: Value = hand.expect("it's there")["id"].clone();

    dawai.does(r#"{"do":"play"}"#);
    goes_on(&mut dawai, 1_000);
    let all = json!([{"set": id, "field": "set.amount", "now": 1}]);
    let turn = json!({"is": "turn", "group": "drag 1", "all": all});
    let ask = window.asks(turn);
    window.until(ask);
    let ramp = json!({"ramp": "main/ramp.amount", "to": "90 %", "over": "64 bars"});
    juniper.does("cue", json!({"do": [ramp]}));
    goes_on(&mut dawai, 8 * BAR);
    let swap = |name: &str| json!({"swap": format!("main/{name}"), "is": "drive"});
    let steps = [swap("hand"), swap("ramp"), swap("plain")];
    juniper.does("edit", json!({"steps": steps, "when": "bar 40"}));

    let at = |name: &str| juniper.does("look", json!({"at": [name]}));
    for (name, says) in [
        ("main/hand.amount", "Master/Hand.amount is 1 % now: "),
        ("main/hand", "amount 1 % now ["),
        (
            "main/ramp.amount",
            " % now: a ramp by Juniper (you) is taking it to 90 %",
        ),
        ("main/plain.amount", "Master/Plain.amount is 50 % now, "),
    ] {
        let said = at(name);
        assert!(said.contains(says), "{said}");
    }
}

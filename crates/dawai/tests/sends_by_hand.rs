//! A person picks where a box's sound goes, on a real dawai: plain cables through the window's connection, as
//! `app/link/boxes.ts` asks for them.
mod common;

use common::{Dawai, Place};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

#[path = "common/agent.rs"]
mod agent;
use agent::{Agent, opens, person, song};

/// One edit, which has to be done. Gives its number, and the ids of what it made.
fn edit(window: &mut Window, steps: Value) -> (u64, Value) {
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let reply = window.until(ask).pop().expect("an answer");
    let number = reply["change"]["edit"].as_u64();
    let number = number.unwrap_or_else(|| panic!("it isn't a change: {reply}"));
    (number, reply["answer"]["ids"].clone())
}

/// What's heard of the bass alone: how loud it is, and how bright.
fn hears(agent: &Agent) -> String {
    let said = agent.does("hear", json!({"bars": "1-2", "what": ["bass"]}));
    let line = said.lines().find(|line| line.starts_with("Bass: "));
    line.unwrap_or_else(|| panic!("no Bass in {said}"))
        .to_string()
}

fn sorted(song: Value) -> Vec<String> {
    let records = song.as_array().expect("records").iter();
    let mut all: Vec<String> = records.map(Value::to_string).collect();
    all.sort();
    all
}

#[test]
fn fm_built_by_hand_sounds_different_and_each_step_is_one_undo() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let agent = Agent::joins(&place, &dawai);
    let (mut window, records) = person(&dawai, &place);
    let records = records.as_array().expect("records");
    let one = |is: &dyn Fn(&Value) -> bool| {
        let found = records.iter().find(|one| is(one));
        found.expect("it has one")["id"].clone()
    };
    let bass = one(&|one| one["kind"] == "track" && one["name"] == "Bass");
    let voice = one(&|one| one["is"] == "notes" && one["in"] == bass);
    let saw = one(&|one| one["is"] == "saw" && one["in"] == voice);
    // A Tone in its Notes box, which is all that's heard.
    let steps = json!([
        {"set": saw, "field": "on", "now": false},
        {"do": "add_node", "as": "?tone", "is": "tone", "in": voice},
    ]);
    let (_, ids) = edit(&mut window, steps);
    let first = ids["?tone"].clone();
    let plain = hears(&agent);
    let before = sorted(song(&dawai, &place));

    let mut numbers = vec![];
    let (number, ids) = edit(
        &mut window,
        json!([{"do": "add_node", "as": "?tone", "is": "tone", "in": voice}]),
    );
    numbers.push(number);
    let second = ids["?tone"].clone();
    let all = song(&dawai, &place);
    let cables = all.as_array().expect("records").iter();
    let out = cables
        .filter(|one| one["kind"] == "cable" && one["from"] == second)
        .map(|one| one["id"].clone())
        .next()
        .expect("dawai joined it to what's heard");
    // Into the first one's Phase, and then away from where it was heard: FM.
    let knob = json!({"id": "?cable", "kind": "cable", "from": second, "to": first,
        "into": "phase", "amount": 100});
    numbers.push(edit(&mut window, json!([{"make": knob}])).0);
    numbers.push(edit(&mut window, json!([{"remove": out}])).0);
    let fm = hears(&agent);
    assert_ne!(plain, fm);

    // A circle is refused, and says which way it goes.
    let back = json!({"id": "?cable", "kind": "cable", "from": first, "to": second,
        "into": "phase", "amount": 100});
    let ask = window.asks(json!({"is": "edit", "steps": [{"make": back}]}));
    let reply = window.until(ask).pop().expect("an answer");
    assert_eq!(reply["why"], "loop", "{reply}");

    for number in numbers.into_iter().rev() {
        let ask = window.asks(json!({"is": "undo", "number": number}));
        window.until(ask);
    }
    assert_eq!(sorted(song(&dawai, &place)), before);
    assert_eq!(hears(&agent), plain);
}

/// As the mixer asks for it: the first turn of an unused send's knob makes the send, and the rest of the drag sets its level.
#[test]
fn a_send_made_by_a_drag_is_told_as_added() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let (mut window, _) = person(&dawai, &place);
    let track = |name: &str, is: &str| json!({"do": "add_track", "as": is, "name": name});
    let (_, ids) = edit(&mut window, json!([track("Dry", "?a"), track("Wet", "?b")]));
    let mut asks = |what: Value| {
        let ask = window.asks(what);
        window.until(ask).pop().expect("an answer")
    };
    let mut turn = |step: Value| asks(json!({"is": "edit", "steps": [step], "group": "send 1"}));
    let made = turn(json!({"do": "send", "from": ids["?a"], "to": ids["?b"], "level": -30}));
    assert_eq!(made["change"]["title"], "added Wet to Dry", "{made}");
    let records = song(&dawai, &place);
    let mut nodes = records.as_array().expect("records").iter();
    let feed = nodes.find(|one| one["is"] == "feed" && one["in"] == ids["?a"]);
    let feed = &feed.expect("the send")["id"];
    let mut last = Value::Null;
    for level in [-20, -12] {
        last = turn(json!({"set": feed, "field": "set.level", "now": level}));
        assert_eq!(last["together"], "added Wet to Dry", "{last}");
    }
    let undone = asks(json!({"is": "undo", "number": last["change"]["edit"]}));
    assert_eq!(undone["change"]["title"], "undid: added Wet to Dry");
    // A window that opens now lists the drag so too, though the send is gone.
    let happened = opens(&dawai, &place).1["happened"].take();
    let mut lines = happened.as_array().expect("a list").iter();
    let drag = lines.find(|line| line["change"]["edit"] == last["change"]["edit"]);
    assert_eq!(drag.expect("the drag")["together"], "added Wet to Dry");
}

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
use agent::{Agent, number, opens, person, song};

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
    assert_eq!(
        made["change"]["title"], "added a send from Dry to Wet",
        "{made}"
    );
    let records = song(&dawai, &place);
    let mut nodes = records.as_array().expect("records").iter();
    let feed = nodes.find(|one| one["is"] == "feed" && one["in"] == ids["?a"]);
    let feed = &feed.expect("the send")["id"];
    let mut last = Value::Null;
    for level in [-20, -12] {
        last = turn(json!({"set": feed, "field": "set.level", "now": level}));
        assert_eq!(last["together"], "added a send from Dry to Wet", "{last}");
    }
    let undone = asks(json!({"is": "undo", "number": last["change"]["edit"]}));
    assert_eq!(
        undone["change"]["title"],
        "undid: added a send from Dry to Wet"
    );
    // A window that opens now lists the drag so too, though the send is gone.
    let happened = opens(&dawai, &place).1["happened"].take();
    let mut lines = happened.as_array().expect("a list").iter();
    let drag = lines.find(|line| line["change"]["edit"] == last["change"]["edit"]);
    assert_eq!(
        drag.expect("the drag")["together"],
        "added a send from Dry to Wet"
    );
}

/// The title of a change, as a window that opens now has it.
fn title(dawai: &Dawai, place: &Place, number: u64) -> String {
    let happened = opens(dawai, place).1["happened"].take();
    let mut lines = happened.as_array().expect("a list").iter();
    let line = lines.find(|line| line["change"]["edit"] == number);
    let title = &line.expect("it's listed")["change"]["title"];
    title.as_str().expect("words").replace('\u{a0}', " ")
}

/// Kick, Drums and Pad, and a saw on Pad that a new effect goes behind.
fn mixing(place: &Place) -> (Dawai, Window, Value) {
    let dawai = Dawai::stepped(place, "data", 1);
    let (mut window, _) = person(&dawai, place);
    let track = |name: &str| json!({"do": "add_track", "as": format!("?{name}"), "name": name});
    let saw = json!({"do": "add_node", "as": "?saw", "is": "saw", "in": "?Pad"});
    let steps = json!([track("Kick"), track("Drums"), track("Pad"), saw]);
    let (_, ids) = edit(&mut window, steps);
    (dawai, window, ids)
}

const TITLES: [&str; 6] = [
    "added a send from Kick to Drums",
    "removed the send from Kick to Drums",
    "changed Pad's level from 0 dB to -7.5 dB",
    "changed Pad's pan from Centre to 30 % left",
    "added Compressor to Pad",
    "moved Compressor from Pad to Place",
];

#[test]
fn what_a_person_does_in_the_mixer_is_told_in_a_persons_words() {
    let place = Place::new();
    let (dawai, mut window, ids) = mixing(&place);
    let one = |is: &str, on: &Value| {
        let records = song(&dawai, &place);
        let mut all = records.as_array().expect("records").iter();
        let found = all.find(|one| one["is"] == is && one["in"] == *on);
        found.unwrap_or_else(|| panic!("no {is}"))["id"].clone()
    };
    let pad = &ids["?Pad"];
    let mut numbers = vec![];
    let mut does = |steps: Value| {
        let (number, made) = edit(&mut window, steps);
        numbers.push(number);
        made
    };
    does(json!([{"do": "send", "from": ids["?Kick"], "to": ids["?Drums"], "level": -12}]));
    does(json!([{"remove": one("feed", &ids["?Kick"])}]));
    let level = one("level", pad);
    does(json!([{"set": level, "field": "set.level", "now": -7.5}]));
    does(json!([{"set": level, "field": "set.pan", "now": -30}]));
    let add = json!({"do": "add_node", "as": "?new", "is": "compressor", "in": pad});
    let new = does(json!([add]))["?new"].clone();
    does(json!([
        {"do": "add_track", "as": "?to", "name": "Place"},
        {"do": "move_node", "id": new, "in": "?to"},
    ]));
    let told: Vec<String> = numbers.iter().map(|n| title(&dawai, &place, *n)).collect();
    assert_eq!(told, TITLES);
}

#[test]
fn an_agents_changes_are_told_the_same_and_it_still_reads_what_edit_takes() {
    let place = Place::new();
    let (dawai, mut window, ids) = mixing(&place);
    let agent = Agent::joins(&place, &dawai);
    let does = |steps: Value| number(&agent.does("edit", json!({"steps": steps})));
    let sets = |name: &str, value: &str| json!([{"set": {name: value}}]);
    // The name and the two values that the end of a reply's line has.
    let reads = |said: &str, setting: &str| {
        let mut lines = said.lines().filter(|line| line.contains(" → "));
        let line = lines.find(|line| line.contains(setting));
        let line = line.unwrap_or_else(|| panic!("no {setting} in {said}"));
        let (rest, values) = line.rsplit_once(": ").expect("values");
        let (was, is) = values.split_once(" → ").expect("two");
        let name = rest.rsplit(' ').next().expect("a name");
        [name, was, is].map(String::from)
    };

    // An agent can't make a track that nothing comes out of.
    let voice = json!({"add": "node", "is": "notes", "to": "place", "inside": [{"is": "saw"}]});
    does(json!([{"add": "track", "name": "Place"}, voice]));
    let numbers = [
        does(json!([{"connect": "kick", "to": "drums", "by": "-12 dB"}])),
        does(json!([{"disconnect": "kick", "from": "drums"}])),
        does(sets("pad.level", "-7.5 dB")),
        does(sets("pad.pan", "-30 %")),
        does(json!([{"add": "node", "is": "compressor", "to": "pad"}])),
        does(json!([{"move": "pad/compressor", "to": "place"}])),
    ];
    let told: Vec<String> = numbers.iter().map(|n| title(&dawai, &place, *n)).collect();
    assert_eq!(told, TITLES);

    // What an undo's reply says can be sent back, and does the same again.
    for (setting, n) in [(".level", numbers[2]), (".pan", numbers[3])] {
        let before = sorted(song(&dawai, &place));
        let [name, was, _] = reads(&agent.does("undo", json!({"change": n})), setting);
        assert_ne!(sorted(song(&dawai, &place)), before);
        does(sets(&name, &was));
        assert_eq!(sorted(song(&dawai, &place)), before, "{name} {was}");
    }

    // And so can what others changed, also by an undo.
    let records = song(&dawai, &place);
    let mut all = records.as_array().expect("records").iter();
    let level = all.find(|one| one["is"] == "level" && one["in"] == ids["?Pad"]);
    let level = &level.expect("its level")["id"];
    for (setting, now) in [(".level", -20), (".pan", 40)] {
        let field = format!("set{setting}");
        let steps = json!([{"set": level, "field": field, "now": now}]);
        let (turned, _) = edit(&mut window, steps);
        let after = sorted(song(&dawai, &place));
        let [_, _, is] = reads(&agent.does("look", json!({})), setting);
        assert!(is.starts_with(&now.to_string()), "{is}");
        let ask = window.asks(json!({"is": "undo", "number": turned}));
        window.until(ask);
        let said = agent.does("look", json!({}));
        assert!(said.contains(&format!("undid #{turned}: ")), "{said}");
        let [name, was, _] = reads(&said, setting);
        does(sets(&name, &was));
        assert_eq!(sorted(song(&dawai, &place)), after, "{name} {was}");
    }
}

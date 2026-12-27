//! Recording knob moves on a real dawai: a person's window asks for it, and an agent looks on.
mod common;

use agent::{Agent, opens};
use common::{Dawai, Place};
use dawai::{Moves, OpenSong, test_song};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};
use song::{By, Id, Kind, Step, Who};
use stage::Ask;
use window::Window;

#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;

/// A beat of the test song, which has 91 in a minute. A little less, so it's never past a line too early.
const BEAT: usize = 31_648;

fn goes(dawai: &mut Dawai, samples: usize) {
    // A window has a hand on something at most this long without a new place.
    for _ in 0..samples / 4_000 {
        dawai.does(r#"{"do":"go on","samples":4000}"#);
    }
    let rest = samples % 4_000;
    if rest > 0 {
        dawai.does(&json!({"do": "go on", "samples": rest}).to_string());
    }
}

/// The newest message of this sort, if there's one.
fn last<'a>(all: &'a [Value], is: &str) -> Option<&'a Value> {
    all.iter().rfind(|one| one["is"] == is)
}

struct Turned {
    window: Window,
    node: Value,
}

impl Turned {
    /// Everything it's told because of this, and the answer last. What changed with an edit is told after its answer, so it asks for
    /// something that can't be as well, and hears everything before that is answered.
    fn asks(&mut self, what: Value) -> Vec<Value> {
        let ask = self.window.asks(what);
        let mut all = self.window.until(ask);
        let answer = all.pop();
        let no = self.window.asks(json!({"is": "record", "set": "no"}));
        all.extend(self.window.until(no));
        all.pop();
        all.extend(answer);
        all
    }

    fn hand(&mut self, is: &str, now: f64) -> Vec<Value> {
        let field = "set.cutoff";
        let all = json!([{"set": self.node, "field": field, "now": now}]);
        self.asks(json!({"is": is, "group": "one", "all": all}))
    }
}

fn line<'a>(said: &'a str, has: &str) -> &'a str {
    let found = said.lines().find(|line| line.contains(has));
    found.unwrap_or_else(|| panic!("no {has:?} in:\n{said}"))
}

#[test]
fn a_person_records_a_knob_and_an_agent_reads_of_it() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (window, whole) = opens(&dawai, &place);
    assert_eq!(whole["recording"], Value::Null);
    let song = whole["song"].as_array().unwrap();
    let node = song.iter().find(|one| one["is"] == "filter").unwrap()["id"].clone();
    let mut t = Turned { window, node };
    let agent = Agent::joins(&place, &dawai);

    t.asks(json!({"is": "loop", "from": 0, "to": 8}));
    let all = t.asks(json!({"is": "record", "set": "on"}));
    assert_eq!(
        last(&all, "recording").unwrap()["recording"]["writing"],
        json!([])
    );
    let said = agent.does("look", json!({}));
    println!("ON, NOTHING YET\n{}\n", line(&said, "recording knob moves"));
    t.asks(json!({"is": "play"}));
    goes(&mut dawai, BEAT);

    // Held from beat 1 to beat 3.
    let all = t.hand("turn", 400.0);
    let writing = &last(&all, "recording").unwrap()["recording"]["writing"][0];
    assert_eq!((&writing["set"], &writing["on"]), (&t.node, &json!(true)));
    let from = writing["from"].as_f64().unwrap();
    assert!((from - 1.0).abs() < 0.05, "{from}");
    goes(&mut dawai, BEAT);
    t.hand("turn", 4_000.0);
    let said = agent.does("look", json!({}));
    println!("HELD\n{}\n", line(&said, "recording knob moves"));
    assert!(
        said.contains("The person is recording knob moves into automation: "),
        "{said}"
    );
    goes(&mut dawai, BEAT);

    let all = t.hand("let_go", 4_000.0);
    let change = all.last().unwrap();
    assert_eq!(
        change["is"], "change",
        "the answer has the number of the edit"
    );
    let taken = &last(&all, "taken").unwrap()["taken"][0];
    assert_eq!(taken["comes_back"]["at"], from, "{taken}");
    let said = agent.does("look", json!({}));
    println!("LET GO\n{}\n", line(&said, "recording knob moves"));
    let name = line(&said, "Moved live").split_once(": ").unwrap().1;
    let name = name.trim_end_matches('.').to_string();
    let (of, _) = name.rsplit_once('.').unwrap();
    let said = agent.does("look", json!({"at": [of]}));
    println!(
        "THE SETTING, WITH A PLACE\n{}\n",
        line(&said, "on again from")
    );
    assert!(
        said.contains("its automation in the song is on again from 1|"),
        "{said}"
    );
    let curve = json!({"steps": [{"curve": name, "bars": "2", "are": "2|1 900 Hz"}]});
    let said = agent.told("edit", curve);
    println!("AN EDIT OF ITS POINTS\n{said}\n");

    // A typed value is a turn too. Its number is written, and what's stored stays.
    let steps = json!([{"set": t.node, "field": "set.cutoff", "now": 700}]);
    let all = t.asks(json!({"is": "edit", "steps": steps}));
    let facts = all.last().unwrap()["change"]["did"].to_string();
    assert!(
        facts.contains("point") && !facts.contains("set.cutoff"),
        "{facts}"
    );

    let all = t.asks(json!({"is": "record", "set": "off"}));
    let end = all.last().unwrap();
    let end = if end["is"] == "change" {
        &end["answer"]
    } else {
        end
    };
    let recorded = &end["recorded"][0];
    assert_eq!(
        (&recorded["set"], &recorded["first"]),
        (&t.node, &json!(true))
    );
    assert_eq!(recorded["parts"][0]["from"], from);
    assert_eq!(last(&all, "recording").unwrap()["recording"], Value::Null);
    t.asks(json!({"is": "loop", "set": "off"}));
    let said = agent.does("look", json!({"at": [of]}));
    println!(
        "THE SETTING, WITH NO PLACE\n{}\n",
        line(&said, "on again from")
    );
    assert!(
        said.contains("on again from the next jump or Play"),
        "{said}"
    );
    t.asks(json!({"is": "jump", "at": 0}));
    let said = agent.does("look", json!({}));
    assert!(!said.contains("Moved live"), "{said}");

    // The last window goes with the hand still on, so what it did is written, and it's off.
    t.asks(json!({"is": "record", "set": "on"}));
    t.hand("turn", 6_000.0);
    goes(&mut dawai, BEAT);
    t.window.close();
    common::until("recording is off", || {
        !agent
            .does("look", json!({}))
            .contains("recording knob moves")
    });
    let (_, whole) = opens(&dawai, &place);
    assert_eq!(whole["recording"], Value::Null);
    let song = whole["song"].as_array().unwrap();
    let is_it = |one: &Value| one["at"].is_number() && one["value"] == 6_000.0;
    assert!(song.iter().any(is_it), "what the hand did is in the song");
    dawai.stops("TERM");
}

/// By then all of it is in the song, so turning it off writes nothing more.
#[test]
fn a_recording_that_came_round_is_undone_by_the_answer_to_off() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (window, whole) = opens(&dawai, &place);
    let before = whole["song"].clone();
    let song = before.as_array().unwrap();
    let node = song.iter().find(|one| one["is"] == "filter").unwrap()["id"].clone();
    let mut t = Turned { window, node };
    t.asks(json!({"is": "loop", "from": 0, "to": 8}));
    t.asks(json!({"is": "record", "set": "on"}));
    t.asks(json!({"is": "play"}));
    goes(&mut dawai, BEAT);
    t.hand("turn", 400.0);
    goes(&mut dawai, BEAT);
    t.hand("turn", 4_000.0);
    goes(&mut dawai, BEAT);
    t.hand("let_go", 4_000.0);
    // Round the loop and past where the knob was taken.
    goes(&mut dawai, 7 * BEAT);
    let (_, whole) = opens(&dawai, &place);
    assert_eq!(whole["recording"]["writing"], json!([]));
    assert!(whole["song"] != before);

    let all = t.asks(json!({"is": "record", "set": "off"}));
    let end = all.last().unwrap();
    assert_eq!(end["is"], "answer", "nothing was left to write: {end}");
    assert_eq!(end["recorded"][0]["set"], t.node, "{end}");
    assert!(end["number"].is_u64(), "{end}");
    let all = t.asks(json!({"is": "undo", "number": end["number"]}));
    assert_eq!(all.last().unwrap()["is"], "change", "{all:?}");
    let (_, whole) = opens(&dawai, &place);
    assert!(whole["song"] == before, "all of it is undone");
    dawai.stops("TERM");
}

fn person() -> Ask {
    Ask::person(By::new(&Who::new("p1"), 0, 1))
}

/// Without a window or an owner around it: recording goes on, and then the song is closed.
#[test]
fn closing_writes_what_a_hand_did() {
    let mut open = OpenSong::new(test_song(1).unwrap(), Moves::Steps);
    let records = open.stage().song().records();
    let is_filter = |id: &Id| records.value(*id, "is") == Some("filter".into());
    let mut nodes = records.of(Kind::Node).map(|(id, _)| id);
    let node = nodes.find(is_filter).unwrap();
    drop(nodes);
    let stored = records.value(node, "set.cutoff");
    link::Dawai::records(&mut open, true, person().by).unwrap();
    open.play().unwrap();
    open.go_on(BEAT, |_| {}).unwrap();
    let to = Step::set(node, "set.cutoff", 3_000.0);
    link::Dawai::turns(&mut open, vec![to], person()).unwrap();
    open.go_on(BEAT, |_| {}).unwrap();
    open.close().unwrap();
    assert_eq!(open.stage().recording(), None);
    let records = open.stage().song().records();
    assert_eq!(records.value(node, "set.cutoff"), stored);
    let written = records
        .of(Kind::Point)
        .filter(|(_, one)| one.get("value") == Some(&3_000.0.into()));
    assert!(written.count() > 0);
}

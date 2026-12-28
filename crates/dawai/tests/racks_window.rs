//! Racks as a window makes and changes them, on a real dawai. Each action is undone again, and gives back the song as it was.
mod common;

use common::{Dawai, Place, window_secret};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

#[path = "common/agent.rs"]
mod agent;
use agent::Agent;

/// Every record, by its id.
type Song = BTreeMap<String, Value>;

/// A window, and the song as it knows it: what it was sent at first, and what each change did since.
struct Desk {
    window: Window,
    song: Song,
}

impl Desk {
    fn opens(dawai: &Dawai, place: &Place) -> Desk {
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let (_, whole) = window.greet(&window_secret(&place.at("data")), None);
        let all = whole["song"].as_array().expect("a song").iter();
        let song = all.map(|one| (text(&one["id"]), one.clone())).collect();
        Desk { window, song }
    }

    fn asks(&mut self, what: Value) -> Value {
        let ask = self.window.asks(what);
        self.window.until(ask).pop().expect("an answer")
    }

    /// Asks for what has to change the song, and does to its own copy what it's told.
    fn changes(&mut self, what: Value) -> Value {
        let change = self.asks(what);
        assert_eq!(change["is"], "change", "{change}");
        for fact in change["change"]["did"].as_array().expect("facts") {
            does(&mut self.song, fact);
        }
        change
    }

    fn undoes(&mut self, change: &Value) {
        self.changes(json!({"is": "undo", "number": change["change"]["edit"]}));
    }

    /// Does one step and undoes it. Gives the song as it was in between, and the change.
    fn tries(&mut self, step: Value) -> (Song, Value) {
        let before = self.song.clone();
        let change = self.changes(edit(json!([step])));
        let after = self.song.clone();
        assert!(after != before, "it did nothing: {change}");
        self.undoes(&change);
        assert!(self.song == before, "its undo left something: {change}");
        (after, change)
    }

    /// The song has this already. That's no refusal, and no change.
    fn has(&mut self, step: Value) {
        let answer = self.asks(edit(json!([step])));
        assert_eq!(answer["is"], "answer", "{answer}");
        assert_eq!(answer.get("number"), None);
    }
}

fn edit(steps: Value) -> Value {
    json!({"is": "edit", "steps": steps})
}

fn does(song: &mut Song, fact: &Value) {
    if let Some(made) = fact.get("made") {
        song.insert(text(&made["id"]), made.clone());
    } else if let Some(gone) = fact.get("gone") {
        song.remove(&text(&gone["id"]));
    } else {
        let record = song.get_mut(&text(&fact["set"])).expect("it's there");
        let field = text(&fact["field"]);
        let (holds, field) = match field.strip_prefix("set.") {
            Some(setting) => (&mut record["set"], setting),
            None => (record, field.as_str()),
        };
        match fact.get("now") {
            Some(now) => holds[field] = now.clone(),
            None => drop(holds.as_object_mut().expect("fields").remove(field)),
        }
    }
}

fn text(value: &Value) -> String {
    value.as_str().expect("it's text").into()
}

/// What something new is called now.
fn new(change: &Value, name: &str) -> String {
    text(&change["answer"]["ids"][name])
}

/// The first that has both of these.
fn find(song: &Song, has: [(&str, &str); 2]) -> String {
    let is = |one: &Value| has.iter().all(|(field, holds)| one[*field] == **holds);
    let found = song.iter().find(|(_, one)| is(one));
    found.unwrap_or_else(|| panic!("no {has:?}")).0.clone()
}

/// What each thing in this rack is, in the order of the alphabet.
fn inside(song: &Song, rack: &str) -> Vec<String> {
    let all = song.values().filter(|one| one["rack"] == *rack);
    let mut all: Vec<String> = all.map(|one| text(&one["is"])).collect();
    all.sort();
    all
}

/// Whether the sound goes right from each of these to the next.
fn goes(song: &Song, way: &[&String]) -> bool {
    way.windows(2).all(|ends| {
        let is = |one: &Value| one["from"] == **ends[0] && one["to"] == **ends[1];
        song.values().any(is)
    })
}

/// The Bass's Notes box goes through a Chorus, which has automation in the clip there, and an EQ. The first two are the rack.
#[test]
fn a_window_does_everything_with_a_rack_and_an_agent_makes_none() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let mut desk = Desk::opens(&dawai, &place);
    let bass = find(&desk.song, [("kind", "track"), ("name", "Bass")]);
    let tune = find(&desk.song, [("kind", "track"), ("name", "Tune")]);
    let notes = find(&desk.song, [("is", "notes"), ("in", &bass)]);
    let other = find(&desk.song, [("is", "notes"), ("in", &tune)]);
    let saw = find(&desk.song, [("is", "saw"), ("in", &notes)]);
    let clip = find(&desk.song, [("kind", "clip"), ("in", &bass)]);
    let point = json!({"at": 0, "value": 25.0, "then": "hold"});
    let made = desk.changes(edit(json!([
        {"do": "add_node", "as": "?chorus", "is": "chorus", "in": bass},
        {"do": "add_node", "as": "?eq", "is": "eq", "in": bass},
        {"do": "put_points", "as": "?curve", "in": clip, "node": "?chorus", "setting": "mix", "points": [point]},
    ])));
    let [chorus, eq, curve] = ["?chorus", "?eq", "?curve"].map(|name| new(&made, name));
    let ungrouped = desk.song.clone();

    let group = json!({"do": "group", "as": "?rack", "nodes": [notes, chorus], "name": "Growl"});
    let (song, change) = desk.tries(group.clone());
    let rack = new(&change, "?rack");
    let is = json!({"id": rack, "kind": "rack", "in": bass, "name": "Growl"});
    assert_eq!(song[&rack], is);
    assert_eq!(inside(&song, &rack), ["chorus", "notes"]);
    assert_eq!(song[&notes]["rack"], *rack);
    let rack = new(&desk.changes(edit(json!([group]))), "?rack");

    let add = json!({"do": "add_macro", "as": "?macro", "in": rack});
    let (song, change) = desk.tries(add.clone());
    assert_eq!(song[&new(&change, "?macro")]["name"], "Macro");
    assert_eq!(inside(&song, &rack), ["chorus", "macro", "notes"]);
    let knob = new(&desk.changes(edit(json!([add]))), "?macro");
    let (song, _) = desk.tries(json!({"set": rack, "field": "name", "now": "Low"}));
    assert_eq!(song[&rack]["name"], "Low");
    let (song, _) = desk.tries(json!({"set": knob, "field": "pinned", "now": true}));
    assert_eq!(song[&knob]["pinned"], true);

    let switch = |on: bool| json!({"do": "switch_rack", "id": rack, "on": on});
    let (song, _) = desk.tries(switch(false));
    assert_eq!(song[&rack]["on"], false);
    assert_eq!(song[&chorus]["on"], true, "its own switch stays");
    desk.has(switch(true));
    let off = desk.changes(edit(json!([switch(false)])));
    desk.has(switch(false));
    desk.undoes(&off);

    // Last in the rack is between the Chorus and the EQ.
    let step = json!({"do": "add_node", "as": "?new", "is": "width", "in": rack});
    let (song, change) = desk.tries(step);
    assert_eq!(inside(&song, &rack), ["chorus", "macro", "notes", "width"]);
    assert!(goes(&song, &[&notes, &chorus, &new(&change, "?new"), &eq]));
    assert!(!goes(&song, &[&chorus, &eq]));
    let (song, _) = desk.tries(json!({"do": "move_node", "id": eq, "in": rack}));
    assert_eq!(inside(&song, &rack), ["chorus", "eq", "macro", "notes"]);
    assert!(goes(&song, &[&notes, &chorus, &eq]));
    let step = json!({"do": "copy_node", "as": "?new", "id": chorus, "in": rack});
    let (song, change) = desk.tries(step);
    let copy = new(&change, "?new");
    assert_eq!(song[&copy]["name"], "Chorus 2");
    assert_eq!(song[&copy]["rack"], *rack);
    assert!(goes(&song, &[&notes, &chorus, &copy, &eq]));

    let (song, change) = desk.tries(json!({"do": "copy_rack", "as": "?new", "id": rack}));
    let copy = new(&change, "?new");
    assert_eq!(song[&copy]["name"], "Growl 2");
    assert_eq!(song[&copy]["in"], *bass);
    assert_eq!(inside(&song, &copy), inside(&song, &rack));
    let second = find(&song, [("is", "chorus"), ("rack", &copy)]);
    assert!(goes(&song, &[&second, &eq]) && goes(&song, &[&chorus, &eq]));

    // The Tune has a sound with the same names, and the Bass keeps its clip.
    let (song, change) = desk.tries(json!({"do": "move_rack", "id": rack, "in": tune}));
    for id in [&rack, &notes, &chorus, &knob] {
        assert_eq!(song[id]["in"], *tune, "{id}");
    }
    assert_eq!(inside(&song, &rack), ["chorus", "macro", "notes"]);
    let names = [&notes, &saw, &chorus].map(|id| text(&song[id]["name"]));
    assert_eq!(names, ["notes 2", "saw 2", "Chorus"]);
    let outcome = &change["answer"]["outcome"];
    assert_eq!(outcome["cleared"], json!([{"id": curve}]), "{change}");
    assert!(!song.contains_key(&curve));
    let level = |song: &Song| song[&saw]["set"]["level"].as_f64().expect("a level");
    let by = level(&desk.song) - level(&song);
    assert!(by > 0.0, "{change}");
    let told = &outcome["turned_down"][0];
    assert_eq!(told["id"], *rack, "{change}");
    let told = told["by"].as_f64().expect("a number");
    assert!((told - by).abs() < 1e-6, "{by}: {change}");

    let (song, _) = desk.tries(json!({"do": "take_out_rack", "id": rack}));
    let all = [&rack, &notes, &saw, &chorus, &knob];
    assert!(all.iter().all(|id| !song.contains_key(*id)) && song.contains_key(&eq));
    // The macro moved nothing, so it goes too.
    let (song, _) = desk.tries(json!({"do": "ungroup", "id": rack}));
    assert!(song == ungrouped, "{song:?}");

    let apart = json!({"do": "group", "nodes": [eq, other]});
    let across = json!({"do": "copy_node", "id": other, "in": rack});
    let apart_is = "A rack is on one track, and this is on another than the first";
    let across_is = "A copy goes in a rack on its own track";
    for (step, id, wrong) in [(apart, &other, apart_is), (across, &rack, across_is)] {
        let no = desk.asks(edit(json!([step])));
        assert_eq!(no["is"], "refused", "{no}");
        assert_eq!(no["wrong"], wrong);
        assert_eq!(no["id"], *id);
    }
    let agent = Agent::joins(&place, &dawai);
    let adds = json!({"add": "rack", "to": "bass", "name": "Mine"});
    let groups = json!({"do": "group", "nodes": [eq], "name": "Mine"});
    for (step, why) in [
        (adds, "Only a saved rack can be added"),
        (groups, "doesn't say what to do"),
    ] {
        let said = agent.refused("edit", json!({"steps": [step]}));
        assert!(said.contains(why), "{said}");
    }
    // Whoever comes now is sent the same song: all that was undone is gone, and the only rack is the window's.
    let whole = Desk::opens(&dawai, &place).song;
    assert!(whole == desk.song, "{whole:?}\nisn't\n{:?}", desk.song);
}

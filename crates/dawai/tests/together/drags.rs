//! A person moves several knobs and volumes in one drag (#1864), over a window's connection as the app does, with a second window
//! that listens or takes one of them.
use super::agent::{Agent, person, song};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};

/// A beat of test song 1, which has 91 in a minute.
const BEAT: u32 = 31_648;

/// Test song 1 with two windows on it, going round its music.
struct Try {
    place: Place,
    dawai: Dawai,
    one: Window,
    two: Window,
    /// The level of Bass and that of Tune, and the filter on Bass.
    all: [Value; 3],
}

/// Asks for something, and gives its answer: the change that it's in, or what was said.
fn does(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    window.until(ask).pop().expect("an answer")
}

/// The next message of this sort. Other news can come before it.
fn next(window: &mut Window, is: &str) -> Value {
    let all = std::iter::from_fn(|| window.hear());
    let mut all = all.map(|mut one| (one["is"] == is).then(|| one[is].take()));
    all.find_map(|one| one).expect("it's told")
}

/// What a change set, as a node, a field and a number.
fn set_by(change: &Value) -> Vec<(Value, Value, f64)> {
    let did = change["did"].as_array().expect("facts").iter();
    let each = did.map(|fact| {
        let now = fact["now"].as_f64().unwrap_or(f64::NAN);
        (fact["set"].clone(), fact["field"].clone(), now)
    });
    each.collect()
}

fn tried() -> Try {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (mut one, records) = person(&dawai, &place);
    let (two, _) = person(&dawai, &place);
    let records = records.as_array().expect("records");
    let named = |name: &str| {
        let found = (records.iter()).find(|one| one["kind"] == "track" && one["name"] == name);
        found.expect("a track")["id"].clone()
    };
    let level = |track: &str| {
        let track = named(track);
        let is_its =
            |one: &&Value| one["is"] == "level" && one["own"] == true && one["in"] == track;
        records.iter().find(is_its).expect("a level")["id"].clone()
    };
    let filter = records.iter().find(|one| one["is"] == "filter");
    let all = [
        level("Bass"),
        level("Tune"),
        filter.expect("a filter")["id"].clone(),
    ];
    does(&mut one, json!({"is": "loop", "from": 0, "to": 8}));
    does(&mut one, json!({"is": "play"}));
    dawai.does(&json!({"do": "go on", "samples": BEAT}).to_string());
    Try {
        place,
        dawai,
        one,
        two,
        all,
    }
}

impl Try {
    /// All three, or those of them that are named, each with its number.
    fn to(&self, bass: f64, tune: f64, cutoff: f64) -> Value {
        let [a, b, c] = &self.all;
        json!([
            {"set": a, "field": "set.level", "now": bass},
            {"set": b, "field": "set.level", "now": tune},
            {"set": c, "field": "set.cutoff", "now": cutoff},
        ])
    }

    fn drag(&mut self, is: &str, all: &Value) -> Value {
        does(
            &mut self.one,
            json!({"is": is, "group": "drag", "all": all}),
        )
    }

    /// The other window's hand on the level of Tune.
    fn takes_tune(&mut self, is: &str, db: f64) -> Value {
        let all = json!([{"set": self.all[1], "field": "set.level", "now": db}]);
        does(
            &mut self.two,
            json!({"is": is, "group": "drag", "all": all}),
        )
    }

    /// Where the hands have what's held, as the second window is told.
    fn held(&mut self) -> Vec<(Value, f64)> {
        let moved = next(&mut self.two, "moved");
        let all = moved.as_array().expect("a list").iter();
        let all = all.map(|one| (one["set"].clone(), one["now"].as_f64().expect("a number")));
        all.collect()
    }

    fn loudest(&mut self, samples: u32) -> f64 {
        let said = json!({"do": "go on", "samples": samples}).to_string();
        self.dawai.does(&said)["loudest"]
            .as_f64()
            .expect("a number")
    }

    fn song(&self) -> Value {
        song(&self.dawai, &self.place)
    }
}

#[test]
fn several_settings_move_in_one_drag_and_are_one_change() {
    let mut t = tried();
    let new = t.song();
    let full = t.loudest(4 * BEAT);
    assert!(full > 0.01, "{full}");

    let quiet = t.to(-60.0, -60.0, 500.0);
    assert_eq!(t.drag("turn", &quiet)["is"], "answer");
    let mut held = t.held();
    held.sort_by_key(|(id, _)| t.all.iter().position(|one| one == id));
    let [a, b, c] = t.all.clone();
    assert_eq!(
        held,
        [(a.clone(), -60.0), (b.clone(), -60.0), (c.clone(), 500.0)]
    );
    t.loudest(BEAT);
    let faded = t.loudest(4 * BEAT);
    assert!(faded < full / 100.0, "{faded}, of {full}");
    assert_eq!(t.song(), new, "it's no edit yet");

    // Escape puts all of it back.
    let back = json!([
        {"set": a, "field": "set.level"},
        {"set": b, "field": "set.level"},
        {"set": c, "field": "set.cutoff"},
    ]);
    let given_up = json!({"is": "let_go", "group": "drag", "all": back, "back": true});
    assert_eq!(does(&mut t.one, given_up)["is"], "answer");
    t.loudest(BEAT);
    let again = t.loudest(4 * BEAT);
    assert!(again > full / 2.0, "{again}, of {full}");
    assert_eq!(t.song(), new);

    let first = t.to(-20.0, -10.0, 700.0);
    t.drag("turn", &first);
    let last = t.to(-21.0, -11.0, 800.0);
    let let_go = t.drag("let_go", &last);
    let made = &let_go["change"];
    assert_eq!(
        made["title"], "changed 3 settings on Bass and Tune",
        "{made}"
    );
    let sets = set_by(made);
    assert_eq!(sets.len(), 3, "{sets:?}");
    for one in [
        (a, "set.level".into(), -21.0),
        (b, "set.level".into(), -11.0),
        (c, "set.cutoff".into(), 800.0),
    ] {
        assert!(sets.contains(&one), "{one:?} in {sets:?}");
    }
    let undone = does(&mut t.one, json!({"is": "undo", "number": made["edit"]}));
    assert_eq!(undone["is"], "change", "{undone}");
    assert_eq!(t.song(), new, "one undo takes all of it back");
    t.dawai.stops("TERM");
}

#[test]
fn two_volumes_are_named_in_the_title() {
    let mut t = tried();
    let all = t.to(-6.0, -3.0, 0.0);
    let two = json!([all[0], all[1]]);
    t.drag("turn", &two);
    let title = t.drag("let_go", &two)["change"]["title"].clone();
    assert_eq!(title, "changed 2 levels: Bass and Tune");
    let mut pans = two;
    for one in pans.as_array_mut().expect("a list") {
        one["field"] = "set.pan".into();
    }
    t.drag("turn", &pans);
    let title = t.drag("let_go", &pans)["change"]["title"].clone();
    assert_eq!(title, "changed 2 pans: Bass and Tune");
    t.dawai.stops("TERM");
}

/// The rest of the drag goes on, and leaves that one where the other hand has it, whether it lets go or gives up.
#[test]
fn what_another_window_takes_is_no_part_of_the_drag_any_more() {
    for back in [false, true] {
        let mut t = tried();
        let [a, b, c] = t.all.clone();
        let first = t.to(-20.0, -10.0, 700.0);
        t.drag("turn", &first);
        t.takes_tune("turn", -40.0);
        // It goes on moving, and names all of them, as a window does.
        let on = t.to(-21.0, -11.0, 800.0);
        assert_eq!(t.drag("turn", &on)["is"], "answer");
        // What the second window is told last before the answer to something it asks.
        let ask = t.two.asks(json!({"is": "record", "set": "no"}));
        let told = t.two.until(ask);
        let moved = told.iter().rfind(|one| one["is"] == "moved");
        let moved = moved.expect("it's told")["moved"].clone();
        let mut all = moved.as_array().expect("a list").iter();
        let tune = all.find(|one| one["set"] == b).expect("it's held");
        assert_eq!(tune["now"], -40.0, "{moved}");

        let mut ends = json!({"is": "let_go", "group": "drag", "all": on});
        if back {
            ends["back"] = true.into();
        }
        let answer = does(&mut t.one, ends);
        if back {
            assert_eq!(answer["is"], "answer", "{answer}");
        } else {
            let sets = set_by(&answer["change"]);
            assert_eq!(sets.len(), 2, "{sets:?}");
            assert!(sets.contains(&(a, "set.level".into(), -21.0)));
            assert!(sets.contains(&(c, "set.cutoff".into(), 800.0)));
        }
        let let_go = t.takes_tune("let_go", -40.0);
        assert_eq!(set_by(&let_go["change"]), [(b, "set.level".into(), -40.0)]);
        t.dawai.stops("TERM");
    }
}

#[test]
fn a_window_that_goes_in_the_middle_leaves_all_of_it_in_one_change() {
    let mut t = tried();
    let new = t.song();
    let to = t.to(-20.0, -10.0, 700.0);
    t.drag("turn", &to);
    t.one.close();
    let made = next(&mut t.two, "change");
    assert_eq!(set_by(&made).len(), 3, "{made}");
    does(&mut t.two, json!({"is": "undo", "number": made["edit"]}));
    assert_eq!(t.song(), new, "there was no other");
    t.dawai.stops("TERM");
}

#[test]
fn a_recorded_drag_is_one_change_of_automation() {
    let mut t = tried();
    let new = t.song();
    does(&mut t.one, json!({"is": "record", "set": "on"}));
    let to = t.to(-20.0, -10.0, 700.0);
    t.drag("turn", &to);
    t.loudest(BEAT);
    let to = t.to(-30.0, -15.0, 900.0);
    t.drag("turn", &to);
    t.loudest(BEAT);
    let made = t.drag("let_go", &to)["change"].clone();
    let did = made["did"].as_array().expect("facts");
    let curves = did.iter().filter(|fact| fact["made"]["kind"] == "curve");
    assert_eq!(curves.count(), 3, "{made}");
    assert!(did.iter().all(|fact| fact.get("made").is_some()), "{made}");
    does(&mut t.one, json!({"is": "undo", "number": made["edit"]}));
    assert_eq!(t.song(), new);
    t.dawai.stops("TERM");
}

/// A device that an agent adds at a later bar isn't heard yet, so nothing of it can be recorded.
#[test]
fn what_cant_be_recorded_is_a_second_change() {
    let mut t = tried();
    let juniper = Agent::joins(&t.place, &t.dawai);
    let add = json!({"add": "node", "is": "filter", "name": "Late", "to": "tune"});
    juniper.does("edit", json!({"steps": [add], "when": "bar 40"}));
    let song = t.song();
    let mut all = song.as_array().expect("records").iter();
    let late = all.find(|one| one["name"] == "Late").expect("it's there");
    does(&mut t.one, json!({"is": "record", "set": "on"}));
    let both = json!([
        {"set": t.all[0], "field": "set.level", "now": -20},
        {"set": late["id"], "field": "set.cutoff", "now": 900},
    ]);
    t.drag("turn", &both);
    t.loudest(BEAT);
    let ask = (t.one).asks(json!({"is": "let_go", "group": "drag", "all": both}));
    let mut told = t.one.until(ask);
    told.retain(|one| one["is"] == "change");
    let [recorded, set] = &told[..] else {
        panic!("two changes, and not {told:?}");
    };
    let of = |change: &Value| change["change"]["did"].to_string();
    assert!(of(recorded).contains("curve") && !of(recorded).contains("set.cutoff"));
    assert!(of(set).contains("set.cutoff") && !of(set).contains("curve"));
    assert_eq!(set["answer"]["ask"], ask);
    t.dawai.stops("TERM");
}

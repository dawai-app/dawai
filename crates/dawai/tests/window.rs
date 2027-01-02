//! The app's window, connected to a real copy of the program.
mod common;

use common::{Dawai, Place, both};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

#[path = "common/agent.rs"]
mod agent;
use agent::Agent;

fn secret(place: &Place) -> String {
    common::window_secret(&place.at("data"))
}

#[test]
fn a_window_sees_the_song_changes_it_and_plays_it() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = window.greet(&secret, None);
    assert_eq!(whole["song"][0]["name"], "Test song 1");
    assert_eq!(whole["saving"], json!({"saving": "never"}));
    let all = whole["song"].as_array().unwrap();
    let is = |one: &&Value, is: &str| one["is"] == is && one.get("own").is_none();
    let filter = all
        .iter()
        .find(|one| is(one, "filter"))
        .expect("it has one");

    let ask = window.asks(json!({"is": "play"}));
    let playing = window.plays(ask);
    assert_eq!(playing["playback"]["unheard"], false);
    let turn = playing["playback"]["turn"].as_u64().unwrap();
    // A name can't be heard, so that isn't news about what's heard.
    let steps = json!([{"set": filter["id"], "field": "name", "now": "Dark"}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let all = window.until(ask);
    assert!(all.iter().all(|m| m["is"] != "playback"), "{all:?}");
    // JavaScript writes 900.0 like this.
    let steps = json!([{"set": filter["id"], "field": "set.cutoff", "now": 900}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let all = window.until(ask);
    let change = &all.last().unwrap()["change"];
    assert_eq!(change["did"][0]["now"], 900.0);
    let title = change["title"].as_str().unwrap();
    assert!(title.contains(" to 900"), "{title}");
    // It's heard at once, so no window says that it's only heard from the next Play.
    assert!(all.iter().all(|m| m["is"] != "playback"), "{all:?}");

    // The song goes on, and is where it was when it's paused.
    dawai.does(r#"{"do":"go on","samples":48000}"#);
    let ask = window.asks(json!({"is": "pause"}));
    let paused = window.plays(ask);
    assert_eq!(paused["playback"]["turn"], turn + 1);
    let at = paused["playback"]["place"]["at"].as_f64().unwrap();
    assert!((at - 91.0 / 60.0).abs() < 0.01, "{at}");
    let ask = window.asks(json!({"is": "play"}));
    assert_eq!(window.plays(ask)["playback"]["unheard"], false);

    dawai.stops("TERM");
    window.hears("stopping");
    assert_eq!(window.hear(), None);
}

/// The strip above the song counts down to these. At each bar line there's another one to come, also where the song goes back.
#[test]
fn while_it_plays_a_window_is_told_the_next_bars_at_every_bar() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    window.greet(&secret, None);
    let ask = window.asks(json!({"is": "loop", "from": 0, "to": 8}));
    window.until(ask);
    let ask = window.asks(json!({"is": "play"}));
    window.plays(ask);
    let mut firsts = vec![];
    for _ in 0..8 {
        // A little over half a bar, at 91 beats a minute.
        dawai.does(r#"{"do":"go on","samples":70000}"#);
        let ask = window.asks(json!({"is": "loop", "from": 0, "to": 8}));
        for said in window.until(ask).iter().filter(|m| m["is"] == "bars") {
            let first = said["bars"][0]["bar"].as_i64().unwrap();
            if firsts.last() != Some(&first) {
                firsts.push(first);
            }
        }
    }
    assert_eq!(firsts, [2, 1, 2, 1, 2]);
}

/// The playhead moves by these. They have a connection of their own, so that a whole song never holds them up.
#[test]
fn while_it_plays_a_window_is_told_where() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, _) = window.greet(&secret, None);
    let mut places = Window::at(dawai.window, None).expect("it's let in");
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": name}));
    let ask = window.asks(json!({"is": "play"}));
    let turn = window.plays(ask)["playback"]["turn"].clone();
    let first = places.hears("place");
    assert_eq!(
        (&first["turn"], &first["place"]["at"]),
        (&turn, &json!(0.0))
    );
    dawai.does(r#"{"do":"go on","samples":48000}"#);
    let at = |place: &Value| place["place"]["at"].as_f64().unwrap();
    // One can have been on its way already.
    let moved = (0..100)
        .map(|_| places.hears("place"))
        .find(|p| at(p) > 0.0);
    let moved = moved.expect("it moves");
    assert!((at(&moved) - 91.0 / 60.0).abs() < 0.01, "{moved}");
    // What has been played since has some sound in it.
    let is_loud = |place: &Value| !place["levels"].as_object().unwrap().is_empty();
    assert!(is_loud(&moved), "{moved}");
    // Paused, `playback` says exactly where it is. Nothing more comes but how it falls silent, once.
    let ask = window.asks(json!({"is": "pause"}));
    let paused = window.plays(ask);
    assert_eq!(paused["playback"]["place"], moved["place"]);
    let still = &paused["playback"]["turn"];
    // A window only gets the newest place, so the next Play could take the place of this one if it isn't awaited.
    let mut told = (0..100).map(|_| places.hears("place"));
    let silent = told.find(|place| !is_loud(place));
    let silent = silent.expect("it falls silent");
    assert_eq!(silent["place"], paused["playback"]["place"]);
    for _ in 0..10 {
        let ask = window.asks(json!({"is": "pause"}));
        window.until(ask); // so there's time for one to come
    }
    let ask = window.asks(json!({"is": "play"}));
    let again = window.plays(ask)["playback"]["turn"].clone();
    assert_ne!(&again, still);
    // On a slow computer it's silent before the pause, and more of those can still be on their way.
    let mut next = (0..100).map(|_| places.hears("place"));
    let next = next.find(|place| place["turn"] != turn);
    assert_eq!(next.expect("it plays")["turn"], again);

    // A window nobody knows is told nothing.
    let mut nobody = Window::at(dawai.window, None).expect("it's let in");
    nobody.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": "w9"}));
    assert_eq!(nobody.hear(), None);
    dawai.stops("TERM");
}

/// A short kick on every other beat turns a sound down that goes on all the time.
#[test]
fn a_window_sees_a_compressor_work_with_the_kick_and_at_rest_once_the_song_stops() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let agent = Agent::joins(&place, &dawai);
    let saw = json!([{"is": "saw"}]);
    let steps = json!([
        {"add": "track", "name": "Thump"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "thump", "inside": saw},
        {"add": "clip", "to": "thump", "name": "Beat", "at": "1|1", "loop": "1 bar", "for": "8 bars",
            "notes": "1|1 C2 0.25\n1|3 C2 0.25"},
        {"add": "track", "name": "Pad"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "pad", "inside": saw},
        {"add": "node", "is": "compressor", "to": "pad", "set": {"threshold": "-50 dB", "ratio": "20:1", "attack": "1 ms",
            "release": "30 ms"}},
        {"add": "clip", "to": "pad", "name": "Long", "at": "1|1", "loop": "1 bar", "for": "8 bars", "notes": "1|1 C3 4"},
        {"connect": "thump", "to": "pad/compressor.trigger"},
    ]);
    agent.does("edit", json!({"steps": steps}));

    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, whole) = window.greet(&secret, None);
    let mut places = Window::at(dawai.window, None).expect("it's let in");
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": name}));
    let mut all = whole["song"].as_array().unwrap().iter();
    let node = all.find(|one| one["is"] == "compressor").expect("made");
    let node = node["id"].as_str().unwrap();
    // One that isn't there and one that shows nothing are passed over.
    window.say(&json!({"is": "watches", "nodes": ["n99999", node]}));
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);

    let at = |told: &Value| told["place"]["at"].as_f64().unwrap();
    let most = |told: &Value| told["readings"][node]["turned_down"][1].as_f64();
    let (mut on, mut between) = (0.0f64, 0.0f64);
    let mut last = 0.0;
    while last < 9.4 {
        // About a fortieth of a beat. Each is awaited, because a window only gets the newest.
        dawai.does(r#"{"do":"go on","samples":800}"#);
        let told = std::iter::repeat_with(|| places.hears("place")).find(|told| at(told) > last);
        let told = told.unwrap();
        last = at(&told);
        // The kick is on 0, 2, 4 and so on.
        match (last % 2.0, most(&told)) {
            (0.1..0.2, Some(down)) => on = on.max(down),
            (1.2..1.9, Some(down)) => between = between.max(down),
            (_, None) => assert!(last < 0.1, "nothing at {last}: {told}"),
            _ => {}
        }
    }
    println!("{on} dB on the kick, {between} dB between two");
    assert!(on > 10.0 && between < 0.5, "{on}, {between}");

    // It's paused right on a kick.
    while last < 10.1 {
        dawai.does(r#"{"do":"go on","samples":800}"#);
        let told = std::iter::repeat_with(|| places.hears("place")).find(|told| at(told) > last);
        last = at(&told.unwrap());
    }
    let ask = window.asks(json!({"is": "pause"}));
    window.until(ask);
    dawai.does(r#"{"do":"go on","samples":96000}"#);
    let silent = |told: &Value| told["levels"].as_object().unwrap().is_empty();
    let told = std::iter::repeat_with(|| places.hears("place")).find(silent);
    assert_eq!(told.unwrap()["readings"], json!({}));
    dawai.stops("TERM");
}

/// A macro moves a filter and an LFO moves a track's level, from before the first Play until after the player is gone.
#[test]
fn a_window_sees_where_cables_have_a_knob_while_it_plays_and_while_it_stands_still() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let agent = Agent::joins(&place, &dawai);
    let steps = json!([
        {"add": "macro", "name": "Energy"},
        {"add": "track", "name": "Pad"},
        {"add": "node", "is": "notes", "name": "Voice", "to": "pad", "inside": [{"is": "saw"}]},
        {"add": "node", "is": "filter", "name": "Sweep", "to": "pad", "set": {"cutoff": "500 Hz"}},
        {"add": "node", "is": "lfo", "name": "Wobble", "to": "pad", "set": {"cycle": "1 beat"}},
        {"add": "clip", "to": "pad", "name": "Long", "at": "1|1", "loop": "1 bar", "for": "8 bars", "notes": "1|1 C3 4"},
        {"connect": "energy", "to": "pad/sweep.cutoff", "by": "+24 st"},
        {"connect": "pad/wobble", "to": "pad.level", "by": "+6 dB"},
        {"set": {"pad.level": "-20 dB"}},
    ]);
    agent.does("edit", json!({"steps": steps}));
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, whole) = window.greet(&secret, None);
    let mut places = Window::at(dawai.window, None).expect("it's let in");
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": name}));
    let all = whole["song"].as_array().unwrap();
    let find = |is: &dyn Fn(&Value) -> bool| {
        let one = all.iter().find(|one| is(one)).expect("it's there");
        one["id"].as_str().unwrap().to_string()
    };
    let pad = find(&|one| one["name"] == "Pad");
    let level = find(&|one| one["is"] == "level" && one["in"] == *pad && one.get("own").is_some());
    let filter = find(&|one| one["name"] == "Sweep");
    let energy = find(&|one| one["name"] == "Energy");
    let [level, filter, energy] = [&level, &filter, &energy].map(|id| id.as_str());
    window.say(&json!({"is": "watches", "nodes": [filter, level]}));
    let span = |told: &Value, node: &str, id: &str| {
        let ends = told["swings"][node][id].as_array()?;
        Some([ends[0].as_f64()?, ends[1].as_f64()?])
    };
    // The next one that says so. Whatever is wrong in between has to be right in the end.
    let until = |places: &mut Window, is: &dyn Fn(&Value) -> bool| {
        let mut told = (0..200).map(|_| places.hears("place"));
        told.find(|told| is(told)).expect("it's told")
    };
    let cutoff = |hz: f64| move |told: &Value| span(told, filter, "cutoff") == Some([hz; 2]);
    let turn = |window: &mut Window, is: &str, node: &str, field: &str, now: f64| {
        let all = json!([{"set": node, "field": field, "now": now}]);
        let ask = window.asks(json!({"is": is, "group": format!("{node} {field}"), "all": all}));
        window.until(ask);
    };

    // Before the first Play, and before the hand lets go. Nobody knows yet where the LFO has the level.
    let told = until(&mut places, &cutoff(500.0));
    assert_eq!(span(&told, level, "level"), None, "{told}");
    turn(&mut window, "turn", energy, "set.value", 50.0);
    until(&mut places, &cutoff(1_000.0));
    turn(&mut window, "let_go", energy, "set.value", 50.0);

    // The engine says the same as soon as it plays. The level goes up and down over what it's set to.
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    let at = |told: &Value| told["place"]["at"].as_f64().unwrap();
    let mut last = 0.0;
    let mut sways = |dawai: &mut Dawai, places: &mut Window, times: usize| {
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for _ in 0..times {
            dawai.does(r#"{"do":"go on","samples":1600}"#);
            let told = until(places, &|told| {
                at(told) > last && told.get("swings").is_some()
            });
            last = at(&told);
            assert!(cutoff(1_000.0)(&told), "{told}");
            assert!(told["moving"].get(level).is_none(), "{told}");
            let [least, most] = span(&told, level, "level").expect("it's known now");
            (low, high) = (low.min(least), high.max(most));
        }
        (low, high)
    };
    let (low, high) = sways(&mut dawai, &mut places, 25);
    assert!(
        (-26.1..-25.5).contains(&low) && (-14.5..-13.9).contains(&high),
        "{low} to {high}"
    );
    // A hand takes the same knob while it's recorded. What's recorded is where the hand was, without the LFO.
    let ask = window.asks(json!({"is": "record", "set": "on"}));
    window.until(ask);
    turn(&mut window, "turn", level, "set.level", -30.0);
    sways(&mut dawai, &mut places, 2);
    let (low, high) = sways(&mut dawai, &mut places, 25);
    assert!(
        (-36.1..-35.5).contains(&low) && (-24.5..-23.9).contains(&high),
        "{low} to {high}"
    );
    let all = json!([{"set": level, "field": "set.level", "now": -30}]);
    let group = format!("{level} set.level");
    let ask = window.asks(json!({"is": "let_go", "group": group, "all": all}));
    let said = window.until(ask);
    let made = said
        .iter()
        .flat_map(|one| one["change"]["did"].as_array().into_iter().flatten());
    let points: Vec<f64> = made
        .filter_map(|fact| fact["made"]["value"].as_f64())
        .collect();
    assert!(points.contains(&-30.0) && points.iter().all(|x| *x == -30.0 || *x == -20.0));
    let ask = window.asks(json!({"is": "record", "set": "off"}));
    window.until(ask);

    // It stands still, and then the player is gone too. The LFO's knob stays, and the macro still moves its own.
    let ask = window.asks(json!({"is": "pause"}));
    window.until(ask);
    let mut stands = None;
    for _ in 0..4 {
        // Pressing something makes one come each time.
        dawai.does(r#"{"do":"go on","samples":9600}"#);
        turn(&mut window, "turn", energy, "set.value", 25.0);
        turn(&mut window, "turn", energy, "set.value", 50.0);
        let told = until(&mut places, &cutoff(1_000.0));
        stands = span(&told, level, "level");
    }
    let stands = stands.expect("it stays");
    assert_eq!(stands[0], stands[1]);
    turn(&mut window, "turn", energy, "set.value", 0.0);
    let told = until(&mut places, &cutoff(500.0));
    assert_eq!(span(&told, level, "level"), Some(stands));
    // Its cable is taken off, and nothing old stays.
    let cable = json!([{"disconnect": "pad/wobble", "from": "pad.level"}]);
    agent.does("look", json!({"at": ["Pad"]}));
    agent.does("edit", json!({"steps": cable}));
    let told = until(&mut places, &|told| span(told, level, "level").is_none());
    assert_eq!(span(&told, filter, "cutoff"), Some([500.0; 2]));
    // One that's switched off is nowhere, as while it plays.
    let off = json!([{"set": filter, "field": "on", "now": false}]);
    let ask = window.asks(json!({"is": "edit", "steps": off}));
    window.until(ask);
    until(&mut places, &|told| {
        told.get("swings").is_some() && span(told, filter, "cutoff").is_none()
    });
    dawai.stops("TERM");
}

/// Paused, nothing sounds and nothing moves. A window still has to know where a curve has a knob, or a hand would begin elsewhere.
#[test]
fn a_window_is_told_where_a_curve_has_a_knob_also_while_its_paused() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let listens = || {
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let (hello, whole) = window.greet(&secret, None);
        let mut places = Window::at(dawai.window, None).expect("it's let in");
        let name = &hello["window"];
        places.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": name}));
        (window, places, whole)
    };
    let (mut window, mut places, whole) = listens();
    let all = whole["song"].as_array().unwrap();
    let filter = all
        .iter()
        .find(|one| one["is"] == "filter")
        .expect("it has one");
    let node = filter["id"].as_str().unwrap().to_string();
    let point = |id: &str, at: f64, value: f64| json!({"make": {"id": id, "kind": "point", "in": "?curve", "at": at, "value": value, "then": "line"}});
    let steps = json!([
        {"make": {"id": "?curve", "kind": "curve", "node": node, "setting": "cutoff"}},
        point("?a", 0.0, 200.0),
        point("?b", 8.0, 3_200.0),
    ]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    window.until(ask);
    // One can be on its way from before.
    let hears = |places: &mut Window, hz: f64| {
        let is = |place: &Value| place["moving"][&node]["cutoff"].as_f64().unwrap_or(0.0);
        let mut told = (0..100).map(|_| places.hears("place"));
        let told = told.find(|place| (is(place) / hz - 1.0).abs() < 0.01);
        let by = &told.unwrap_or_else(|| panic!("{hz}"))["movers"][&node]["cutoff"];
        assert_eq!(*by, json!({"does": "curve"}));
    };
    hears(&mut places, 200.0);
    let ask = window.asks(json!({"is": "jump", "at": 4}));
    window.until(ask);
    hears(&mut places, 800.0);
    // Whoever opens another window is told too, though nothing has changed.
    let (_other, mut later, _) = listens();
    hears(&mut later, 800.0);
    // While it plays it goes on, a beat and a half in a second.
    let ask = window.asks(json!({"is": "play", "going_on": true}));
    window.plays(ask);
    dawai.does(r#"{"do":"go on","samples":48000}"#);
    hears(&mut places, 800.0 * 16_f64.powf(91.0 / 60.0 / 8.0));
    // A hand has it now, so `moved` says where it is.
    let ask = window.asks(
        json!({"is": "turn", "group": "drag 1", "all": [{"set": node, "field": "set.cutoff", "now": 500}]}),
    );
    window.until(ask);
    let mut told = (0..100).map(|_| places.hears("place"));
    assert!(told.any(|place| place["moving"].get(&node).is_none()));
    dawai.stops("TERM");
}

/// An agent's level waits for its bar. The window is told what's heard until then, also one that comes while the song is paused, and
/// once it has landed that's gone.
#[test]
fn a_window_is_told_what_is_heard_while_an_agents_level_waits() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, _) = window.greet(&secret, None);
    let agent = Agent::joins(&place, &dawai);
    let mut places = Window::at(dawai.window, None).expect("it's let in");
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": name}));
    agent.does(
        "edit",
        json!({"steps": [{"set": {"bass.level": "-30 dB", "song.end": "200|1"}}]}),
    );
    let ask = window.asks(json!({"is": "play"}));
    window.plays(ask);
    dawai.does(r#"{"do":"go on","samples":4800}"#);
    agent.does(
        "edit",
        json!({"steps": [{"set": {"bass.level": "0 dB"}}], "when": "4 bars"}),
    );
    let mut news = std::iter::from_fn(|| window.hear());
    let waiting = news.find_map(|news| news["waiting"][0]["number"].as_u64());
    let ask = window.asks(json!({"is": "pause"}));
    window.plays(ask);
    let is = json!({"does": "waits", "next": {"change": waiting, "to": 0.0}});
    let level = |place: &Value| {
        let movers = place["movers"].as_object().unwrap().iter();
        let mut its = movers.filter(|(_, all)| all["level"] == is);
        its.next()
            .map(|(node, _)| place["moving"][node]["level"].clone())
    };
    let mut told = (0..100).map(|_| places.hears("place"));
    assert_eq!(told.find_map(|place| level(&place)), Some(json!(-30.0)));
    let ask = window.asks(json!({"is": "play", "going_on": true}));
    window.plays(ask);
    dawai.does(r#"{"do":"go on","samples":1000000}"#);
    let mut told = (0..100).map(|_| places.hears("place"));
    assert!(told.any(|place| level(&place).is_none()));
    dawai.stops("TERM");
}

/// An agent's Mute waits for its bar, and a person presses Mute: the song has that already, and it's heard at once. Until then the
/// window is told what's heard and what waits, also while the song is paused.
#[test]
fn a_person_mutes_what_an_agent_is_to_mute_later() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, whole) = window.greet(&secret, None);
    let all = whole["song"].as_array().unwrap();
    let bass = all
        .iter()
        .find(|one| one["kind"] == "track" && one["name"] == "Bass");
    let bass = &bass.expect("it's there")["id"];
    let mutes = all.iter().filter(|one| one["is"] == "mute");
    let (its, others): (Vec<_>, Vec<_>) = mutes.partition(|one| one["in"] == *bass);
    let [mute] = &its[..] else { panic!("{its:?}") };
    let mute = mute["id"].as_str().unwrap();
    let press = |window: &mut Window, node: &str| {
        let steps = json!([{"set": node, "field": "set.mute", "now": true}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let answer = window.until(ask).pop().expect("an answer");
        answer["change"]["edit"].as_u64().expect("it's a change")
    };
    // So that only the bass is heard.
    for other in others.iter().filter(|one| one["in"] != "main") {
        press(&mut window, other["id"].as_str().unwrap());
    }
    let agent = Agent::joins(&place, &dawai);
    let far = json!([{"set": {"song.end": "200|1"}}]);
    agent.does("edit", json!({"steps": far}));
    let mut places = Window::at(dawai.window, None).expect("it's let in");
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": name}));
    let mut goes_on = |samples: u32| {
        let line = json!({"do": "go on", "samples": samples}).to_string();
        dawai.does(&line)["loudest"].as_f64().unwrap()
    };
    let ask = window.asks(json!({"is": "play"}));
    window.plays(ask);
    goes_on(4_800);
    let steps = json!([{"set": {"bass.mute": "on"}}]);
    let said = agent.does("edit", json!({"steps": steps, "when": "bar 9"}));
    let waits = agent::number(&said);
    let ask = window.asks(json!({"is": "pause"}));
    window.plays(ask);
    let mut is_told = |waits: Value| {
        let mut told = (0..200).map(|_| places.hears("place")["waits"][mute].clone());
        assert!(told.any(|told| told == waits), "{waits}");
    };
    let its = json!({"set.mute": {"is": false, "next": {"change": waits, "to": true}}});
    is_told(its.clone());
    let ask = window.asks(json!({"is": "play"}));
    window.plays(ask);
    assert!(goes_on(48_000) > 0.01, "it's heard until bar 9");

    let edit = press(&mut window, mute);
    goes_on(24_000);
    assert_eq!(goes_on(48_000), 0.0);
    is_told(json!(null));
    let ask = window.asks(json!({"is": "undo", "number": edit}));
    window.until(ask);
    assert!(goes_on(48_000) > 0.01, "it's heard again");
    is_told(its);
    goes_on(1_000_000);
    is_told(json!(null));
    dawai.stops("TERM");
}

/// A second window still shows a track that's going, so it's told where the first one's hand has its level and pan.
#[test]
fn a_window_sees_another_ones_hand_on_a_track_that_goes() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let agent = Agent::joins(&place, &dawai);
    let mut first = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = first.greet(&secret, None);
    let all = whole["song"].as_array().unwrap();
    let level = all
        .iter()
        .find(|one| one["is"] == "level" && one.get("own").is_some() && one["in"] != "main");
    let level = level.expect("a track has one");
    let (node, track) = (level["id"].clone(), level["in"].clone());
    let ask = first.asks(json!({"is": "play"}));
    first.plays(ask);
    // It has to have looked at what somebody else made.
    let named = all
        .iter()
        .find(|one| one["id"] == track)
        .expect("it's there");
    agent.does("look", json!({"at": [named["name"]]}));
    agent.does(
        "edit",
        json!({"steps": [{"remove": track}], "when": "bar 9"}),
    );
    let mut second = Window::at(dawai.window, None).expect("it's let in");
    second.greet(&secret, None);
    // What the second one is told of this node next, whatever else it's told.
    let told = |second: &mut Window, field: &str, on: bool| {
        let mut said = (0..100).map(|_| second.hear().expect("still open"));
        let found = said.find_map(|said| {
            let moved = said["moved"].as_array().filter(|_| said["is"] == "moved")?;
            let one = |one: &&Value| one["set"] == node && one["field"] == field && one["on"] == on;
            moved.iter().find(one).cloned()
        });
        found.unwrap_or_else(|| panic!("it isn't told of a hand that's on: {on}"))
    };
    for (field, now) in [("set.level", -20), ("set.pan", 50)] {
        let group = format!("drag {field}");
        let all = json!([{"set": node, "field": field, "now": now}]);
        let turn = json!({"is": "turn", "all": all, "group": group});
        let ask = first.asks(turn);
        first.until(ask);
        let hand = told(&mut second, field, true);
        assert_eq!(hand["now"].as_f64(), Some(now.into()), "{hand}");
        let let_go = json!({"is": "let_go", "all": all, "group": group});
        let ask = first.asks(let_go);
        first.until(ask);
        let hand = told(&mut second, field, false);
        assert_eq!(
            hand["now"].as_f64(),
            Some(now.into()),
            "dawai holds it there"
        );
    }
}

#[test]
fn the_secret_is_new_each_time_and_is_never_printed() {
    let place = Place::new();
    let mut before = Dawai::stepped(&place, "data", 1);
    let old = secret(&place);
    assert_eq!(old.len(), 64);
    assert!(!before.said.contains("secret"), "{}", before.said);
    before.stops("TERM");
    let mut after = Dawai::stepped(&place, "data", 1);
    assert_ne!(secret(&place), old);
    let mut window = Window::at(after.window, None).expect("it's let in");
    window.say(&json!({"is": "hello", "version": 1, "secret": old}));
    window.hears("no");
    after.stops("TERM");
}

#[test]
fn it_knows_the_pages_it_was_started_with() {
    let place = Place::new();
    let mut words = both(&place.at("data"), (0, 0));
    words.extend(["--window-page", "http://127.0.0.1:5000"].map(Into::into));
    let mut dawai = Dawai::try_start(&place, &words).expect("it starts");
    assert!(Window::at(dawai.window, Some("http://127.0.0.1:5000")).is_ok());
    assert!(Window::at(dawai.window, Some("http://127.0.0.1:5001")).is_err());
    dawai.stops("TERM");
    // Any page can say that it's `null`.
    let mut words = both(&place.at("data"), (0, 0));
    words.extend(["--window-page", "null"].map(Into::into));
    let why = common::refused(&place, &words);
    assert!(why.contains("can't be a page's address"), "{why}");
}

/// The list the window makes its panels from has every node, and what the example has of each.
#[test]
fn every_node_is_told() {
    let nodes: Value =
        serde_json::from_slice(&link::node_list(&translator::nodes(), &[])).expect("it's JSON");
    let nodes = nodes["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), kit::describe::nodes().len());
    let example = include_str!("../../link/messages/dawai-nodes.json");
    let example: Value = serde_json::from_str(example).expect("it's JSON");
    let named = |all: &Value, id: &Value| {
        let mut all = all.as_array().unwrap().iter();
        all.find(|one| one["id"] == *id)
            .cloned()
            .unwrap_or_else(|| panic!("no {id}"))
    };
    let all = Value::from(nodes.clone());
    for node in example["nodes"].as_array().unwrap() {
        let ours = named(&all, &node["id"]);
        assert_eq!(fields(&ours), fields(node));
        for same in ["name", "inputs", "notes", "gives", "once", "holds"] {
            assert_eq!(ours[same], node[same], "{same} of {}", node["id"]);
        }
        for (ours, theirs) in [
            (&ours["settings"], &node["settings"]),
            (&ours["list"]["each"], &node["list"]["each"]),
            (&ours["shows"], &node["shows"]),
        ] {
            for setting in theirs.as_array().into_iter().flatten() {
                let ours = named(ours, &setting["id"]);
                assert_eq!(fields(&ours), fields(setting), "{setting}");
                for same in ["name", "unit", "moves", "fast", "automates"] {
                    assert_eq!(ours[same], setting[same], "{same} of {setting}");
                }
            }
        }
    }
}

/// A setting with a name of its own, beside its id: a person sees the name in the window and in History, and an agent and the
/// song's file keep the id.
#[test]
fn a_person_sees_a_settings_own_name_and_an_agent_its_id() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let agent = Agent::joins(&place, &dawai);
    let add = |is: &str, name: &str| json!({"add": "node", "is": is, "name": name, "to": "bass"});
    let steps = [
        add("room", "Hall"),
        add("lfo", "Slow"),
        add("free_lfo", "Fast"),
    ];
    agent.does("edit", json!({"steps": steps}));
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = window.greet(&secret, None);
    let all = whole["song"].as_array().unwrap();
    let id = |name: &str| {
        let one = all.iter().find(|one| one["name"] == name);
        one.unwrap_or_else(|| panic!("no {name}"))["id"].clone()
    };
    let mut title = |name: &str, field: &str, now: f64| {
        let steps = json!([{"set": id(name), "field": field, "now": now}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let done = window.until(ask).pop().expect("an answer");
        let title = done["change"]["title"].as_str().expect("it's a change");
        title.replace('\u{a0}', " ")
    };
    let turned = title("Hall", "set.wait", 40.0);
    assert_eq!(turned, "changed Bass Pre-delay from 10 ms to 40 ms");
    // Both are a Rate to a person, though their ids differ, so the title says whose.
    let slow = title("Slow", "set.cycle", 2.0);
    assert_eq!(slow, "changed Bass Slow Rate from 4 beats to 2 beats");
    let fast = title("Fast", "set.speed", 7.0);
    assert_eq!(fast, "changed Bass Fast Rate from 5 Hz to 7 Hz");

    // At the very start the next bar line is now, so it wouldn't wait and be told.
    let ask = window.asks(json!({"is": "jump", "at": 1}));
    window.until(ask);
    let ramp = json!({"is": "ramp", "set": id("Hall"), "field": "set.wait", "to": 80.0, "bars": 1});
    let ask = window.asks(ramp);
    let said = window.until(ask);
    let told = Value::from(said).to_string();
    assert!(told.contains("Fade Bass pre-delay to 80"), "{told}");

    let room = agent.does("find", json!({"for": ["room"]}));
    assert!(
        room.contains("wait (\"Pre-delay\" in the window): "),
        "{room}"
    );
    let hall = agent.does("look", json!({"at": ["bass/Hall"]}));
    assert!(
        hall.contains("wait") && !hall.contains("Pre-delay:"),
        "{hall}"
    );
    let steps = json!([{"set": {"bass/Hall.pre-delay": "20 ms"}}]);
    let no = agent.refused("edit", json!({"steps": steps}));
    assert!(no.contains("Perhaps you mean wait."), "{no}");
    agent.does(
        "edit",
        json!({"steps": [{"set": {"bass/Hall.wait": "20 ms"}}]}),
    );
    dawai.stops("TERM");
}

/// The window draws how far a macro moves a setting from this.
#[test]
fn every_setting_that_can_be_moved_says_how_far() {
    let nodes: Value =
        serde_json::from_slice(&link::node_list(&translator::nodes(), &[])).expect("it's JSON");
    let mut moved = 0;
    for node in nodes["nodes"].as_array().unwrap() {
        for setting in node["settings"].as_array().unwrap() {
            let can = setting["moves"] != "never";
            assert_eq!(setting.get("amount").is_some(), can, "{setting}");
            moved += usize::from(can);
        }
        // What's in a list can't be moved.
        for setting in node["list"]["each"].as_array().into_iter().flatten() {
            assert_eq!(setting.get("amount"), None, "{setting}");
        }
    }
    assert!(moved > 20, "{moved}");
}

fn fields(json: &Value) -> Vec<&String> {
    let mut all: Vec<_> = json.as_object().unwrap().keys().collect();
    all.sort();
    all
}

/// A hand on the tempo reaches the real program: heard at once also while it stands still, told right from the next Play on, and
/// off when its window goes away.
#[test]
fn a_window_moves_the_tempo_and_takes_its_hand_off_when_it_goes() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    window.greet(&secret, None);
    let ask = window.asks(json!({"is": "turn_tempo", "now": 90}));
    let all = window.until(ask);
    let taken = all.iter().find(|m| m["is"] == "tempo_taken");
    assert_eq!(taken.expect("it's told")["tempo_taken"]["on"], true);
    // Moved while it stood still, so the first thing said of playing has the new tempo and not the old one.
    let ask = window.asks(json!({"is": "play"}));
    assert_eq!(window.plays(ask)["playback"]["place"]["tempo"], 90.0);
    dawai.does(r#"{"do":"go on","samples":48000}"#);
    let ask = window.asks(json!({"is": "pause"}));
    let at = window.plays(ask)["playback"]["place"]["at"].as_f64();
    assert!(
        (at.unwrap() - 1.5).abs() < 0.01,
        "a second at 90 bpm, {at:?}"
    );

    drop(window);
    let mut after = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = after.greet(&secret, None);
    // It may have asked before dawai heard that the other one had gone.
    let taken = match whole["tempo_taken"]["on"] == false {
        true => whole["tempo_taken"].clone(),
        false => after.hears("tempo_taken")["tempo_taken"].clone(),
    };
    assert_eq!(
        (&taken["on"], &taken["does"]),
        (&json!(false), &json!("hand"))
    );
    dawai.stops("TERM");
}

/// A new send, as the panel that says where a track goes asks for it.
#[test]
fn a_window_sends_a_track_on_once_and_never_round() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    window.greet(&secret, None);
    let mut edit = |steps: Value| {
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        window.until(ask).pop().unwrap()
    };
    let send = |from: &str, to: &str| json!({"do": "send", "from": from, "to": to, "level": -12});
    // The second track has a compressor that listens to the first.
    let made = edit(json!([
        {"do": "add_track", "as": "?a"},
        {"do": "add_track", "as": "?b"},
        {"do": "add_sound", "as": "?c", "sound": "compressor", "to": "?b"},
        {"make": {"id": "?w", "kind": "cable", "from": "?a", "tap": "raw", "to": "?c", "into": "trigger"}},
    ]));
    let made = &made["answer"];
    let (a, b) = (made["ids"]["?a"].clone(), made["ids"]["?b"].clone());
    let (a, b) = (a.as_str().expect("made"), b.as_str().expect("made"));
    let refused = edit(json!([send(b, a)]));
    assert_eq!(refused["why"], "loop", "{refused}");

    // A new track and the send to it are one change, which one undo takes back.
    let room = json!({"do": "add_track", "as": "?room"});
    let sent = edit(json!([room, send(a, "?room")]));
    let room = sent["answer"]["ids"]["?room"]
        .as_str()
        .expect("made")
        .to_string();
    let number = sent["change"]["edit"].as_u64().expect("it's a change");
    // Someone else's would be refused in the same way, and their amount stays.
    let again = edit(json!([send(a, &room)]));
    assert_eq!(again["why"], "in_the_way", "{again}");
    let cable = again["id"].as_str().expect("the cable that's there");
    assert!(cable.starts_with('w'), "{again}");
    let master = edit(json!([{"do": "send", "from": a, "to": "main"}]));
    assert_eq!(master["why"], "in_the_way", "{master}");

    let ask = window.asks(json!({"is": "undo", "number": number}));
    let undone = window.until(ask).pop().unwrap();
    let gone = undone["change"]["did"].to_string();
    assert!(gone.contains(&room) && gone.contains(cable), "{undone}");
    dawai.stops("TERM");
}

/// Both are told by how many dB a box came in lower, so that they can turn it up again.
#[test]
fn a_window_and_an_agent_are_told_how_far_a_moved_box_was_turned_down() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let secret = secret(&place);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    window.greet(&secret, None);
    let agent = Agent::joins(&place, &dawai);
    let mut edit = |steps: Value| {
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        window.until(ask).pop().unwrap()
    };
    let made = edit(json!([
        {"do": "add_track", "as": "?leads", "name": "Leads"},
        {"do": "add_sound", "sound": "saw", "to": "?leads"},
        {"do": "add_track", "as": "?pads", "name": "Pads"},
        {"do": "add_sound", "sound": "tone", "to": "?pads"},
    ]));
    let id = |name: &str| made["answer"]["ids"][name].clone();
    let (leads, pads) = (id("?leads"), id("?pads"));
    let did = made["change"]["did"].as_array().expect("it's a change");
    let node = |on: &Value, is: &str| {
        let mut nodes = did.iter().map(|fact| &fact["made"]);
        let found = nodes.find(|node| node["in"] == *on && node["is"] == is);
        found.expect("it's there")["id"].clone()
    };
    let (lead, level) = (node(&leads, "notes"), node(&pads, "level"));
    // Far above where a saw begins beside another source.
    edit(json!([{"set": node(&lead, "saw"), "field": "set.level", "now": 0.0}]));
    let moved = json!([{"do": "move_node", "id": lead, "in": pads}]);

    let as_loud = edit(moved.clone());
    assert_eq!(
        as_loud["answer"]["outcome"].get("turned_down"),
        None,
        "{as_loud}"
    );
    edit(json!([{"do": "move_node", "id": lead, "in": leads}]));
    edit(json!([{"set": level, "field": "set.level", "now": 2.5}]));
    let lower = edit(moved);
    let told = &lower["answer"]["outcome"]["turned_down"];
    assert_eq!(*told, json!([{"id": lead, "by": 2.5}]), "{lower}");

    let ask = window.asks(json!({"is": "undo", "number": lower["change"]["edit"]}));
    window.until(ask);
    agent.does("look", json!({"at": ["Leads", "Pads"]}));
    let steps = json!([{"move": "leads/saw", "to": "pads"}]);
    let said = agent.does("edit", json!({"steps": steps}));
    assert!(said.contains("Its sources are 2.5 dB lower"), "{said}");
    dawai.stops("TERM");
}

/// A key in the window, on the real program while the song is stopped. The note goes with the window.
#[test]
fn a_window_tries_a_note_and_it_ends_when_the_window_goes() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = window.greet(&secret(&place), None);
    let mut all = whole["song"].as_array().unwrap().iter();
    let bass = all.find(|one| one["kind"] == "track" && one["name"] == "Bass");
    let track = bass.expect("it has one")["id"].clone();
    let asks = |window: &mut Window, what: Value| {
        let ask = window.asks(what);
        window.until(ask).pop().unwrap()
    };
    let down = |note: u64| json!({"is": "try_note", "track": track, "pitch": 48, "velocity": 100, "note": note});
    let mut loudest = |samples: usize| {
        let went = dawai.does(&format!(r#"{{"do":"go on","samples":{samples}}}"#));
        went["loudest"].as_f64().unwrap()
    };
    let answer = asks(&mut window, down(1));
    assert_eq!(
        (&answer["is"], answer.get("silent")),
        (&json!("answer"), None)
    );
    assert!(loudest(24_000) > 0.01);
    asks(&mut window, json!({"is": "let_go_note", "note": 1}));
    loudest(24_000);
    assert_eq!(loudest(4_800), 0.0);

    asks(&mut window, down(2));
    assert!(loudest(24_000) > 0.01);
    window.close();
    // Half of the 30 seconds after which it would end by itself.
    let ended = (0..150).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(50));
        loudest(4_800) == 0.0
    });
    assert!(ended, "it goes on without its window");
}

#[test]
fn a_picked_folder_comes_with_the_apps_secret_and_never_with_the_windows() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let (window, app) = (secret(&place), common::app_secret(&place.at("data")));
    for folder in ["Drums", "dawai-safe-copies", "Library"] {
        std::fs::create_dir(place.at(folder)).expect("a folder");
    }
    let brings = |secret: &str, what: &str, folder: &str| {
        let mut brings = Window::at(dawai.window, None).expect("it's let in");
        let picked = json!({"for": what, "path": place.at(folder)});
        brings.say(&json!({"is": "hello", "version": 1, "secret": secret, "picked": picked}));
        let first = brings.hear().expect("an answer");
        let whole = place.at("").display().to_string();
        assert!(!first.to_string().contains(&whole), "where it is: {first}");
        first
    };
    let one = brings(&app, "browse", "Drums");
    assert_eq!(one, json!({"is": "picked", "folder": 1, "name": "Drums"}));
    let other = brings(&app, "exports", "Drums");
    assert_eq!(other, json!({"is": "picked", "folder": 2, "name": "Drums"}));
    assert_eq!(brings(&app, "browse", "Drums"), one);
    assert_eq!(brings(&app, "browse", "dawai-safe-copies")["folder"], 3);
    for (what, folder, why) in [
        ("exports", "dawai-safe-copies", "another_app"),
        ("browse", "Library", "library"),
        ("browse", "", "home"),
        ("browse", "gone", "not_there"),
    ] {
        let mut says = Window::at(dawai.window, None).expect("it's let in");
        let picked = json!({"for": what, "path": place.at(folder)});
        says.say(&json!({"is": "hello", "version": 1, "secret": app, "picked": picked}));
        let no = says.hears("no");
        assert_eq!(no["why"], why, "{no}");
        assert!(!no.to_string().contains(place.at("").to_str().unwrap()));
    }
    // With the window's it's only a window, and what it asks for later isn't known either.
    let mut as_window = Window::at(dawai.window, None).expect("it's let in");
    let picked = json!({"for": "browse", "path": place.at("Drums")});
    as_window
        .say(&json!({"is": "hello", "version": 1, "secret": window, "picked": picked.clone()}));
    as_window.hears("hello");
    as_window.hears("nodes");
    as_window.hears("whole");
    let ask = as_window.asks(json!({"is": "picked", "picked": picked}));
    assert_eq!(as_window.hears("refused")["ask"], ask);
    dawai.stops("TERM");
    // Neither the secret nor a folder is in anything it said.
    let said = dawai.said.clone() + &dawai.rest();
    assert!(!said.contains(&app) && !said.contains("Drums"), "{said}");
}

/// A window's connection for folders, and what the list is at first.
fn of_folders(dawai: &Dawai, place: &Place) -> (Window, Value) {
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let secret = secret(place);
    window.say(&json!({"is": "hello", "version": 1, "secret": secret, "folders": true}));
    let folders = window.hears("folders");
    (window, folders)
}

#[test]
fn a_window_sees_and_searches_the_folders_a_person_picked_and_nobody_says_where_they_are() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let file = place.at("Loops/Kicks/kick.wav");
    std::fs::create_dir_all(file.parent().unwrap()).expect("a folder");
    let sound = sound_files::float_wav(&[[0.0; 2]; 24_000], 48_000).unwrap();
    std::fs::write(&file, &sound).unwrap();
    let (mut window, none) = of_folders(&dawai, &place);
    assert_eq!(none, json!({"is": "folders", "folders": []}));
    let app = common::app_secret(&place.at("data"));
    let mut brings = Window::at(dawai.window, None).expect("it's let in");
    let picked = json!({"for": "browse", "path": place.at("Loops")});
    brings.say(&json!({"is": "hello", "version": 1, "secret": app, "picked": picked}));
    brings.hears("picked");
    let new = json!({"folder": 1, "name": "Loops", "how": "not_read"});
    assert_eq!(window.hears("folders")["folders"], json!([new]));

    let mut said = vec![];
    let ask = window.asks(json!({"is": "open_folder", "folder": 1}));
    said.extend(window.until(ask));
    let is_read = |one: &Value| one["folders"][0]["how"] == "read";
    while !said.iter().any(is_read) {
        said.push(window.hear().expect("it's read"));
    }
    let ask = window.asks(json!({"is": "sounds", "for": "kick"}));
    let found = window.until(ask).pop().unwrap();
    assert_eq!((&found["all"], &found["not_read"]), (&json!(1), &json!(0)));
    let one = &found["sounds"][0];
    assert_eq!(
        (&one["name"], &one["in"]["name"]),
        (&json!("kick.wav"), &json!("Kicks"))
    );
    // The folder that it's in, and then what's in that one.
    let ask = window.asks(json!({"is": "rows", "folder": 1}));
    let top = window.until(ask).pop().unwrap();
    let kicks = json!({"inner": one["in"]["id"], "name": "Kicks", "sounds": 1});
    assert_eq!((&top["rows"], &top["all"]), (&json!([kicks]), &json!(1)));
    let ask = window.asks(json!({"is": "rows", "folder": 1, "in": kicks["inner"]}));
    let inner = window.until(ask).pop().unwrap();
    assert_eq!(inner["rows"], json!([one]));
    said.extend([top, inner]);
    window.say(&json!({"is": "on_screen", "sounds": [one["sound"]]}));
    let lengths = window.hears("lengths");
    assert_eq!(
        lengths["lengths"],
        json!([{"sound": one["sound"], "length": 0.5}])
    );
    said.extend([found, lengths]);

    // Agents see none of it.
    let moss = Agent::joins(&place, &dawai);
    let looked = moss.told("look", json!({}));
    let found = moss.told("find", json!({"for": ["kick.wav", "Loops"]}));
    assert!(!looked.contains("Loops"), "{looked}");
    assert!(
        !found.contains("Kicks") && !found.contains("0.5"),
        "{found}"
    );

    // After it has started again the folder is there, and nothing in it is read.
    dawai.stops("TERM");
    let mut out = dawai.said.clone() + &dawai.rest();
    let dawai = Dawai::stepped(&place, "data", 1);
    let (mut window, there) = of_folders(&dawai, &place);
    assert_eq!(there["folders"], json!([new]));
    let ask = window.asks(json!({"is": "remove_folder", "folder": 1}));
    said.extend(window.until(ask));
    assert_eq!(std::fs::read(&file).unwrap(), sound);
    out += &dawai.said;
    said.push(there);

    let place = place.at("");
    for text in said.iter().map(Value::to_string).chain([out]) {
        assert!(!text.contains(place.to_str().unwrap()), "{text}");
        assert!(
            !text.contains("Loops/") && !text.contains("Kicks/"),
            "{text}"
        );
    }
}

/// All of the way: a file on the disk, its row's number from the one connection, and a press on the other.
#[test]
fn a_window_hears_a_sound_from_a_folder_and_the_song_has_nothing_of_it() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    std::fs::create_dir(place.at("Loops")).expect("a folder");
    let tone = (0..48_000).map(|i| [0.5 * (i as f32 * 0.05).sin(); 2]);
    let tone = sound_files::float_wav(&tone.collect::<Vec<_>>(), 48_000).unwrap();
    std::fs::write(place.at("Loops/tone.wav"), &tone).unwrap();
    std::fs::write(place.at("Loops/words.wav"), "only words").unwrap();
    let app = common::app_secret(&place.at("data"));
    let mut brings = Window::at(dawai.window, None).expect("it's let in");
    let picked = json!({"for": "browse", "path": place.at("Loops")});
    brings.say(&json!({"is": "hello", "version": 1, "secret": app, "picked": picked}));
    brings.hears("picked");
    let (mut folders, _) = of_folders(&dawai, &place);
    folders.asks(json!({"is": "open_folder", "folder": 1}));
    while folders.hear().expect("it's read")["folders"][0]["how"] != "read" {}
    let ask = folders.asks(json!({"is": "sounds"}));
    let found = folders.until(ask).pop().unwrap();
    let numbers: Vec<Value> = found["sounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["sound"].clone())
        .collect();

    let mut window = Window::at(dawai.window, None).expect("it's let in");
    window.greet(&secret(&place), None);
    let press = |sound: &Value, note: u64| json!({"is": "try_sound", "in_folder": sound, "velocity": 100, "note": note});
    let mut loudest = |samples: usize| {
        let went = dawai.does(&format!(r#"{{"do":"go on","samples":{samples}}}"#));
        went["loudest"].as_f64().unwrap()
    };
    let mut said = vec![];
    let ask = window.asks(press(&numbers[0], 1));
    said.extend(window.until(ask));
    assert_eq!(said.last(), Some(&json!({"is": "answer", "ask": ask})));
    let loud = loudest(24_000);
    assert!(loud > 0.05 && loud < 1.0, "{loud}");
    let ask = window.asks(json!({"is": "let_go_note", "note": 1}));
    window.until(ask);

    let ask = window.asks(press(&numbers[1], 2));
    let no = window.until(ask).pop().unwrap();
    assert_eq!(no["wrong"], "This isn't a sound file dawai can read");
    // Gone from the disk, the first is still there for a while: nothing of it is read again.
    std::fs::remove_file(place.at("Loops/tone.wav")).unwrap();
    let ask = window.asks(press(&numbers[0], 3));
    assert_eq!(window.until(ask).pop().unwrap()["is"], "answer");
    assert!(loudest(24_000) > 0.05);
    said.push(no);

    let agent = Agent::joins(&place, &dawai);
    let looked = agent.told("look", json!({}));
    assert!(!looked.contains("tone") && !looked.contains("Loops"));
    dawai.stops("TERM");
    let out = dawai.said.clone() + &dawai.rest();
    for text in said.iter().map(Value::to_string).chain([out]) {
        assert!(!text.contains("tone") && !text.contains("Loops"), "{text}");
    }
    assert!(!place.at("data").join("samples").exists());
}

/// Agents can do hundreds of things in an hour, and a person looks for one from before that.
#[test]
fn a_window_goes_back_through_history_a_page_at_a_time() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let mut window = agent::opens(&dawai, &place).0;
    let names = |window: &mut Window, name: String| {
        let steps = json!([{"set": "song", "field": "name", "now": name}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        let change = window.until(ask).pop().unwrap();
        change["change"]["edit"].as_u64().unwrap()
    };
    let first = names(&mut window, "Rain 0".into());
    let moss = Agent::joins(&place, &dawai);
    let said = moss.does("edit", json!({"steps": [{"set": {"song.tempo": 97}}]}));
    let theirs = agent::number(&said);
    for n in 1..=205 {
        names(&mut window, format!("Rain {n}"));
    }
    // Somebody who opens the song now isn't sent those two, and can't tell that one is undone.
    let (mut late, whole) = agent::opens(&dawai, &place);
    let has = |lines: &Value, number: u64| {
        let mut lines = lines.as_array().unwrap().iter();
        lines.find(|one| one["change"]["edit"] == number).cloned()
    };
    let oldest = whole["happened"][0]["change"]["edit"].as_u64().unwrap();
    assert!(oldest > theirs, "{oldest}");
    let ask = window.asks(json!({"is": "undo", "number": theirs}));
    let undo = window.until(ask).pop().unwrap();
    let undo = undo["change"]["edit"].as_u64().unwrap();

    let mut page = |what: Value| {
        let ask = late.asks(what);
        late.until(ask).pop().unwrap()["older"].clone()
    };
    let older = page(json!({"is": "older", "before": oldest}));
    assert_eq!(older.get("more"), None);
    assert!(has(&older["happened"], first).is_some());
    let line = has(&older["happened"], theirs).unwrap();
    assert_eq!(line["undone"]["by"], undo);
    let who = &line["change"]["who"];
    let only = page(json!({"is": "older", "who": who}));
    assert_eq!(only["happened"], json!([line]));
}

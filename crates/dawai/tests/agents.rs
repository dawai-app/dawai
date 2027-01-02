//! An agent connects to a real dawai, over HTTP, as its app would. No key is ever in what a failed test prints.

mod common;

use common::{Dawai, Place, both, until};
use serde_json::{Value, json};
use std::fs;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

#[path = "common/agent.rs"]
mod agent;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::{Agent, key, number, post};
use window::Window;

const KEY: &str = "agents-key";
const LIST: &str = "agents.json";

fn list(place: &Place) -> Value {
    let list = fs::read_to_string(place.at("data").join(LIST)).expect("the list");
    serde_json::from_str(&list).expect("JSON")
}

#[test]
fn an_agent_is_the_same_one_after_dawai_started_again() {
    let place = Place::new();
    let mut dawai = Dawai::start(&place, "data", (0, 0));
    let first = key(&place);
    let text = look(&place, &dawai, "");
    assert!(text.starts_with("You are Juniper. "), "{text}");
    // Before its first answer it was on disk already.
    let was = list(&place);
    let id = was["agents"][0]["id"].as_str().expect("an id");
    assert!(id.starts_with('a') && id.len() > 10, "{id}");
    dawai.stops("TERM");

    let again = Dawai::start(&place, "data", (0, 0));
    assert!(key(&place) == first, "the key is another one");
    let text = look(&place, &again, "juniper");
    assert!(text.starts_with("You are Juniper, as before."), "{text}");
    let text = look(&place, &again, "");
    assert!(text.starts_with("You are Marlow. "), "{text}");
    let now = list(&place);
    assert_eq!(now["agents"][0], was["agents"][0]);
    assert_eq!(now["agents"].as_array().map(Vec::len), Some(2));
}

/// What an agent does is saved like what a person does, also while it plays, and it's still its own after a crash.
#[test]
fn what_an_agent_does_is_there_after_a_crash_and_can_still_be_undone() {
    let place = Place::new();
    let song = ["--songs", "songs"];
    let whole = |dawai: &Dawai| {
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let (_, whole) = window.greet(&secret(&place), None);
        (window, whole["song"].clone())
    };
    let mut dawai = Dawai::keeps(&place, "data", &song);
    look(&place, &dawai, "");
    let juniper = Agent::again(&place, &dawai, "Juniper");
    let does = |agent: &Agent, tool: &str, fields: Value| {
        let said = agent.does(tool, fields);
        assert!(said.starts_with('#'), "{said}");
    };
    let level = |db: &str| json!({"steps": [{"set": {"Bass.level": db}}]});
    let (mut window, new) = whole(&dawai);
    does(&juniper, "edit", level("-9 dB"));
    let first = whole(&dawai).1;
    assert_ne!(first, new);

    // While it plays: one that lands, one that's undone, and one that's still waiting when it crashes.
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    does(&juniper, "edit", level("-11 dB"));
    let go_on = r#"{"do":"go on","samples":200000}"#;
    dawai.does(go_on);
    does(&juniper, "edit", level("-13 dB"));
    dawai.does(go_on);
    does(&juniper, "undo", json!({}));
    dawai.does(go_on);
    does(
        &juniper,
        "edit",
        json!({"steps": [{"set": {"Bass.pan": 20}}]}),
    );
    let before = whole(&dawai).1;
    assert_ne!(before, first);
    let ask = window.asks(json!({"is": "save"}));
    assert_eq!(window.until(ask).pop().expect("an answer")["is"], "answer");
    // Nothing of this is saved but how far the count has got.
    let said = juniper.does("cue", json!({"do": [{"stop": true}], "when": "bar 90"}));
    let cue = number(&said);
    dawai.dies();

    let again = Dawai::keeps(&place, "data", &song);
    assert_eq!(whole(&again).1, before);
    let text = look(&place, &again, "Juniper");
    assert!(text.starts_with("You are Juniper, as before."), "{text}");
    let juniper = Agent::again(&place, &again, "Juniper");
    for _ in 0..3 {
        let said = juniper.does("undo", json!({}));
        assert!(number(&said) > cue, "that number was given before: {said}");
    }
    assert_eq!(whole(&again).1, new);
}

#[test]
fn after_a_restart_an_agent_goes_on_from_what_it_had_seen() {
    changes_what_a_person_changed(false);
}

/// Such as in a song from before people were saved with it. Then nothing it does may rest on what it had seen.
#[test]
fn if_what_it_had_seen_is_lost_an_agent_has_to_look_again() {
    changes_what_a_person_changed(true);
}

/// A person changes something, dawai is started again, and an agent that wasn't told changes the same thing.
fn changes_what_a_person_changed(is_lost: bool) {
    let place = Place::new();
    let song = ["--songs", "songs"];
    let mut dawai = Dawai::keeps(&place, "data", &song);
    look(&place, &dawai, "");
    let juniper = Agent::again(&place, &dawai, "Juniper");
    let set = |name: &str, to: &str| json!({"steps": [{"set": {name: to}}]});
    let said = juniper.does("edit", set("Bass.level", "-9 dB"));
    assert!(said.starts_with('#'), "{said}");
    // The person gives two tracks another name, and the agent isn't told before dawai stops.
    person_renames(&place, &dawai, "Pad", "Haze");
    person_renames(&place, &dawai, "Bass", "Low");
    dawai.stops("TERM");
    if is_lost {
        let people = place.at("songs").join("First song.dawai/people.json");
        fs::remove_file(people).expect("it's saved with the song");
    }

    let mut again = Dawai::keeps(&place, "data", &song);
    let juniper = Agent::again(&place, &again, "Juniper");
    let cant_say = "dawai doesn't know what you've seen of this song, so it can't say what others";
    if !is_lost {
        let text = juniper.does("look", json!({"at": ["Drums"]}));
        assert!(!text.contains(cant_say), "{text}");
    }
    let said = juniper.refused("edit", set("Low.name", "Deep"));
    if !is_lost {
        let is_told =
            said.starts_with("Someone else changed this") && said.contains(" the person: ");
        assert!(is_told, "{said}");
        let text = juniper.does("look", json!({}));
        assert!(
            !text.contains(cant_say) && text.contains("the person: "),
            "{text}"
        );
        let said = juniper.does("edit", set("Low.name", "Deep"));
        assert!(said.starts_with('#'), "{said}");
        return;
    }
    let looks_first = "dawai doesn't know what you've seen of this song. ";
    assert!(said.starts_with(looks_first), "{said}");
    // Looking at something else isn't enough, and neither is the outline. It's told who did what.
    juniper.does("look", json!({"at": ["Drums"]}));
    let text = juniper.does("look", json!({}));
    assert!(text.contains(cant_say), "{text}");
    let said = juniper.refused("edit", set("Low.name", "Deep"));
    assert!(
        said.starts_with("Someone else changed this") && said.contains(" the person: "),
        "{said}"
    );
    // Now it knows. What nobody else has changed is never in the way.
    for (name, to) in [
        ("Low.name", "Deep"),
        ("Deep.level", "-11 dB"),
        ("Haze.level", "-15 dB"),
    ] {
        let said = juniper.does("edit", set(name, to));
        assert!(said.starts_with('#'), "{said}");
    }

    // From here on it's known what it has seen, also after another restart. What was lost stays unseen until it's shown.
    person_renames(&place, &again, "Drums", "Beat");
    again.stops("TERM");
    let again = Dawai::keeps(&place, "data", &song);
    let juniper = Agent::again(&place, &again, "Juniper");
    let text = juniper.does("look", json!({}));
    assert!(
        !text.contains(cant_say) && text.contains("the person: "),
        "{text}"
    );
    let said = juniper.refused("edit", set("Haze.name", "Cloud"));
    assert!(
        said.starts_with("Someone else changed this") && said.contains(" the person: "),
        "{said}"
    );
}

/// The person gives a track another name in a window.
fn person_renames(place: &Place, dawai: &Dawai, track: &str, to: &str) {
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = window.greet(&secret(place), None);
    let all = whole["song"].as_array().expect("a list");
    let is_it = |one: &&Value| {
        let id = one["id"].as_str().unwrap_or_default();
        id.starts_with('t') && one["name"] == track
    };
    let id = &all.iter().find(is_it).expect("the song has it")["id"];
    let steps = json!([{"set": id, "field": "name", "now": to}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let last = window.until(ask).pop().expect("an answer");
    assert_eq!(last["is"], "change", "{last}");
}

#[test]
fn the_window_hears_of_an_agent_that_joins() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, whole) = window.greet(&secret(&place), None);
    let you = json!({"id": hello["you"], "name": "You", "person": true});
    assert_eq!(whole["people"], json!([you]));

    // The window asks for nothing, so what it hears next is because of the agent.
    look(&place, &dawai, "");
    let id = &list(&place)["agents"][0]["id"];
    for is in ["working", "here"] {
        let juniper = json!({"id": id, "name": "Juniper", "person": false, "is": is});
        assert_eq!(window.hears("people")["people"], json!([you, juniper]));
    }

    // No agent can pass for the person, by either name.
    for name in ["you", "The person"] {
        let text = Agent::again(&place, &dawai, name).refused("look", json!({}));
        assert!(text.contains("Pass another name to `look`"), "{text}");
    }
    assert_eq!(list(&place)["agents"].as_array().map(Vec::len), Some(1));
}

#[test]
fn an_agent_from_an_earlier_time_is_here_only_once_it_calls() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    Agent::joins(&place, &dawai);
    dawai.stops("TERM");

    let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = window.greet(&secret(&place), None);
    let id = &list(&place)["agents"][0]["id"];
    let juniper = json!({"id": id, "name": "Juniper", "person": false});
    assert_eq!(whole["people"][1], juniper);

    look(&place, &dawai, "Juniper");
    for is in ["working", "here"] {
        let juniper = json!({"id": id, "name": "Juniper", "person": false, "is": is});
        assert_eq!(window.hears("people")["people"][1], juniper);
    }
}

/// The window's button for it is only there because agents can change the song.
#[test]
fn a_window_offers_to_connect_agents_because_they_can_edit() {
    let place = Place::new();
    let dawai = Dawai::start(&place, "data", (0, 0));
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let (_, body) = post(dawai.agents, &key(&place), "", &list);
    let list: Value = serde_json::from_str(&body).expect("JSON");
    let tools = list["result"]["tools"].as_array().expect("the tools");
    assert!(tools.iter().any(|tool| tool["name"] == "edit"));
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, _) = window.greet(&secret(&place), None);
    let takes = hello["takes"].as_array().expect("a list");
    assert!(takes.contains(&json!("address")), "{takes:?}");
}

/// Every file in a folder, and in the folders in it.
fn files(folder: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(folder).expect("a folder");
    let paths = all.map(|one| one.expect("it's there").path());
    paths
        .flat_map(|path| {
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

fn secret(place: &Place) -> String {
    common::window_secret(&place.at("data"))
}

/// Looks as an agent that passes this name, or none, and gives what it reads.
fn look(place: &Place, dawai: &Dawai, name: &str) -> String {
    Agent::again(place, dawai, name).does("look", json!({}))
}

/// A window that has heard everything that comes first.
fn window(place: &Place, port: u16) -> Window {
    let mut window = Window::at(port, None).expect("it's let in");
    window.greet(&secret(place), None);
    window
}

/// The address and the key as the window gets them, and whether it's told that the key is new.
fn address(place: &Place, dawai: &Dawai) -> ([String; 2], bool) {
    let mut window = window(place, dawai.window);
    let ask = window.asks(json!({"is": "address"}));
    let answer = window.until(ask).pop().expect("an answer");
    let instructions = answer["instructions"].as_str().expect("instructions");
    assert!(instructions.starts_with("# Making music in dawai"));
    let both = ["address", "key"].map(|name| answer[name].as_str().expect(name).into());
    (both, answer["new_key"] == true)
}

#[test]
fn the_address_the_window_gets_lets_an_agent_in_also_after_a_restart() {
    // Between stopping and starting again, any program on this computer could be given the port that's just been let go.
    let had_it = (0..3).any(|_| the_address_stays_after_a_restart());
    assert!(had_it, "it couldn't start again on the port it had");
}

/// False if another program took the port in between.
fn the_address_stays_after_a_restart() -> bool {
    let place = Place::new();
    let mut dawai = Dawai::start(&place, "data", (0, 0));
    let ([before, secret], is_new) = address(&place, &dawai);
    assert!(!is_new, "there was no key before");
    let port = dawai.agents;
    assert!(
        before == format!("http://127.0.0.1:{port}/mcp/{secret}"),
        "it's not where agents connect"
    );
    Agent::with_key(&dawai, &secret, "").does("look", json!({}));
    dawai.stops("TERM");
    // It's in the file that keeps it, and in no other. What it says has a test of its own: `neither_stream_ever_has_the_key`.
    let has_it = files(&place.at("data")).into_iter().filter(|file| {
        let holds = fs::read(file).expect("it's ours");
        String::from_utf8_lossy(&holds).contains(&secret)
    });
    let names: Vec<_> = has_it.collect();
    assert_eq!(names, [place.at("data").join(KEY)]);
    // On the same port, as the owner's always is.
    let again = Dawai::start(&place, "data", (port, 0));
    if again.agents == 0 {
        let taken = format!("port {port} is taken by another program");
        assert!(again.said.contains(&taken), "{}", again.said);
        return false;
    }
    assert_eq!(again.agents, port);
    let ([now, _], is_new) = address(&place, &again);
    assert!(now == before && !is_new, "it has changed");
    let text = Agent::with_key(&again, &secret, "juniper").does("look", json!({}));
    assert!(text.starts_with("You are Juniper, as before."), "{text}");
    true
}

/// Asks for a new key, as the window does.
fn new_key(window: &mut Window) -> Value {
    let ask = window.asks(json!({"is": "new_key"}));
    window.until(ask).pop().expect("an answer")
}

fn ping(dawai: &Dawai, key: &str) -> u16 {
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    post(dawai.agents, key, "", &call).0
}

#[test]
fn a_new_key_shuts_the_old_one_out_also_after_a_restart_and_agents_stay_who_they_are() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let old = key(&place);
    let mut one = window(&place, dawai.window);
    look(&place, &dawai, "");
    look(&place, &dawai, "");
    let has_old_key = |place: &Place, dawai: &Dawai| {
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let (_, whole) = window.greet(&secret(place), None);
        let all = whole["people"].as_array().expect("people").clone();
        let old = all.into_iter().filter(|one| one["old_key"] == true);
        old.map(|one| one["name"].clone()).collect::<Vec<_>>()
    };
    assert!(has_old_key(&place, &dawai).is_empty());
    // It came in with the old one, and waits.
    let juniper = Agent::again(&place, &dawai, "Juniper");
    let waits = thread::spawn(move || juniper.told("look", json!({"wait": 50})));
    thread::sleep(Duration::from_millis(300)); // as in the test below

    let answer = new_key(&mut one);
    let new = key(&place);
    let port = dawai.agents;
    assert!(new != old && answer["key"] == new.as_str(), "the wrong key");
    let whole = format!("http://127.0.0.1:{port}/mcp/{new}");
    assert!(answer["address"] == whole.as_str(), "the wrong address");
    let made = answer["made"].as_i64().expect("when");
    assert_eq!((ping(&dawai, &old), ping(&dawai, &new)), (410, 200));
    assert_eq!(has_old_key(&place, &dawai), ["Juniper", "Marlow"]);

    let marlow = Agent::with_key(&dawai, &new, "Marlow");
    let text = marlow.does("look", json!({}));
    assert!(text.starts_with("You are Marlow, as before."), "{text}");
    assert_eq!(has_old_key(&place, &dawai), ["Juniper"]);
    marlow.does("edit", json!({"steps": [{"set": {"song.tempo": 97}}]}));
    let text = waits.join().expect("it's answered");
    assert!(text.contains(" Marlow: "), "{text}");
    dawai.stops("TERM");

    // The new one is in the file that keeps it and nowhere else, and the old one is nowhere.
    for (key, holds) in [(&new, vec![place.at("data").join(KEY)]), (&old, vec![])] {
        let all = files(&place.at("data")).into_iter().filter(|file| {
            let text = fs::read(file).expect("it's ours");
            String::from_utf8_lossy(&text).contains(key.as_str())
        });
        assert_eq!(all.collect::<Vec<_>>(), holds);
    }
    let again = Dawai::stepped(&place, "data", 1);
    assert_eq!((ping(&again, &old), ping(&again, &new)), (410, 200));
    let mut one = window(&place, again.window);
    let ask = one.asks(json!({"is": "address"}));
    let answer = one.until(ask).pop().expect("an answer");
    assert!(answer["key"] == new.as_str(), "another key");
    assert_eq!(answer["made"], made);
    assert_eq!(answer["new_key"], Value::Null);
}

#[test]
fn a_new_key_that_cant_be_saved_changes_nothing_and_neither_is_ever_said() {
    let place = Place::new();
    let file = place.at("data").join(KEY);
    let new = std::cell::RefCell::new(String::new());
    let old = std::cell::RefCell::new(String::new());
    let said = all_it_says(&place, |dawai, key| {
        *old.borrow_mut() = key.into();
        let mut window = window(&place, dawai.window);
        // Where a new one is written first, so it can't be.
        let in_the_way = place.at("data").join(format!("{KEY}.new"));
        fs::create_dir_all(in_the_way.join("full")).expect("a folder");
        let before = fs::read(&file).expect("the key");
        let answer = new_key(&mut window);
        assert_eq!(answer["is"], "refused");
        let wrong = "dawai couldn't save a new one. The old one still works, and nothing has changed for your agents.";
        assert!(answer["wrong"] == wrong, "it says something else");
        assert!(!answer.to_string().contains(key), "the key is in why");
        assert_eq!(ping(dawai, key), 200, "the old one still works");
        assert!(fs::read(&file).expect("the key") == before, "it changed");
        let ask = window.asks(json!({"is": "address"}));
        let answer = window.until(ask).pop().expect("an answer");
        assert!(answer["key"] == key && answer["made"].is_null());
        // Once it can, it's done.
        fs::remove_dir_all(&in_the_way).expect("it's ours");
        let answer = new_key(&mut window);
        *new.borrow_mut() = answer["key"].as_str().expect("a key").into();
        assert_eq!((ping(dawai, key), ping(dawai, &new.borrow())), (410, 200));
        let mode = fs::metadata(&file)
            .expect("it's there")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    });
    assert!(said.contains("a new key for agents couldn't be saved"));
    let (old, new) = (old.into_inner(), new.into_inner());
    assert!(!said.contains(&old) && !said.contains(&new), "it said one");
}

#[test]
fn an_agent_can_wait_for_another_and_until_dawai_stops() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    look(&place, &dawai, "");
    look(&place, &dawai, "");
    let juniper = Agent::again(&place, &dawai, "Juniper");
    let waits = || {
        let juniper = juniper.clone();
        let waits = thread::spawn(move || juniper.told("look", json!({"wait": 50})));
        // So that it's asleep, on a Mac that isn't very busy. If it is, the test still passes.
        thread::sleep(Duration::from_millis(300));
        waits
    };
    let began = Instant::now();
    let waiting = waits();
    let steps = json!([{"set": {"song.tempo": 97}}]);
    Agent::again(&place, &dawai, "Marlow").does("edit", json!({"steps": steps}));
    let text = waiting.join().expect("it's answered");
    assert!(
        text.contains(" Marlow: ") && text.contains("97 bpm"),
        "{text}"
    );
    let waiting = waits();
    dawai.stops("TERM");
    let text = waiting.join().expect("it's answered");
    assert!(text.starts_with("dawai is closing."), "{text}");
    assert!(began.elapsed() < Duration::from_secs(25));
}

#[test]
fn only_this_user_can_read_the_key_and_dawai_never_says_it() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let key = key(&place);
    look(&place, &dawai, "");
    for file in [KEY, LIST] {
        let found = fs::metadata(place.at("data").join(file)).expect("it's there");
        assert_eq!(found.permissions().mode() & 0o777, 0o600, "{file}");
    }
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    for (key, more, status) in [
        (key.as_str(), "Origin: http://127.0.0.1:5000\r\n", 403),
        (key.as_str(), "MCP-Protocol-Version: 1900-01-01\r\n", 400),
        (&key[1..], "", 410),
        (key.as_str(), "", 200),
    ] {
        let (got, body) = post(dawai.agents, key, more, &call);
        assert_eq!(got, status);
        assert!(!body.contains(key), "the key is in what it answered");
    }
    let running = fs::read_to_string(place.at("data").join("running.json")).expect("it's there");
    assert!(!running.contains(&key) && !dawai.said.contains(&key));
    dawai.stops("TERM");
    assert!(!dawai.rest().contains(&key));
}

/// Runs until it's told to stop, and gives all it said, also on its error stream.
fn all_it_says(place: &Place, during: impl Fn(&Dawai, &str)) -> String {
    let files = ["out", "err"].map(|name| place.at(name));
    let [out, err] = files
        .each_ref()
        .map(|path| fs::File::create(path).expect("a file"));
    let mut command = place.command(&both(&place.at("data"), (0, 0)));
    let mut dawai = Dawai::of(command.stdout(out).stderr(err).spawn().expect("it starts"));
    let read = |path| fs::read_to_string(path).expect("it's text");
    until("it's ready", || read(&files[0]).ends_with('\n'));
    assert!(dawai.hears(&read(&files[0])));
    during(&dawai, &key(place));
    dawai.stops("TERM");
    read(&files[0]) + &read(&files[1])
}

#[test]
fn neither_stream_ever_has_the_key() {
    let place = Place::new();
    let use_it = |dawai: &Dawai, key: &str| {
        let port = dawai.agents;
        let ([_, told], _) = address(&place, dawai);
        assert!(told == key, "the window got another one");
        Agent::with_key(dawai, key, "").does("look", json!({}));
        post(port, &key[1..], "", &json!({}));
        post(port, key, "", &json!({}));
    };
    let said = all_it_says(&place, use_it);
    let first = key(&place);
    assert!(!said.contains(&first), "it said the key");
    // One that's damaged may still be most of a key.
    let damaged = &first[1..];
    fs::write(place.at("data").join(KEY), damaged).expect("it's ours");
    let said = all_it_says(&place, use_it);
    assert!(said.contains("the key for agents was damaged"));
    let second = key(&place);
    assert!(second != first, "it's the same key");
    assert!(
        !said.contains(damaged) && !said.contains(&second),
        "it said a key"
    );
}

#[test]
fn damaged_files_dont_keep_agents_out() {
    // The second isn't text at all.
    let damaged: [[&[u8]; 2]; 2] = [
        [b"half a k", b"{\"agents\": [{\"id\""],
        [b"\xff\xfe", b"{\"agents\": []}\xff"],
    ];
    for [damaged_key, damaged_list] in damaged {
        let place = Place::new();
        let data = place.at("data");
        fs::create_dir_all(&data).expect("a folder");
        fs::write(data.join(KEY), damaged_key).expect("it's ours");
        fs::write(data.join(LIST), damaged_list).expect("it's ours");
        // Left from a crash.
        fs::write(data.join(format!("{KEY}.new")), "").expect("it's ours");
        let dawai = Dawai::start(&place, "data", (0, 0));
        let text = look(&place, &dawai, "Moss");
        assert!(text.starts_with("You are Moss. "), "{text}");
        assert!(address(&place, &dawai).1, "it doesn't say the key is new");
        drop(dawai);
        // Somebody may only find out later that an app can't connect.
        let dawai = Dawai::start(&place, "data", (0, 0));
        assert!(address(&place, &dawai).1, "it's forgotten");
        let aside = fs::read(data.join(format!("{LIST}.damaged"))).expect("it's there");
        assert_eq!(aside, damaged_list);
    }
}

/// A folder can't be read as a file, whoever tries.
#[test]
fn if_its_files_cant_be_read_it_starts_without_agents() {
    for file in [KEY, LIST] {
        let place = Place::new();
        fs::create_dir_all(place.at("data").join(file)).expect("a folder");
        let mut dawai = Dawai::start(&place, "data", (0, 0));
        let said: Value = serde_json::from_str(&dawai.said).expect("JSON");
        assert!(said["agents_port"].is_null());
        let why = said["no_agents"].as_str().expect("why");
        assert!(why.starts_with("it couldn't read "), "{why}");
        assert!(
            why.ends_with(". Put that right, then quit dawai and open it again."),
            "{why}"
        );
        // Whoever wants to connect one reads it in the window.
        let mut window = window(&place, dawai.window);
        let ask = window.asks(json!({"is": "address"}));
        let answer = window.until(ask).pop().expect("an answer");
        let words = format!("Agents can't connect right now: {why}");
        assert!(answer["wrong"] == words, "it doesn't say why");
        dawai.stops("TERM");
    }
}

#[test]
fn many_at_once_each_get_a_name_of_their_own() {
    let place = Place::new();
    let dawai = Dawai::start(&place, "data", (0, 0));
    let newcomer = Agent::again(&place, &dawai, "");
    let all: Vec<_> = (0..10)
        .map(|_| {
            let newcomer = newcomer.clone();
            std::thread::spawn(move || newcomer.does("look", json!({})))
        })
        .collect();
    let mut names: Vec<_> = all
        .into_iter()
        .map(|one| one.join().expect("it's answered"))
        .map(|text| text.split('.').next().expect("a name").to_string())
        .collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 10, "{names:?}");
}

/// A crash can come at any moment, and what's there then is what a reader finds at that moment.
#[test]
fn a_file_thats_written_again_is_whole_all_the_while() {
    let place = Place::new();
    let folder = dawai::folder::open(&place.at("data")).expect("a folder");
    let kept = folder.keeps(LIST);
    let (one, other) = ("1".repeat(200_000), "2".repeat(300_000));
    kept.write(&one).expect("it's written");
    let path = place.at("data").join(LIST);
    let mut before = fs::File::open(&path).expect("it's there");
    let is_done = AtomicBool::new(false);
    std::thread::scope(|both| {
        let reads = both.spawn(|| {
            while !is_done.load(Ordering::Relaxed) {
                let read = fs::read_to_string(&path).expect("it's always there");
                assert!(read == one || read == other, "half a file");
            }
        });
        let twice = |_| kept.write(&other).and_then(|()| kept.write(&one));
        let written = (0..10).try_for_each(twice);
        is_done.store(true, Ordering::Relaxed);
        reads.join().expect("each was whole");
        written.expect("it's written");
    });
    // It's another file each time, so the one that was open is as it was.
    kept.write(&other).expect("it's written");
    let mut read = String::new();
    before.read_to_string(&mut read).expect("it's text");
    assert!(read == one, "it was written over");
}

#[test]
fn an_agent_s_ready_made_sound_comes_in_low_on_a_track_that_was_turned_down() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let agent = Agent::joins(&place, &dawai);
    let saw = json!({"is": "saw", "set": {"level": "-30 dB"}});
    let add = json!([{"add": "track", "name": "Try"},
        {"add": "node", "is": "notes", "to": "try", "inside": [saw]}]);
    agent.does("edit", json!({"steps": add}));
    let swap = json!([{"swap": "try", "sound": "Clap"}]);
    let said = agent.does("edit", json!({"steps": swap}));
    assert!(
        said.contains("It comes 15.5 dB lower than by itself"),
        "{said}"
    );
}

#[test]
fn an_agent_is_told_that_a_drum_on_a_bass_line_is_silent() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let agent = Agent::joins(&place, &dawai);
    let saw = json!({"is": "saw", "set": {"level": "-12 dB"}});
    let add = json!([{"add": "track", "name": "Line"},
        {"add": "node", "is": "notes", "to": "line", "inside": [saw]},
        {"add": "clip", "to": "line", "name": "Walk", "at": "1|1", "loop": "1 bar",
            "notes": "1|1 C2 1 v100\n1|3 G1 1 v90"}]);
    agent.does("edit", json!({"steps": add}));
    let said = agent.does(
        "edit",
        json!({"steps": [{"swap": "line", "sound": "Snare"}]}),
    );
    println!("{said}");
    let silent =
        "None of the track's notes is one of these, so it's silent until you write some there";
    assert!(said.contains(silent), "{said}");
    assert!(!said.contains("as loud as"), "{said}");
}

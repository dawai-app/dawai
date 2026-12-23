//! An agent connects to a real dawai, over HTTP, as its app would. No key is ever in what a failed test prints.

mod common;

use common::{Dawai, Place};
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

const KEY: &str = "agents-key";
const LIST: &str = "agents.json";

fn key(place: &Place) -> String {
    let key = fs::read_to_string(place.at("data").join(KEY)).expect("the key");
    key.trim().into()
}

/// Sends one request and gives the status and the body.
fn post(port: u16, key: &str, more: &str, body: &Value) -> (u16, String) {
    let body = body.to_string();
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("it answers");
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .expect("it's open");
    let length = body.len();
    let head = format!(
        "POST /mcp/{key} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {length}\r\n{more}\r\n"
    );
    stream
        .write_all((head + &body).as_bytes())
        .expect("it's sent");
    let mut reply = String::new();
    stream.read_to_string(&mut reply).expect("it's text");
    let status = reply.split(' ').nth(1).expect("a status").parse();
    let (_, body) = reply.split_once("\r\n\r\n").expect("a head");
    (status.expect("a number"), body.into())
}

/// Calls `look`, and gives what the agent reads.
fn look(port: u16, key: &str, fields: Value) -> String {
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "look", "arguments": fields}});
    let (status, body) = post(port, key, "", &call);
    assert_eq!(status, 200, "{body}");
    let reply: Value = serde_json::from_str(&body).expect("JSON");
    let text = reply["result"]["content"][0]["text"].as_str();
    text.unwrap_or_else(|| panic!("{reply}")).into()
}

fn list(place: &Place) -> Value {
    let list = fs::read_to_string(place.at("data").join(LIST)).expect("the list");
    serde_json::from_str(&list).expect("JSON")
}

#[test]
fn an_agent_is_the_same_one_after_dawai_started_again() {
    let place = Place::new();
    let mut dawai = Dawai::start(&place, "data", (0, 0));
    let first = key(&place);
    let text = look(dawai.agents, &first, json!({}));
    assert!(text.starts_with("You are Juniper. "), "{text}");
    // Before its first answer it was on disk already.
    let was = list(&place);
    let id = was["agents"][0]["id"].as_str().expect("an id");
    assert!(id.starts_with('a') && id.len() > 10, "{id}");
    dawai.stops("TERM");

    let again = Dawai::start(&place, "data", (0, 0));
    assert!(key(&place) == first, "the key is another one");
    let text = look(again.agents, &first, json!({"me": "juniper"}));
    assert!(text.starts_with("You are Juniper, as before."), "{text}");
    let text = look(again.agents, &first, json!({}));
    assert!(text.starts_with("You are Marlow. "), "{text}");
    let now = list(&place);
    assert_eq!(now["agents"][0], was["agents"][0]);
    assert_eq!(now["agents"].as_array().map(Vec::len), Some(2));
}

#[test]
fn only_this_user_can_read_the_key_and_dawai_never_says_it() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let key = key(&place);
    look(dawai.agents, &key, json!({}));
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

#[test]
fn damaged_files_dont_keep_it_from_starting() {
    let place = Place::new();
    let data = place.at("data");
    fs::create_dir_all(&data).expect("a folder");
    fs::write(data.join(KEY), "half a k").expect("it's ours");
    fs::write(data.join(LIST), "{\"agents\": [{\"id\"").expect("it's ours");
    // Left from a crash.
    fs::write(data.join(format!("{KEY}.new")), "").expect("it's ours");
    let dawai = Dawai::start(&place, "data", (0, 0));
    let text = look(dawai.agents, &key(&place), json!({"me": "Moss"}));
    assert!(text.starts_with("You are Moss. "), "{text}");
    assert!(data.join(format!("{LIST}.damaged")).exists());
}

#[test]
fn many_at_once_each_get_a_name_of_their_own() {
    let place = Place::new();
    let dawai = Dawai::start(&place, "data", (0, 0));
    let (port, key) = (dawai.agents, key(&place));
    let all: Vec<_> = (0..10)
        .map(|_| {
            let key = key.clone();
            std::thread::spawn(move || look(port, &key, json!({})))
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

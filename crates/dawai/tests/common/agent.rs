//! Agents that work on the song of a real dawai, over HTTP as their apps would. Each call is a connection of its own, one
//! after the other, so a test that fails can be played again. No key is ever in what a failed test prints.
#![allow(dead_code)] // each test program uses some of this

use super::common::{Dawai, Place, window_secret};
use super::window::Window;
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::Duration;

/// Only a fault takes this long.
const LONG: Duration = Duration::from_secs(30);

/// The key agents connect with, as dawai keeps it: the first line of its file.
pub fn key(place: &Place) -> String {
    let key = fs::read_to_string(place.at("data/agents-key")).expect("the key");
    key.lines().next().expect("a line").into()
}

#[derive(Clone)]
pub struct Agent {
    port: u16,
    key: String,
    pub name: String,
}

impl Agent {
    /// A new one, with the name its first look gave it.
    pub fn joins(place: &Place, dawai: &Dawai) -> Agent {
        let mut agent = Agent::again(place, dawai, "");
        let said = agent.taken("look", &json!({}));
        let name = said.strip_prefix("You are ").and_then(|rest| {
            let end = rest.find(['.', ','])?;
            Some(rest[..end].to_string())
        });
        agent.name = name.unwrap_or_else(|| panic!("it was given no name: {said}"));
        agent
    }

    /// One that was here before, such as after dawai started again. Without a name it passes none.
    pub fn again(place: &Place, dawai: &Dawai, name: &str) -> Agent {
        Agent::with_key(dawai, &key(place), name)
    }

    /// One that was given this key.
    pub fn with_key(dawai: &Dawai, key: &str, name: &str) -> Agent {
        Agent {
            port: dawai.agents,
            key: key.into(),
            name: name.into(),
        }
    }

    /// Calls a tool, which has to do it. Gives what the agent reads.
    pub fn does(&self, tool: &str, fields: Value) -> String {
        self.taken(tool, &self.signed(fields))
    }

    /// Calls a tool, which has to refuse it. Gives why.
    pub fn refused(&self, tool: &str, fields: Value) -> String {
        let fields = self.signed(fields);
        let (said, is_error) = self.call(tool, &fields);
        assert!(is_error, "{tool} {fields} wasn't refused:\n{said}");
        said
    }

    /// Calls a tool, and gives what the agent reads, whether it did it or refused.
    pub fn told(&self, tool: &str, fields: Value) -> String {
        self.call(tool, &self.signed(fields)).0
    }

    fn signed(&self, mut fields: Value) -> Value {
        if !self.name.is_empty() {
            fields["me"] = self.name.as_str().into();
        }
        fields
    }

    fn taken(&self, tool: &str, fields: &Value) -> String {
        let (said, is_error) = self.call(tool, fields);
        assert!(!is_error, "{tool} {fields} was refused:\n{said}");
        said
    }

    /// What it reads, and whether that's a refusal.
    fn call(&self, tool: &str, fields: &Value) -> (String, bool) {
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": fields}});
        let (status, body) = post(self.port, &self.key, "", &call);
        assert_eq!(status, 200, "{body}");
        let reply: Value = serde_json::from_str(&body).expect("JSON");
        let result = &reply["result"];
        let text = result["content"][0]["text"].as_str();
        let text = text.unwrap_or_else(|| panic!("{tool} {fields} gave no text: {reply}"));
        (text.into(), result["isError"] == true)
    }
}

/// Sends one request, with `more` lines in its head, and gives the status and the body.
pub fn post(port: u16, key: &str, more: &str, body: &Value) -> (u16, String) {
    let body = body.to_string();
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("it answers");
    stream.set_read_timeout(Some(LONG)).expect("it's open");
    let length = body.len();
    let head = format!(
        "POST /mcp/{key} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {length}\r\n{more}\r\n"
    );
    let sent = stream.write_all((head + &body).as_bytes());
    sent.expect("it's sent");
    let mut reply = String::new();
    stream.read_to_string(&mut reply).expect("it's text");
    let status = reply.split(' ').nth(1).expect("a status").parse();
    let (_, body) = reply.split_once("\r\n\r\n").expect("a head");
    (status.expect("a number"), body.into())
}

/// The number of a change, from the first line of a reply: `#12 ...`.
pub fn number(said: &str) -> u64 {
    let digits = said.strip_prefix('#').map(|rest| {
        let end = rest.find(|c: char| !c.is_ascii_digit());
        &rest[..end.unwrap_or(rest.len())]
    });
    let number = digits.and_then(|digits| digits.parse().ok());
    number.unwrap_or_else(|| panic!("it doesn't begin with a change's number:\n{said}"))
}

/// The person's window, just opened, and the song it was sent: every record, with its id.
pub fn person(dawai: &Dawai, place: &Place) -> (Window, Value) {
    let (window, whole) = opens(dawai, place);
    (window, whole["song"].clone())
}

/// The person's window, just opened, and everything it was sent about the song.
pub fn opens(dawai: &Dawai, place: &Place) -> (Window, Value) {
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (_, whole) = window.greet(&window_secret(&place.at("data")), None);
    assert!(whole["song"].is_array(), "it was sent no song");
    (window, whole)
}

/// The names a window lists as here, in its order.
pub fn listed(dawai: &Dawai, place: &Place) -> Vec<String> {
    let whole = opens(dawai, place).1;
    let people = whole["people"].as_array().expect("a list").iter();
    let names = people.map(|one| one["name"].as_str().expect("a name").into());
    names.collect()
}

/// The whole song, for comparing.
pub fn song(dawai: &Dawai, place: &Place) -> Value {
    person(dawai, place).1
}

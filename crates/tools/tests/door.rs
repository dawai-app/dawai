//! Who's let in, and what's said to the rest. It's asked as a browser, a broken program or somebody else would.

use serde_json::{Value, json};
use song::{Id, Kind, Nodes, Song, Step, Who};
use stage::{Ask, Asked, Refused, Stage};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use time::Ticks;
use tools::{Agents, Dawai, Door, Job, Key, Playback, Seen, Someone};

struct Stand(Stage);

impl Dawai for Stand {
    fn stage(&self) -> &Stage {
        &self.0
    }

    fn playback(&self) -> Playback {
        Playback {
            is_playing: false,
            at: Ticks(0),
        }
    }

    fn people(&self) -> Vec<Someone> {
        vec![]
    }

    fn joins(&mut self, _: &Who, _: &str) {}

    fn new_id(&mut self, kind: Kind) -> Id {
        self.0.make_steps(|song| song.new_id(kind))
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.0.edit(steps, ask)
    }

    fn take_seen(&mut self, _: &Who) -> Option<Seen> {
        None
    }

    fn keep_seen(&mut self, _: &Who, _: Seen) {}
}

struct There {
    port: u16,
    key: Key,
}

fn open() -> There {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let key = Key::new().unwrap();
    let song = Mutex::new(Stand(Stage::new(
        Song::new(Arc::new(Nodes::default())),
        48_000.0,
    )));
    let ask = move |job: Job| {
        job(&mut *song.lock().unwrap());
        Ok(())
    };
    let door = Door {
        key: key.clone(),
        agents: Agents::new(None, |_| Ok(())).unwrap(),
        ask: Box::new(ask),
    };
    tools::open(listener, door).unwrap();
    There { port, key }
}

impl There {
    fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        stream
    }

    /// `KEY` and `PORT` in it become the real ones. Gives the status and all of what came, until it closed.
    fn sends(&self, request: &str) -> (u16, String) {
        let request = request
            .replace("KEY", self.key.secret())
            .replace("PORT", &self.port.to_string());
        let mut stream = self.connect();
        // It can have refused it before it has all of it.
        let _ = stream.write_all(request.as_bytes());
        let mut reply = String::new();
        stream.read_to_string(&mut reply).unwrap();
        assert!(
            !reply.contains(self.key.secret()),
            "the key is in what it answered"
        );
        (status(&reply), reply)
    }
}

fn status(reply: &str) -> u16 {
    reply.split(' ').nth(1).unwrap().parse().unwrap()
}

fn ping() -> String {
    json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}).to_string()
}

/// One that's right, with this in the place of its first line and its `Host`.
fn request(line: &str, host: &str, more: &str) -> String {
    let body = ping();
    let length = body.len();
    format!(
        "{line} HTTP/1.1\r\n{host}Connection: close\r\nContent-Length: {length}\r\n{more}\r\n{body}"
    )
}

const LINE: &str = "POST /mcp/KEY";
const HOST: &str = "Host: 127.0.0.1:PORT\r\n";

#[test]
fn whoever_has_the_key_is_let_in_and_nobody_else() {
    let there = open();
    for (line, host, more, expected) in [
        (LINE, HOST, "", 200),
        (LINE, "Host: LocalHost:PORT\r\n", "", 200),
        // Web pages, also with the right key, and with an address of their own that leads here.
        (LINE, HOST, "Origin: http://127.0.0.1:PORT\r\n", 403),
        (LINE, HOST, "Origin: null\r\n", 403),
        (LINE, "Host: evil.example:PORT\r\n", "", 403),
        (LINE, "Host: 127.0.0.1\r\n", "", 403),
        (LINE, "Host: 127.0.0.1:1\r\n", "", 403),
        (LINE, "", "", 403),
        (
            LINE,
            "Host: 127.0.0.1:PORT\r\nHost: 127.0.0.1:PORT\r\n",
            "",
            400,
        ),
        ("POST /mcp/0123456789abcdef0123456789abcdef", HOST, "", 410),
        ("POST /mcp/", HOST, "", 410),
        ("POST /mcp/KEY/", HOST, "", 410),
        ("GET /mcp/wrong", HOST, "", 410),
        ("POST /", HOST, "", 404),
        ("GET /mcp/KEY", HOST, "", 405),
        ("DELETE /mcp/KEY", HOST, "", 405),
    ] {
        let (got, _) = there.sends(&request(line, host, more));
        assert_eq!(got, expected, "{line} {host} {more}");
    }
}

#[test]
fn what_isnt_a_whole_request_is_refused() {
    let there = open();
    let begins = format!("{LINE} HTTP/1.1\r\n{HOST}");
    let long = "x".repeat(17 << 10);
    let many = "a: b\r\n".repeat(101);
    for (request, expected) in [
        ("hello\r\n\r\n".into(), 400),
        (format!("{begins}\r\n"), 411),
        (
            format!("{begins}Transfer-Encoding: chunked\r\n\r\n0\r\n\r\n"),
            411,
        ),
        (format!("{begins}Content-Length: +2\r\n\r\n{{}}"), 400),
        (
            format!("{begins}Content-Length: 2\r\nContent-Length: 3\r\n\r\n{{}}"),
            400,
        ),
        (format!("{begins}Content-Length: 4194305\r\n\r\n"), 413),
        (
            format!("{begins}Content-Length: 99999999999999999999999\r\n\r\n"),
            413,
        ),
        (format!("{begins}Long: {long}\r\n\r\n"), 431),
        (format!("{begins}Long: {long}"), 431),
        (format!("{begins}{many}\r\n"), 431),
    ] {
        assert_eq!(there.sends(&request).0, expected, "{:.90}", request);
    }
}

#[test]
fn a_long_message_that_isnt_too_long_is_read_whole() {
    let there = open();
    let id = "x".repeat((4 << 20) - 100);
    let body = json!({"jsonrpc": "2.0", "id": id, "method": "ping"}).to_string();
    let length = body.len();
    let (got, reply) = there.sends(&format!(
        "{LINE} HTTP/1.1\r\n{HOST}Connection: close\r\nContent-Length: {length}\r\n\r\n{body}"
    ));
    assert_eq!(got, 200);
    let answer: Value = serde_json::from_str(reply.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert!(answer["id"] == id.as_str());
}

/// Reads one reply from a connection that stays open.
fn reply(stream: &mut TcpStream) -> String {
    let mut reply = vec![];
    let mut byte = [0];
    while !reply.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).unwrap();
        reply.push(byte[0]);
    }
    let head = String::from_utf8(reply).unwrap();
    let length = head
        .split("Content-Length: ")
        .nth(1)
        .unwrap()
        .split('\r')
        .next()
        .unwrap();
    let mut body = vec![0; length.parse().unwrap()];
    stream.read_exact(&mut body).unwrap();
    head + &String::from_utf8(body).unwrap()
}

#[test]
fn one_connection_can_ask_again_and_requests_can_come_in_pieces() {
    let there = open();
    let mut stream = there.connect();
    let body = ping();
    let begins = format!(
        "{LINE} HTTP/1.1\r\n{HOST}Content-Length: {}\r\n",
        body.len()
    );
    let begins = begins
        .replace("KEY", there.key.secret())
        .replace("PORT", &there.port.to_string());
    // Two together, and the second in pieces.
    let whole = format!("{begins}\r\n{body}");
    let (first, rest) = whole.split_at(whole.len() - 5);
    stream
        .write_all((whole.clone() + &first[..30]).as_bytes())
        .unwrap();
    assert_eq!(status(&reply(&mut stream)), 200);
    for piece in [&first[30..], rest] {
        std::thread::sleep(Duration::from_millis(20));
        stream.write_all(piece.as_bytes()).unwrap();
    }
    assert_eq!(status(&reply(&mut stream)), 200);
    // One that asks first whether it may send the message.
    stream
        .write_all(format!("{begins}Expect: 100-continue\r\n\r\n").as_bytes())
        .unwrap();
    let mut go_on = [0; 25];
    stream.read_exact(&mut go_on).unwrap();
    assert_eq!(&go_on, b"HTTP/1.1 100 Continue\r\n\r\n");
    stream.write_all(body.as_bytes()).unwrap();
    assert_eq!(status(&reply(&mut stream)), 200);
}

#[test]
fn half_a_request_is_given_up_on_and_too_many_connections_are_refused() {
    let there = open();
    let since = Instant::now();
    let mut half = there.connect();
    half.write_all(b"POST /mcp/").unwrap();
    // These say nothing at all. With the one above, they're all it has room for.
    let quiet: Vec<_> = (0..63).map(|_| there.connect()).collect();
    let mut more = there.connect();
    let mut said = String::new();
    more.read_to_string(&mut said).unwrap();
    assert_eq!(status(&said), 503);
    drop(quiet);

    let mut said = String::new();
    half.read_to_string(&mut said).unwrap();
    assert_eq!(status(&said), 408);
    assert!(since.elapsed() >= Duration::from_secs(5));
    // There's room again.
    assert_eq!(there.sends(&request(LINE, HOST, "")).0, 200);
}

//! Who's let in, and what's said to the rest. It's asked as a browser, a broken program or somebody else would.

use serde_json::{Value, json};
use song::{Nodes, Song, Step, Who};
use stage::{Ask, Asked, Refused, Stage};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use time::Ticks;
use tools::{Agents, Bell, Dawai, Door, Job, Key, Lock, Playback, Seen, Someone, Within};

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

    fn undo(&mut self, _: u64, _: stage::Ask) -> Result<stage::Asked, stage::Refused> {
        unreachable!("nothing is undone here")
    }

    fn draft(&mut self, make: &mut dyn FnMut(&mut Song)) {
        self.0.make_steps(make)
    }

    fn edit(&mut self, steps: Vec<Step>, ask: Ask) -> Result<Option<Asked>, Refused> {
        self.0.edit(steps, ask)
    }

    fn is_loaded(&self, _: song::Id) -> bool {
        true
    }

    fn recording(&self, _: &str) -> Result<tools::Recording, tools::NotHere> {
        Err(tools::NotHere::Missing)
    }

    fn works(&mut self, _: Box<dyn FnOnce() + Send>) -> Result<(), String> {
        Err("nothing slow is done here".into())
    }

    fn render(
        &mut self,
        _: song::Records,
        _: tools::ToHear,
        _: tools::Listens,
    ) -> Result<(), String> {
        Err("nothing is rendered here".into())
    }

    fn take_seen(&mut self, _: &Who) -> Option<Seen> {
        None
    }

    fn keep_seen(&mut self, _: &Who, _: Seen) {}
}

struct There {
    port: u16,
    key: Key,
    lock: Lock,
}

fn open() -> There {
    waits(Within::default())
}

fn waits(within: Within) -> There {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let key = Key::new().unwrap();
    let lock = Lock::new(key.clone());
    let song = Mutex::new(Stand(Stage::new(
        Song::new(Arc::new(Nodes::default())),
        48_000.0,
    )));
    let ask = move |job: Job| {
        job(&mut *song.lock().unwrap());
        Ok(())
    };
    let door = Door {
        lock: lock.clone(),
        agents: Agents::new(None, |_| Ok(())).unwrap(),
        ask: Box::new(ask),
        bell: Bell::default(),
        within,
    };
    tools::open(listener, door).unwrap();
    There { port, key, lock }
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

/// Also on a connection that was let in with the old one.
#[test]
fn a_new_key_is_the_only_one_from_the_moment_the_lock_has_it() {
    let mut there = open();
    let body = ping();
    let length = body.len();
    let old = there.key.secret().to_string();
    let again = format!(
        "POST /mcp/{old} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: {length}\r\n\r\n{body}",
        there.port
    );
    let mut stream = there.connect();
    stream.write_all(again.as_bytes()).unwrap();
    let mut piece = [0; 4096];
    let many = stream.read(&mut piece).unwrap();
    assert_eq!(status(&String::from_utf8_lossy(&piece[..many])), 200);

    let new = Key::new().unwrap();
    there.lock.takes(new.clone());
    stream.write_all(again.as_bytes()).unwrap();
    let mut reply = String::new();
    stream.read_to_string(&mut reply).unwrap();
    assert_eq!(status(&reply), 410);
    assert!(
        !reply.contains(&old) && !reply.contains(new.secret()),
        "a key is in what it answered"
    );
    assert!(reply.contains("Ask the person for the new one"), "{reply}");
    assert_eq!(there.sends(&request(LINE, HOST, "")).0, 410);
    there.key = new;
    assert_eq!(there.sends(&request(LINE, HOST, "")).0, 200);
}

/// The instructions are the one thing that needs no key.
#[test]
fn the_instructions_are_for_anyone_on_this_mac_but_no_web_page() {
    let there = open();
    let asks = |line: &str, host: &str, more: &str| there.sends(&request(line, host, more));
    for more in ["", "Sec-Fetch-Site: none\r\n"] {
        // What comes with it, here a whole message, isn't answered.
        let (got, reply) = asks("GET /SKILL.md", HOST, more);
        assert_eq!(got, 200, "{more}");
        let (head, text) = reply.split_once("\r\n\r\n").unwrap();
        assert!(head.contains("Content-Type: text/plain"), "{head}");
        assert!(text == tools::SKILL, "it isn't the file, whole");
    }
    for (line, host, more, expected) in [
        ("GET /SKILL.md", HOST, "Origin: null\r\n", 403),
        ("GET /SKILL.md", HOST, "Sec-Fetch-Site: cross-site\r\n", 403),
        ("GET /SKILL.md", "Host: evil.example:PORT\r\n", "", 403),
        // All the rest is as it was.
        ("POST /SKILL.md", HOST, "", 404),
        ("GET /skills", HOST, "", 404),
        ("GET /mcp/KEY/SKILL.md", HOST, "", 410),
        ("GET /mcp/KEY", HOST, "", 405),
    ] {
        assert_eq!(asks(line, host, more).0, expected, "{line} {host} {more}");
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
        // With a length too, each could tell where it ends another way.
        (
            format!("{begins}Transfer-Encoding: chunked\r\nContent-Length: 2\r\n\r\n{{}}"),
            411,
        ),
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
fn too_many_connections_are_refused_until_there_is_room() {
    let there = open();
    // These say nothing at all, and they're all it has room for.
    let quiet: Vec<_> = (0..64).map(|_| there.connect()).collect();
    let mut said = String::new();
    there.connect().read_to_string(&mut said).unwrap();
    assert_eq!(status(&said), 503);
    drop(quiet);
    // It notices in a moment that they're gone.
    let since = Instant::now();
    // Until then it closes without reading, so there may be no reply to read.
    let is_let_in = || {
        let mut stream = there.connect();
        let (mut said, line) = (String::new(), LINE.replace("KEY", "wrong"));
        let host = HOST.replace("PORT", &there.port.to_string());
        let _ = stream.write_all(request(&line, &host, "").as_bytes());
        let _ = stream.read_to_string(&mut said);
        said.starts_with("HTTP/1.1 410")
    };
    while !is_let_in() {
        assert!(
            since.elapsed() < Duration::from_secs(30),
            "there's never room again"
        );
    }
}

/// Only one of the two is short each time. With the other it would take longer than this waits for a reply.
#[test]
fn half_a_request_is_given_up_on() {
    let (short, long) = (Duration::from_millis(100), Duration::from_secs(60));
    let head = format!("{LINE} HTTP/1.1\r\n{HOST}Content-Length: 9\r\n\r\nhalf");
    for (half, head, body) in [("POST /mcp/", short, long), (head.as_str(), long, short)] {
        let there = waits(Within { head, body });
        let since = Instant::now();
        assert_eq!(there.sends(half).0, 408);
        assert!(since.elapsed() >= short);
    }
    let (head, body) = (Duration::from_secs(5), Duration::from_secs(10));
    assert_eq!(Within::default(), Within { head, body });
}

/// The limit is for all of it, or one that sends a byte now and then would have a connection for good.
#[test]
fn a_byte_now_and_then_doesnt_make_it_wait_longer() {
    let short = Duration::from_millis(100);
    let there = waits(Within {
        head: short,
        body: short,
    });
    let head = format!("{LINE} HTTP/1.1\r\n{HOST}Content-Length: 1000\r\n\r\n")
        .replace("KEY", there.key.secret())
        .replace("PORT", &there.port.to_string());
    for begins in ["POST /mcp/", &head] {
        let mut stream = there.connect();
        stream
            .set_read_timeout(Some(Duration::from_millis(5)))
            .unwrap();
        stream.write_all(begins.as_bytes()).unwrap();
        let mut reply = [0; 12];
        // Some 3 seconds, if it never gives up.
        let gave_up = (0..500).any(|_| {
            let _ = stream.write_all(b"a"); // it may just have closed
            stream.read_exact(&mut reply).is_ok()
        });
        assert!(gave_up, "it goes on waiting");
        assert_eq!(&reply, b"HTTP/1.1 408");
    }
}

//! A sound file on its way in: who may bring one, how it ends, and that nobody waits for it. What's done with it is tested in
//! `crates/dawai/tests/from_window.rs`.
use common::{Desk, PAGE, SECRET, Window};
use link::{Cant, NotTaken, TakesFile};
use serde_json::{Value, json};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

mod common;

/// Only a fault takes this long.
const LONG: Duration = Duration::from_secs(20);

/// Hangs in each piece until it's told to go on, as on a slow disk. Then it reads for as long as it's wanted.
struct Slow {
    says: Sender<&'static str>,
    goes_on: Receiver<()>,
}

impl TakesFile for Slow {
    fn begins(&mut self, _: u64) -> Result<(), NotTaken> {
        Ok(())
    }

    fn piece(&mut self, _: &[u8]) -> Result<(), NotTaken> {
        self.says.send("a piece").unwrap();
        self.goes_on.recv_timeout(LONG).unwrap();
        Ok(())
    }

    fn read(&mut self, is_wanted: &dyn Fn() -> bool) -> Result<(), NotTaken> {
        self.says.send("reads").unwrap();
        let until = Instant::now() + LONG;
        while is_wanted() {
            assert!(Instant::now() < until, "nobody stopped it");
            thread::sleep(Duration::from_millis(1));
        }
        self.says.send("stopped").unwrap();
        Err(NotTaken::new(Cant::Stopped, "It was stopped", "Try again"))
    }
}

/// The desk takes one more file. Gives what's heard of it, and what lets it go on.
fn takes(desk: &Desk) -> (Receiver<&'static str>, Sender<()>) {
    let ((says, said), (go, goes_on)) = (channel(), channel());
    desk.does(move |dawai| dawai.takes = Some(Box::new(Slow { says, goes_on })));
    (said, go)
}

fn hello(window: &Value, bytes: u64) -> Value {
    let file = json!({"name": "break.wav", "bytes": bytes});
    json!({"is": "hello", "version": 1, "secret": SECRET, "window": window, "file": file})
}

/// A window that's in, and what it's called.
fn greeted(desk: &Desk) -> (Window, Value) {
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    (window, hello["window"].clone())
}

/// It's told of on the song's thread a moment later.
fn are_over(desk: &Desk, how_many: usize) {
    let until = Instant::now() + LONG;
    while desk.does(|dawai| dawai.over) < how_many {
        assert!(Instant::now() < until, "it isn't over");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_pause_never_waits_for_a_file_and_a_goodbye_stops_it_wherever_it_is() {
    let desk = Desk::new();
    let (mut window, name) = greeted(&desk);
    let mut is_answered = || {
        for what in ["play", "pause"] {
            let ask = window.asks(json!({ "is": what }));
            window.until(ask);
        }
    };
    let (said, go) = takes(&desk);
    let mut file = desk.window();
    file.say(&hello(&name, 10));
    file.hears("ready");
    file.say_bytes(b"12345");
    // It hangs in the first piece, and then it reads.
    assert_eq!(said.recv_timeout(LONG), Ok("a piece"));
    is_answered();
    go.send(()).unwrap();
    assert_eq!(file.hears("took")["bytes"], 5);
    file.say_bytes(b"67890");
    go.send(()).unwrap();
    assert_eq!(file.hears("took")["bytes"], 10);
    assert_eq!(said.recv_timeout(LONG), Ok("a piece"));
    assert_eq!(said.recv_timeout(LONG), Ok("reads"));
    is_answered();
    file.close();
    assert_eq!(said.recv_timeout(LONG), Ok("stopped"));
    are_over(&desk, 1);

    // The goodbye comes right behind the last piece, before anything is read.
    let (said, go) = takes(&desk);
    let mut file = desk.window();
    file.say(&hello(&name, 5));
    file.hears("ready");
    file.say_bytes(b"12345");
    file.close();
    go.send(()).unwrap();
    for expected in ["a piece", "reads", "stopped"] {
        assert_eq!(said.recv_timeout(LONG), Ok(expected));
    }
    are_over(&desk, 2);

    // Another song is opened, and its window goes too.
    let (said, go) = takes(&desk);
    let mut file = desk.window();
    file.say(&hello(&name, 5));
    file.hears("ready");
    file.say_bytes(b"12345");
    go.send(()).unwrap();
    assert_eq!(said.recv_timeout(LONG), Ok("a piece"));
    assert_eq!(said.recv_timeout(LONG), Ok("reads"));
    desk.does(|dawai| dawai.run += 1);
    assert_eq!(said.recv_timeout(LONG), Ok("stopped"));
}

#[test]
fn only_a_window_thats_in_brings_a_file_and_one_at_a_time() {
    let desk = Desk::new();
    let (_window, name) = greeted(&desk);
    let no = |hello: Value| {
        let mut file = desk.window();
        file.say(&hello);
        let no = file.hear();
        assert!(no.is_none() || file.hear().is_none(), "it's closed");
        no
    };
    let mut wrong = hello(&name, 5);
    wrong["secret"] = "a secre".into();
    let said = no(wrong).expect("it says why");
    assert_eq!((&said["is"], said.get("why")), (&json!("no"), None));
    assert!(Window::at(desk.port, Some("http://example.com")).is_err());
    assert!(Window::at(desk.port, Some(PAGE)).is_ok());
    assert_eq!(no(hello(&json!("w9"), 5)), None);
    let mut nameless = hello(&name, 5);
    nameless["file"] = json!({"bytes": 5});
    assert_eq!(no(nameless), None);
    let said = no(hello(&name, 5)).expect("it says why");
    assert_eq!(
        (&said["is"], &said["why"]),
        (&json!("no"), &json!("no_folder"))
    );

    let (_said, _go) = takes(&desk);
    let mut first = desk.window();
    first.say(&hello(&name, 5));
    first.hears("ready");
    let said = no(hello(&name, 5)).expect("it says why");
    assert_eq!(said["why"], "busy");
    drop(first);
    are_over(&desk, 1);

    // More than it said, and what no window of ours says. Nothing of either is ever read.
    let (said, go) = takes(&desk);
    let mut file = desk.window();
    file.say(&hello(&name, 5));
    file.hears("ready");
    file.say_bytes(b"123");
    go.send(()).unwrap();
    file.hears("took");
    file.say_bytes(b"456");
    assert_eq!(file.hears("no")["why"], "damaged");
    assert_eq!(file.hear(), None);
    are_over(&desk, 2);
    assert_eq!(said.iter().collect::<Vec<_>>(), ["a piece"]);
    let long = vec![0; (1 << 20) + 1];
    let says: [&dyn Fn(&mut Window); 2] =
        [&|file| file.say_text("{}"), &|file| file.say_bytes(&long)];
    for (n, say) in says.into_iter().enumerate() {
        let (said, _go) = takes(&desk);
        let mut file = desk.window();
        file.say(&hello(&name, 2 << 20));
        file.hears("ready");
        say(&mut file);
        assert_eq!(file.hear(), None);
        are_over(&desk, 3 + n);
        assert_eq!(said.iter().count(), 0);
    }
    // And only this kind of connection takes bytes at all.
    let (mut window, _) = greeted(&desk);
    window.say_bytes(b"12345");
    assert_eq!(window.hear(), None);
}

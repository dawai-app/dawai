//! Who's let in, coming back after a break, and how a connection ends.
use common::{Desk, FAULT, PAGE, SECRET, Window, example};
use link::{
    App, Beside, BringsRack, BringsSound, Browses, CantPick, Coming, Door, Heard, NotTaken,
    PickFor, TakesFile,
};
use link::{
    FoundInside, FoundRows, FoundSongs, FoundSounds, Listed, NotDone, NotInside, WantsInside,
    WantsRows, WantsSounds,
};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::Write;
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

mod common;

fn adds(at: i64) -> Value {
    let tempo = json!({"id": "?new", "kind": "tempo", "at": at, "bpm": 90, "then": "hold"});
    json!({"is": "edit", "steps": [{ "make": tempo }]})
}

fn back(run: &str, window: &str, answered: u64) -> Option<Value> {
    Some(json!({"run": run, "window": window, "answered": answered}))
}

#[test]
fn only_who_knows_the_secret_is_let_in() {
    let desk = Desk::new();
    let no = |hello: Value| {
        let mut window = desk.window();
        window.say(&hello);
        let no = window.hears("no");
        assert_eq!(window.hear(), None, "it's closed");
        assert_eq!(no["version"], 1);
        no["wrong"].as_str().unwrap().to_string()
    };
    for secret in ["", "a secre", "a secret ", "A secret"] {
        let wrong = no(json!({"is": "hello", "version": 1, "secret": secret}));
        assert!(wrong.contains("secret"), "{wrong}");
    }
    no(json!({"is": "hello", "version": 1}));
    let wrong = no(json!({"is": "hello", "version": 2, "secret": SECRET}));
    assert!(wrong.contains("another version"), "{wrong}");
    // Whatever isn't hello ends it too.
    no(json!({"is": "play", "ask": 1}));
    assert!(!desk.does(|dawai| dawai.stage.is_playing()));
}

#[test]
fn a_web_page_it_was_not_told_of_is_refused() {
    let desk = Desk::new();
    for page in [
        "null",
        "file://",
        "http://example.com",
        "dawai://window.example.com",
        "http://127.0.0.1",
    ] {
        let refused = Window::at(desk.port, Some(page)).err();
        assert!(refused.expect(page).contains("403"), "{page}");
    }
    // A program that isn't a browser says no address. It needs the secret like everyone.
    for page in [None, Some(PAGE)] {
        Window::at(desk.port, page).unwrap().greet(SECRET, None);
    }
    for never in [
        "null",
        "file://",
        "file:///a/b",
        "",
        "dawai",
        "http://",
        "http://127.0.0.1:5000/",
    ] {
        assert!(link::Door::allows(never).is_err(), "{never}");
    }
    for fine in [PAGE, "http://127.0.0.1:5000"] {
        assert_eq!(link::Door::allows(fine), Ok(()));
    }
}

#[test]
fn a_window_that_comes_back_hears_what_it_missed() {
    let desk = Desk::new();
    let mut before = desk.window();
    before.greet(SECRET, None);
    let first = before.asks(adds(4));
    before.until(first);
    // It never reads these answers.
    let [second, refused, play] =
        [adds(8), adds(8), json!({"is": "play"})].map(|ask| before.asks(ask));
    while desk.does(|dawai| !dawai.stage.is_playing()) {}

    let mut after = desk.window();
    let (hello, whole) = after.greet(SECRET, back("run 1", "w1", first));
    assert_eq!(hello["window"], "w1");
    assert_eq!(hello["back"], json!({ "until": play }));
    let answers = whole["answers"].as_array().unwrap();
    let asks = answers.iter().map(|answer| answer["ask"].as_u64().unwrap());
    assert_eq!(asks.collect::<Vec<_>>(), [second, refused, play]);
    assert_eq!(
        (&answers[0]["number"], &answers[1]["is"]),
        (&json!(2), &json!("refused"))
    );
    assert!(answers[0]["ids"]["?new"].is_string());
    // Nothing more is taken from the old connection.
    before.say(&json!({"is": "pause", "ask": play + 1}));
    while before.hear().is_some() {}
    assert!(desk.does(|dawai| dawai.stage.is_playing()));

    // Another run, or a window nobody knows: it's told nothing about what it asked.
    for unknown in [back("run 0", "w1", 0), back("run 1", "w9", 0)] {
        let (hello, _) = desk.window().greet(SECRET, unknown);
        assert_eq!(hello.get("back"), None);
        assert_ne!(hello["window"], "w1");
    }
}

/// Wherever it breaks, each request is answered once, or known never to have been made.
#[test]
fn a_break_anywhere_loses_no_answer() {
    // All five answers come in ten messages.
    for heard in 0..=10 {
        let desk = Desk::new();
        let mut before = desk.window();
        before.greet(SECRET, None);
        let asks = [
            adds(4),
            adds(4),
            json!({"is": "play"}),
            adds(8),
            json!({"is": "pause"}),
        ];
        let last = asks.map(|ask| before.asks(ask))[4];
        let (mut had, mut after) = (vec![], desk.window());
        let mut take = |message: &Value| {
            let inside = message.get("answer").unwrap_or(message);
            had.extend(inside["ask"].as_u64());
        };
        (0..heard)
            .filter_map(|_| before.hear())
            .for_each(|m| take(&m));
        drop(before);
        assert!(heard < 10 || had.len() == 5);
        let answered = had.last().copied().unwrap_or(0);
        let (hello, whole) = after.greet(SECRET, back("run 1", "w1", answered));
        let until = hello["back"]["until"].as_u64().unwrap();
        let answers = whole["answers"].as_array().unwrap().iter();
        had.extend(answers.map(|answer| answer["ask"].as_u64().unwrap()));
        assert_eq!(
            had,
            (1..=until).collect::<Vec<_>>(),
            "after {heard} messages"
        );
        assert!(until <= last);
    }
}

/// Those that went long ago aren't remembered, or they'd add up for as long as dawai runs.
#[test]
fn only_the_last_windows_that_went_are_known_again() {
    let desk = Desk::new();
    for n in 1..=22 {
        let mut window = desk.window();
        let (hello, _) = window.greet(SECRET, None);
        assert_eq!(hello["window"], format!("w{n}"));
        window.say_text("this ends it");
        while window.hear().is_some() {}
    }
    let known = |name| {
        let (hello, _) = desk.window().greet(SECRET, back("run 1", name, 0));
        hello.get("back").is_some()
    };
    assert_eq!(["w1", "w22", "w10"].map(known), [false, true, true]);
}

#[test]
fn a_window_that_missed_too_many_answers_is_told_nothing() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    for n in 0..101 {
        window.asks(json!({"is": "jump", "at": n}));
    }
    window.until(101);
    let (hello, whole) = desk.window().greet(SECRET, back("run 1", "w1", 1));
    assert_eq!(hello["back"], json!({"until": 101}));
    assert_eq!(whole["answers"].as_array().unwrap().len(), 100);
    let (hello, whole) = desk.window().greet(SECRET, back("run 1", "w1", 0));
    assert_eq!((hello.get("back"), &whole["answers"]), (None, &json!([])));
}

#[test]
fn after_a_fault_everything_is_answered_with_the_one_reason() {
    let desk = Desk::new();
    let [mut one, mut two] = [desk.window(), desk.window()];
    one.greet(SECRET, None);
    two.greet(SECRET, None);
    desk.fault();
    for window in [&mut one, &mut two] {
        let fault = json!({"is": "fault", "wrong": "It has stopped", "fix": FAULT.fix});
        assert_eq!(window.hears("fault"), fault);
        for asks in [adds(4), json!({"is": "play"}), json!({"is": "dance"})] {
            let ask = window.asks(asks);
            let refused = window.hears("refused");
            assert_eq!(refused["ask"], ask);
            assert_eq!(refused["wrong"], "It has stopped");
        }
    }
    let mut later = desk.window();
    later.say(&json!({"is": "hello", "version": 1, "secret": SECRET}));
    later.hears("hello");
    later.hears("fault");
}

#[test]
fn it_says_that_it_stops() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    desk.stop();
    window.hears("stopping");
    assert_eq!(window.hear(), None);
}

#[test]
fn a_ping_is_answered_between_messages_and_nonsense_ends_the_connection() {
    let desk = Desk::new();
    let mut window = desk.window();
    window.greet(SECRET, None);
    for n in 1..=100 {
        window.ping();
        let ask = window.asks(adds(n));
        window.until(ask);
    }
    for nonsense in ["[1]", "no json", "{}"] {
        let mut window = desk.window();
        window.greet(SECRET, None);
        window.say_text(nonsense);
        while window.hear().is_some() {}
    }
    let mut window = desk.window();
    window.greet(SECRET, None);
    window.stream().write_all(&[0xff; 64]).unwrap();
    while window.hear().is_some() {}
    // Nobody else noticed.
    desk.window().greet(SECRET, None);
}

#[test]
fn that_a_person_is_here_reaches_dawai_and_gets_no_answer_also_after_a_fault() {
    let desk = Desk::new();
    let mut window = desk.window();
    let (hello, _) = window.greet(SECRET, None);
    assert!(hello["takes"].as_array().unwrap().contains(&json!("here")));
    let here = common::example("window-here");
    window.say(&here);
    let ask = window.asks(json!({"is": "find", "for": "x"}));
    let said = window.until(ask);
    assert_eq!(said.len(), 1, "only the other one's answer: {said:?}");
    assert_eq!(desk.does(|dawai| dawai.here), 1);

    desk.fault();
    window.hears("fault");
    window.say(&here);
    let ask = window.asks(json!({"is": "find", "for": "x"}));
    assert_eq!(window.until(ask).len(), 1, "and the connection holds");
}

const APP: &str = "made-new-at-each-start";
/// Only a fault takes this long.
const LONG: Duration = Duration::from_secs(20);

/// There are no folders, and nobody is told of any.
struct Nobodys;

impl Browses for Nobodys {
    fn folders(&self) -> Listed {
        Listed::default()
    }
    fn reads(&self, _: u64, _: bool) -> bool {
        false
    }
    fn takes_out(&self, _: u64) -> bool {
        false
    }
    fn finds(&self, _: &WantsSounds) -> Option<FoundSounds> {
        None
    }
    fn rows(&self, _: &WantsRows) -> Option<FoundRows> {
        None
    }
    fn finds_songs(&self, _: &str) -> FoundSongs {
        FoundSongs::default()
    }
    fn renames(&self, _: u64, _: String, _: Box<dyn FnOnce(Result<(), NotDone>) + Send>) {}
    fn bins(&self, _: u64, _: Box<dyn FnOnce(Result<(), NotDone>) + Send>) {}
    fn shows_song(&self, _: u64, _: Box<dyn FnOnce(Result<(), NotDone>) + Send>) {}
    fn looks_inside(
        &self,
        _: WantsInside,
        _: Box<dyn FnOnce(Result<FoundInside, NotInside>) + Send>,
    ) {
    }
    fn shows(&self, _: u64, _: Vec<u64>) {}
    fn lengths(&self, _: u64) -> Vec<(u64, f64)> {
        vec![]
    }
    fn waits(&self, seen: u64) -> u64 {
        std::thread::sleep(Duration::from_millis(10));
        seen
    }
    fn leaves(&self, _: u64) {}
    fn sound(&self, number: u64) -> Option<Box<dyn BringsSound>> {
        let comes = match number {
            7 => vec![Coming::Begins(5), Coming::Piece(vec![1; 5]), Coming::End],
            8 => vec![Coming::Begins(5), Coming::Piece(vec![1; 4]), Coming::End],
            9 => vec![Coming::Begins(5), Coming::Piece(vec![1; 6]), Coming::End],
            _ => return None,
        };
        Some(Box::new(Comes(comes.into())))
    }
}

/// A sound of which this comes.
struct Comes(VecDeque<Coming>);

impl BringsSound for Comes {
    fn name(&self) -> String {
        "kick.wav".into()
    }
    fn next(&mut self, _: Duration) -> Result<Coming, NotTaken> {
        Ok(self.0.pop_front().expect("nothing comes after the end"))
    }
}

/// Says so once it reads.
struct Reads(Sender<()>);

impl TakesFile for Reads {
    fn begins(&mut self, bytes: u64) -> Result<(), NotTaken> {
        assert_eq!(bytes, 5);
        Ok(())
    }
    fn piece(&mut self, _: &[u8]) -> Result<(), NotTaken> {
        Ok(())
    }
    fn read(&mut self, _: &dyn Fn() -> bool) -> Result<(), NotTaken> {
        self.0.send(()).unwrap();
        Ok(())
    }
}

/// A file can change while it's read, and then nothing of it is used.
#[test]
fn a_sound_from_a_folder_is_only_used_if_all_of_it_came() {
    let (port, _brought, told) = with_app();
    let mut hello = example("window-hello-sound");
    hello["secret"] = SECRET.into();
    for (number, is_whole) in [(7, true), (8, false), (9, false)] {
        hello["sound"] = number.into();
        let mut window = Window::at(port, Some(PAGE)).unwrap();
        window.say(&hello);
        let (reads, was_read) = channel();
        match told.recv_timeout(LONG) {
            Ok(Heard::CameWithFile { name, takes, .. }) => {
                assert_eq!(name, "kick.wav");
                takes.send(Box::new(Reads(reads))).unwrap();
            }
            _ => panic!("the song isn't asked"),
        }
        assert_eq!(window.hears("ready")["bytes"], 5);
        if is_whole {
            assert_eq!(window.hears("took")["bytes"], 5);
            assert!(matches!(told.recv_timeout(LONG), Ok(Heard::HasRead { .. })));
            drop(window);
        } else {
            let no = window.hears("no");
            let wrong = "kick.wav: The file changed while dawai read it";
            assert_eq!(
                (&no["why"], &no["wrong"]),
                (&json!("failed"), &json!(wrong))
            );
            assert_eq!(window.hear(), None);
        }
        assert!(matches!(told.recv_timeout(LONG), Ok(Heard::Gone { .. })));
        assert_eq!(was_read.try_iter().count(), usize::from(is_whole));
    }
}

/// Goes on until nobody wants it any more.
struct Endless;

impl BringsRack for Endless {
    fn brings(&mut self, is_wanted: &dyn Fn() -> bool) -> Result<(), NotTaken> {
        while is_wanted() {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

#[test]
fn a_window_that_goes_cancels_the_rack_it_wanted() {
    let (port, _brought, told) = with_app();
    let says = |hello: &Value| {
        let mut window = Window::at(port, Some(PAGE)).unwrap();
        window.say(hello);
        window
    };
    let mut hello = example("window-hello-rack-instead");
    hello["secret"] = SECRET.into();
    let mut window = says(&hello);
    match told.recv_timeout(LONG) {
        Ok(Heard::CameForRack {
            window,
            saved,
            instead,
            takes,
            ..
        }) => {
            let its = (
                window.as_str(),
                saved,
                instead.map(|track| track.to_string()),
            );
            let asked = hello["instead"].as_str().map(String::from);
            assert_eq!(Some(its.0), hello["window"].as_str());
            assert_eq!((Some(its.1), its.2), (hello["saved"].as_u64(), asked));
            takes.send(Box::new(Endless)).unwrap();
        }
        _ => panic!("the song isn't asked"),
    }
    window.close();
    while window.hear().is_some() {}
    // It isn't said to be read.
    assert!(matches!(told.recv_timeout(LONG), Ok(Heard::Gone { .. })));

    for wrong in ["saved", "instead"] {
        let mut hello = hello.clone();
        hello[wrong] = "x".into();
        assert_eq!(says(&hello).hear(), None);
        assert!(told.try_recv().is_err(), "the song hears nothing of it");
    }
}

/// Only the door, with an app and nobody's folders: which port it's on, the folders that were brought, and what the song's thread would hear.
/// One whose name is "theirs" is refused.
fn with_app() -> (u16, Receiver<(PickFor, PathBuf)>, Receiver<Heard>) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let door = Door {
        secret: SECRET.into(),
        pages: vec![PAGE.into()],
    };
    let ((brings, brought), (tell, told)) = (channel(), channel());
    let app = App {
        secret: APP.into(),
        takes: Box::new(move |what, folder| {
            brings.send((what, folder.to_path_buf())).unwrap();
            match folder.ends_with("theirs") {
                true => Err(CantPick::AnotherApp),
                false => Ok((7, "Drums".into())),
            }
        }),
    };
    let hears = move |heard| drop(tell.send(heard));
    let browses = Arc::new(Nobodys);
    let beside = Beside { app, browses };
    link::open_with(listener, door, beside, hears).unwrap();
    (port, brought, told)
}

#[test]
fn the_app_brings_a_picked_folder_and_can_do_nothing_else() {
    let (port, brought, told) = with_app();
    let hello = example("window-hello-app");
    let says = |hello: &Value| {
        let mut app = Window::at(port, None).unwrap();
        app.say(hello);
        // Whatever it says after that is never read.
        app.say(&json!({"is": "play", "ask": 1}));
        let answer = app.hear();
        assert_eq!(app.hear(), None, "it's closed");
        answer
    };
    assert_eq!(says(&hello), Some(example("dawai-picked")));
    let drums = PathBuf::from("/Volumes/Sounds/Drums");
    assert_eq!(brought.try_recv(), Ok((PickFor::Browse, drums)));

    let mut theirs = hello.clone();
    theirs["picked"] = json!({"for": "exports", "path": "/x/theirs"});
    assert_eq!(says(&theirs), Some(example("dawai-no-folder")));
    assert_eq!(brought.try_recv().unwrap().0, PickFor::Exports);

    // With that secret it can't be a window, bring a sound file or hear where the song is.
    let mut other = hello.clone();
    other.as_object_mut().unwrap().remove("picked");
    assert_eq!(says(&other), None);
    other["window"] = "w1".into();
    assert_eq!(says(&other), None);
    other["file"] = json!({"name": "kick.wav", "bytes": 4});
    assert_eq!(says(&other), None);
    for picked in [
        json!({"for": "all", "path": "/x"}),
        json!({"path": "/x"}),
        json!({"for": "browse"}),
        json!("/x"),
    ] {
        other["picked"] = picked;
        assert_eq!(says(&other), None);
    }
    assert!(brought.try_recv().is_err());
    assert!(told.try_recv().is_err(), "the song hears nothing of it");
}

#[test]
fn neither_a_window_nor_a_page_can_bring_a_folder() {
    let (port, brought, told) = with_app();
    let mut hello = example("window-hello-app");
    let refused = |page: Option<&str>, hello: &Value| {
        let mut window = Window::at(port, page).unwrap();
        window.say(hello);
        assert_eq!(window.hears("no").get("why"), None);
        assert_eq!(window.hear(), None);
    };
    // A page that had found out the app's secret, and a program that guesses it.
    refused(Some(PAGE), &hello);
    hello["secret"] = "made-new-at-each-star".into();
    refused(None, &hello);
    assert!(told.try_recv().is_err());

    // With the window's secret it's a window, whatever else it says.
    hello["secret"] = SECRET.into();
    let mut windows = [None, Some(PAGE)].map(|page| Window::at(port, page).unwrap());
    for window in &mut windows {
        window.say(&hello);
        assert!(matches!(told.recv_timeout(LONG), Ok(Heard::Came { .. })));
        window.say(&hello);
        assert!(matches!(told.recv_timeout(LONG), Ok(Heard::Asked { .. })));
    }
    assert!(brought.try_recv().is_err());

    // And without an app, nobody can.
    let desk = Desk::new();
    let mut window = desk.window();
    window.say(&example("window-hello-app"));
    assert_eq!(window.hears("no").get("why"), None);
}

/// The one for folders is let in as any window's is, and the thread with the song hears nothing of it.
#[test]
fn a_windows_connection_for_folders_is_only_about_folders() {
    let (port, _brought, told) = with_app();
    let mut hello = example("window-hello-folders");
    for secret in [APP, "wrong"] {
        hello["secret"] = secret.into();
        let mut window = Window::at(port, Some(PAGE)).unwrap();
        window.say(&hello);
        window.hears("no");
        assert_eq!(window.hear(), None);
    }
    hello["secret"] = SECRET.into();
    let mut window = Window::at(port, Some(PAGE)).unwrap();
    window.say(&hello);
    let none = json!({"is": "folders", "folders": []});
    assert_eq!(window.hears("folders"), none);
    for asks in ["open_folder", "look_again", "remove_folder"] {
        let ask = window.asks(json!({"is": asks, "folder": 1}));
        let refused = window.hears("refused");
        assert_eq!(
            (&refused["ask"], &refused["why"]),
            (&json!(ask), &json!("not_there"))
        );
    }
    let ask = window.asks(json!({"is": "play"}));
    assert_eq!(window.hears("refused")["ask"], ask);
    window.say_text("this ends it");
    assert_eq!(window.hear(), None);
    assert!(told.try_recv().is_err(), "the song hears of it");

    // A sound that isn't listed comes no further, and one that isn't a number is nothing a window says.
    let mut hello = example("window-hello-sound");
    hello["secret"] = SECRET.into();
    let mut window = Window::at(port, Some(PAGE)).unwrap();
    window.say(&hello);
    assert_eq!(window.hears("no")["why"], "gone");
    assert_eq!(window.hear(), None);
    hello["sound"] = "/x/kick.wav".into();
    let mut window = Window::at(port, Some(PAGE)).unwrap();
    window.say(&hello);
    assert_eq!(window.hear(), None);
    assert!(told.try_recv().is_err(), "the song hears of it");

    // Whoever has no folders lets nobody in for them.
    let desk = Desk::new();
    for hello in ["window-hello-folders", "window-hello-sound"] {
        let mut hello = example(hello);
        hello["secret"] = SECRET.into();
        let mut window = desk.window();
        window.say(&hello);
        assert_eq!(window.hear(), None);
    }
}

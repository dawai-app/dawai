//! A sound file that a window brings into a real dawai, with a song that's kept.
mod common;

use common::{Dawai, Place, until};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};
use sound_files::float_wav;
use std::fs;
use std::path::PathBuf;

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

#[path = "common/agent.rs"]
mod agent;
use agent::Agent;

const PIECE: usize = 1 << 20;

/// A program with a new song, a window on it, and that window's name.
struct Desk {
    place: Place,
    dawai: Dawai,
    window: Window,
    name: Value,
    song: Value,
}

impl Desk {
    fn new() -> Desk {
        let place = Place::new();
        let dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
        let mut window = Window::at(dawai.window, None).expect("it's let in");
        let (hello, whole) = window.greet(&secret(&place), None);
        Desk {
            place,
            dawai,
            window,
            name: hello["window"].clone(),
            song: whole["song"].clone(),
        }
    }

    /// The names in the song's folder of recordings.
    fn kept(&self) -> Vec<String> {
        names(self.dawai.song().join("samples"))
    }

    /// The song as somebody new hears it.
    fn whole(&self) -> Value {
        let mut other = Window::at(self.dawai.window, None).expect("it's let in");
        other.greet(&secret(&self.place), None).1["song"].take()
    }

    /// Says hello for a file, and hears the answer. The window's last file counts until dawai has seen that its connection
    /// is gone, which can be after the test has seen it. So while the answer is "busy", it says hello again.
    fn says_hello(&self, name: &str, bytes: u64) -> (Window, Value) {
        let mut answered = None;
        until("the window's last file is gone", || {
            let mut file = Window::at(self.dawai.window, None).expect("it's let in");
            file.say(
                &json!({"is": "hello", "version": 1, "secret": secret(&self.place), "window": self.name,
                "file": {"name": name, "bytes": bytes}}),
            );
            let answer = file.hear().expect("the hello is answered");
            let is_busy = answer["why"] == "busy";
            answered = Some((file, answer));
            !is_busy
        });
        answered.expect("it said hello")
    }

    /// Says hello for a file that may come.
    fn begins(&self, name: &str, bytes: u64) -> Window {
        let (file, answer) = self.says_hello(name, bytes);
        assert_eq!(answer["is"], "ready", "{answer}");
        file
    }

    /// Brings all of it. The connection is open still, and this is the last that was said on it.
    fn brings(&self, name: &str, bytes: &[u8]) -> (Window, Value) {
        let mut file = self.begins(name, bytes.len() as u64);
        let mut has = 0;
        for piece in bytes.chunks(PIECE) {
            file.say_bytes(piece);
            has += piece.len();
            assert_eq!(file.hears("took")["bytes"], has);
        }
        let last = file.hear().expect("what came of it");
        (file, last)
    }

    fn edits(&mut self, steps: Value) -> Value {
        let ask = self.window.asks(json!({"is": "edit", "steps": steps}));
        self.window.until(ask).pop().unwrap()
    }

    /// Nothing came of it: not in the song, nor in its folder.
    fn is_as_it_was(&self) {
        until("nothing of it is left", || self.kept().is_empty());
        assert_eq!(self.whole(), self.song);
    }
}

fn secret(place: &Place) -> String {
    common::window_secret(&place.at("data"))
}

fn names(folder: PathBuf) -> Vec<String> {
    let all = fs::read_dir(folder).into_iter().flatten();
    let all = all.map(|one| one.unwrap().file_name().into_string().unwrap());
    let mut all: Vec<String> = all.collect();
    all.sort();
    all
}

/// Eight beats at 120, which take two pieces.
fn a_break() -> Vec<u8> {
    let sound = |i: usize| (i % 24_000) as f32 / 48_000.0;
    let sound: Vec<[f32; 2]> = (0..4 * 48_000).map(|i| [sound(i), -sound(i)]).collect();
    float_wav(&sound, 48_000).unwrap()
}

fn sample(song: &Value) -> Value {
    let mut all = song.as_array().unwrap().iter();
    let is = |one: &&Value| one["kind"] == "sample" && one["name"] == "break 120bpm";
    let mut one = all.find(is).expect("it's in the song").clone();
    one.as_object_mut().unwrap().remove("id");
    one
}

#[test]
fn it_becomes_the_sample_that_an_agent_gets_of_the_same_file() {
    let wav = a_break();
    let theirs = {
        let desk = Desk::new();
        fs::create_dir(desk.place.at("Loops")).unwrap();
        fs::write(desk.place.at("Loops/break 120bpm.wav"), &wav).unwrap();
        let agent = Agent::joins(&desk.place, &desk.dawai);
        agent.does(
            "edit",
            json!({"steps": [{"add": "sample", "file": "~/Loops/break 120bpm.wav"}]}),
        );
        (sample(&desk.whole()), desk.kept())
    };

    let mut desk = Desk::new();
    // The program's folder for temporary files is this one too.
    let around = names(desk.place.at(""));
    // Only the last part of a name counts, whatever a window says.
    let (mut file, read) = desk.brings("/some folder/break 120bpm.wav", &wav);
    assert_eq!(
        (&read["is"], &read["name"]),
        (&json!("read"), &json!("break 120bpm"))
    );
    assert_eq!((read.get("same"), names(desk.place.at(""))), (None, around));
    let steps = json!([
        {"do": "add_sample", "as": "?sample", "file": read["file"]},
        {"do": "add_sound", "as": "?track", "sample": "?sample"}
    ]);
    let made = desk.edits(steps);
    let id = made["answer"]["ids"]["?sample"].clone();
    assert!(id.is_string(), "{made}");
    file.close();
    while file.hear().is_some() {}
    assert_eq!((sample(&desk.whole()), desk.kept()), theirs);

    // The same recording again, under another name: it's there already, and stays the only one.
    let (mut file, read) = desk.brings("again.wav", &wav);
    assert_eq!(read["same"], id);
    let again = desk.edits(json!([{"do": "add_sample", "as": "?again", "file": read["file"]}]));
    assert_eq!(
        (&again["is"], &again["ids"]["?again"]),
        (&json!("answer"), &id)
    );
    file.close();
    // Now it's gone, and so an edit can't use it.
    let gone = json!([{"do": "add_sample", "file": read["file"]}]);
    until("it's gone", || desk.edits(gone.clone())["is"] == "refused");

    // One undo takes the sample and its track away.
    let number = made["change"]["edit"].clone();
    let ask = desk.window.asks(json!({"is": "undo", "number": number}));
    assert_eq!(desk.window.until(ask).pop().unwrap()["is"], "change");
    assert_eq!(desk.whole(), desk.song);
    assert_eq!(desk.kept(), theirs.1, "its history needs the recording");
}

#[test]
fn whatever_doesnt_come_in_leaves_nothing() {
    let mut desk = Desk::new();
    let wav = a_break();
    let around = names(desk.place.at(""));
    let why = |desk: &Desk, name: &str, bytes: &[u8]| {
        let (mut file, no) = desk.brings(name, bytes);
        assert_eq!((&no["is"], file.hear()), (&json!("no"), None), "{no}");
        desk.is_as_it_was();
        (no["why"].clone(), no["wrong"].as_str().unwrap().to_string())
    };
    let (is, wrong) = why(
        &desk,
        "/a/secret place/notes.pdf",
        b"%PDF-1.7 and more of it",
    );
    assert_eq!(is, "not_sound");
    assert_eq!(wrong, "notes.pdf: This isn't a sound file dawai can read");
    assert_eq!(why(&desk, "nothing.wav", b"").0, "damaged");

    // No disk has room for this one, so not one piece of it comes.
    let (mut file, no) = desk.says_hello("long.wav", 1 << 60);
    assert_eq!(
        (&no["is"], &no["why"], file.hear()),
        (&json!("no"), &json!("disk"), None),
        "{no}"
    );

    // Cut off in the middle.
    let mut file = desk.begins("break.wav", wav.len() as u64);
    file.say_bytes(&wav[..PIECE]);
    file.hears("took");
    drop(file);
    desk.is_as_it_was();

    // Cancelled as soon as all of it is there, so while it's copied and read.
    let mut file = desk.begins("break.wav", wav.len() as u64);
    wav.chunks(PIECE).for_each(|piece| file.say_bytes(piece));
    file.close();
    while file.hear().is_some() {}
    desk.is_as_it_was();

    assert_eq!(names(desk.place.at("")), around);

    // An edit that's refused uses nothing, and the next one still can.
    let (mut file, read) = desk.brings("break 120bpm.wav", &wav);
    let add = json!({"do": "add_sample", "as": "?sample", "file": read["file"]});
    let no = desk.edits(json!([add, {"remove": "t99999"}]));
    assert_eq!(no["is"], "refused", "{no}");
    assert_eq!(desk.whole(), desk.song);
    assert_eq!(desk.kept().len(), 1);
    file.close();
    desk.is_as_it_was();

    // Another song is opened while one is held, and then dawai stops while one is. A song that's closed can't be tidied any more.
    let (mut file, read) = desk.brings("break 120bpm.wav", &wav);
    assert_eq!((&read["is"], desk.kept().len()), (&json!("read"), 1));
    desk.window
        .asks(json!({"is": "new_song", "name": "Another"}));
    while file.hear().is_some() {}
    until("nothing of it is left", || desk.kept().is_empty());
    while desk.window.hear().is_some() {}
    let mut desk = Desk::new();
    let (_file, read) = desk.brings("break 120bpm.wav", &wav);
    assert_eq!((&read["is"], desk.kept().len()), (&json!("read"), 1));
    desk.dawai.stops("TERM");
    assert_eq!(desk.kept(), Vec::<String>::new());
}

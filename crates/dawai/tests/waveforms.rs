//! The waveform of a sound that a person listens to in the browser, from the press in a window to the numbers it's told.
mod common;

use common::{Dawai, Place};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};
use sound_files::float_wav;

#[path = "../../link/tests/common/window.rs"]
mod window;
use window::Window;

const RATE: u32 = 48_000;

/// So many seconds of a quiet tone, with a loud place in it.
fn tone(seconds: f32, loud: [f32; 2]) -> Vec<u8> {
    let all = 0..(seconds * RATE as f32) as u32;
    let sound = all.map(|i| {
        let at = i as f32 / RATE as f32;
        let level = if (loud[0]..loud[1]).contains(&at) {
            0.5
        } else {
            0.05
        };
        [level * (at * 2_000.0).sin(); 2]
    });
    float_wav(&sound.collect::<Vec<_>>(), RATE).unwrap()
}

/// First song in a real dawai, and a window on it.
struct Desk {
    place: Place,
    dawai: Dawai,
    window: Window,
    name: Value,
    presses: u64,
}

impl Desk {
    fn new() -> Desk {
        let place = Place::new();
        let dawai = Dawai::keeps(&place, "data", &["--songs", "songs", "--first-song"]);
        let mut desk = Desk {
            window: Window::at(dawai.window, None).expect("it's let in"),
            place,
            dawai,
            name: Value::Null,
            presses: 0,
        };
        let secret = desk.secret();
        desk.name = desk.window.greet(&secret, None).0["window"].clone();
        desk
    }

    fn secret(&self) -> String {
        common::window_secret(&self.place.at("data"))
    }

    fn says(&self, secret: &str, what: Value) -> Window {
        let mut hello = json!({"is": "hello", "version": 1, "secret": secret});
        let more = what.as_object().unwrap().clone();
        hello.as_object_mut().unwrap().extend(more);
        let mut other = Window::at(self.dawai.window, None).expect("it's let in");
        other.say(&hello);
        other
    }

    /// A sample in the song, by the way a window brings one. Gives its id.
    fn brings(&mut self, wav: &[u8]) -> Value {
        let file = json!({"name": "tone.wav", "bytes": wav.len()});
        let mut brings = self.says(&self.secret(), json!({"window": self.name, "file": file}));
        brings.hears("ready");
        brings.say_bytes(wav);
        brings.hears("took");
        let file = brings.hears("read")["file"].clone();
        let steps = json!([{"do": "add_sample", "as": "?sample", "file": file}]);
        let made = self.does(json!({"is": "edit", "steps": steps}));
        made["answer"]["ids"]["?sample"].clone()
    }

    /// The number of the one sound in a folder that the person picks.
    fn picks(&self, folder: &str) -> Value {
        let app = common::app_secret(&self.place.at("data"));
        let picked = json!({"for": "browse", "path": self.place.at(folder)});
        self.says(&app, json!({"picked": picked})).hears("picked");
        let mut folders = self.says(&self.secret(), json!({"folders": true}));
        folders.asks(json!({"is": "open_folder", "folder": 1}));
        while folders.hear().expect("it's read")["folders"][0]["how"] != "read" {}
        let ask = folders.asks(json!({"is": "sounds"}));
        folders.until(ask).pop().unwrap()["sounds"][0]["sound"].clone()
    }

    /// Asks for this, and gives the answer.
    fn does(&mut self, what: Value) -> Value {
        let ask = self.window.asks(what);
        let answer = self.window.until(ask).pop().unwrap();
        assert_ne!(answer["is"], "refused", "{answer}");
        answer
    }

    /// Presses a key for this sound. Doesn't wait for the answer.
    fn asks(&mut self, mut sound: Value) -> u64 {
        self.presses += 1;
        sound["is"] = "try_sound".into();
        sound["velocity"] = 100.into();
        sound["note"] = self.presses.into();
        self.window.asks(sound)
    }

    fn presses(&mut self, sound: Value) {
        let ask = self.asks(sound);
        let all = self.window.until(ask);
        assert_eq!(all.last(), Some(&json!({"is": "answer", "ask": ask})));
        let is_early = all.iter().any(|one| one["is"] == "waveform");
        assert!(!is_early, "it's told after the answer");
    }

    /// The next waveform that's told, which has to be for the last press. How many seconds it covers, and its parts.
    fn waveform(&mut self) -> (f64, Vec<f64>) {
        let told = loop {
            let next = self.window.hear().expect("it's told");
            if next["is"] == "waveform" {
                break next;
            }
        };
        assert_eq!(told["note"], self.presses);
        let parts = told["parts"].as_array().unwrap();
        let parts: Vec<f64> = parts.iter().map(|part| part.as_f64().unwrap()).collect();
        assert_eq!(parts.len(), 120);
        assert_eq!(parts.iter().copied().fold(0.0, f64::max), 1.0);
        (told["seconds"].as_f64().unwrap(), parts)
    }

    /// Presses it, and sees that it's as long as this and loud only between those two parts of the 120.
    #[track_caller]
    fn shows(&mut self, sound: Value, seconds: f64, [from, to]: [usize; 2]) {
        self.presses(sound);
        let (its, parts) = self.waveform();
        assert!((its - seconds).abs() < 0.002, "{its} and not {seconds}");
        for (n, part) in parts.iter().enumerate() {
            // Where it gets loud can be in the part beside.
            let near = n + 1 >= from && n <= to;
            let is_right = match (from + 1..to.saturating_sub(1)).contains(&n) {
                true => *part > 0.9,
                false => near || *part < 0.2,
            };
            assert!(is_right, "{n}: {parts:?}");
        }
    }
}

#[test]
fn a_window_gets_the_shape_of_whatever_it_can_listen_to() {
    let mut desk = Desk::new();
    let sample = desk.brings(&tone(1.5, [0.9, 1.0]));
    desk.shows(json!({"sample": sample}), 1.5, [72, 80]);

    desk.does(json!({"is": "cut", "sample": sample, "into": 3}));
    let secret = desk.secret();
    let mut other = Window::at(desk.dawai.window, None).expect("it's let in");
    let whole = other.greet(&secret, None).1;
    let song = whole["song"].as_array().unwrap();
    let is_second = |one: &&Value| one["in"] == sample && one["set"]["at"] == 24_000;
    let second = song.iter().find(is_second).expect("it's cut")["id"].clone();
    desk.shows(json!({"sample": second}), 0.5, [96, 120]);

    std::fs::create_dir(desk.place.at("Loops")).unwrap();
    std::fs::write(desk.place.at("Loops/hum.wav"), tone(2.0, [0.5, 0.6])).unwrap();
    let hum = desk.picks("Loops");
    desk.shows(json!({"in_folder": hum}), 2.0, [30, 36]);

    // The silence after a drum isn't shown, and what sounds on is shown for as long as it's listened to.
    desk.presses(json!({"sound": "kick"}));
    let (seconds, parts) = desk.waveform();
    assert!(seconds > 0.05 && seconds < 3.0, "{seconds}");
    assert!(parts[..40].contains(&1.0) && parts[119] < 0.1, "{parts:?}");
    desk.presses(json!({"sound": "saw"}));
    let (seconds, parts) = desk.waveform();
    assert_eq!(seconds, 4.0);
    assert!(parts[10..].iter().all(|part| *part > 0.3), "{parts:?}");

    // The other window pressed nothing, so it's told of none.
    let ask = other.asks(json!({"is": "let_go_note", "note": 1}));
    let told = other.until(ask);
    assert!(told.iter().all(|one| one["is"] != "waveform"), "{told:?}");
}

#[test]
fn only_the_last_press_gets_one_and_an_export_doesnt_hold_it_up() {
    let mut desk = Desk::new();
    let export = json!({"is": "export", "depth": "24-bit", "rate": 48_000});
    let export = desk.does(export)["export"].clone();

    // Two quick presses. `waveform` sees that the first one that's told is for the last press.
    desk.asks(json!({"sound": "saw"}));
    desk.asks(json!({"sound": "kick"}));
    let kick = desk.waveform();
    assert!(kick.0 < 3.0, "{kick:?}");
    // It's there already. Twice the same sound, and only the last is told.
    desk.presses(json!({"sound": "kick"}));
    assert_eq!(desk.waveform(), kick);
    // The same while it's being worked out.
    desk.asks(json!({"sound": "tone"}));
    desk.asks(json!({"sound": "tone"}));
    assert_eq!(desk.waveform().0, 4.0);
    // None for a certain note, nor after a pause, and then there's one again.
    desk.presses(json!({"sound": "tone", "pitch": 50}));
    desk.asks(json!({"sound": "saw"}));
    desk.window.asks(json!({"is": "pause"}));
    desk.asks(json!({"sound": "saw"}));
    assert_eq!(desk.waveform().0, 4.0);

    // The export was going all the while. Whoever waits for it would have waited until now.
    let stops = json!({"is": "cancel_export", "export": export});
    desk.window.asks(stops);
    let ended = loop {
        let next = desk.window.hear().expect("it's told");
        let how = &next["exports"][0]["how"];
        if next["is"] == "exports" && how != "going" {
            break how.clone();
        }
    };
    assert_eq!(ended, "cancelled");
}

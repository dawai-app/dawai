//! A sound file or a saved rack that a window brings into a real dawai, with a song that's kept.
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

#[path = "from_window/racks.rs"]
mod racks;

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

    fn says_hello(&self, name: &str, bytes: u64) -> (Window, Value) {
        self.says(json!({"file": {"name": name, "bytes": bytes}}))
    }

    /// Says hello for a file, and hears the answer. The window's last file counts until dawai has seen that its connection
    /// is gone, which can be after the test has seen it. So while the answer is "busy", it says hello again.
    fn says(&self, which: Value) -> (Window, Value) {
        let mut hello = json!({"is": "hello", "version": 1, "secret": secret(&self.place), "window": self.name});
        for (key, value) in which.as_object().expect("what's brought") {
            hello[key] = value.clone();
        }
        let mut answered = None;
        until("the window's last file is gone", || {
            let mut file = Window::at(self.dawai.window, None).expect("it's let in");
            file.say(&hello);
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

    /// A person picks this folder and opens it. Gives the number of the sound with this name in it.
    fn finds_in(&self, folder: &str, name: &str) -> Value {
        let apps = common::app_secret(&self.place.at("data"));
        let mut app = Window::at(self.dawai.window, None).expect("it's let in");
        let picked = json!({"for": "browse", "path": self.place.at(folder)});
        app.say(&json!({"is": "hello", "version": 1, "secret": apps, "picked": picked}));
        let number = app.hears("picked")["folder"].clone();
        let mut folders = Window::at(self.dawai.window, None).expect("it's let in");
        let own = secret(&self.place);
        folders.say(&json!({"is": "hello", "version": 1, "secret": own, "folders": true}));
        folders.asks(json!({"is": "open_folder", "folder": number}));
        let is_read = |one: &Value| one["folders"][0]["how"] == "read";
        while !is_read(&folders.hear().expect("it's read")) {}
        let ask = folders.asks(json!({"is": "sounds", "for": name}));
        folders.until(ask).pop().unwrap()["sounds"][0]["sound"].clone()
    }

    /// Has a sound from a folder read. Gives how long it said that is, and the last that was said.
    fn uses(&self, sound: &Value) -> (Window, Value, Value) {
        let (mut file, ready) = self.says(json!({"sound": sound}));
        assert_eq!(ready["is"], "ready", "{ready}");
        let last = loop {
            let next = file.hear().expect("what came of it");
            if next["is"] != "took" {
                break next;
            }
            assert!(next["bytes"].as_u64() <= ready["bytes"].as_u64());
        };
        (file, ready["bytes"].clone(), last)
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
    beats(8)
}

/// So many at 120.
fn beats(how_many: usize) -> Vec<u8> {
    let sound = |i: usize| (i % 24_000) as f32 / 48_000.0;
    let sound: Vec<[f32; 2]> = (0..how_many * 24_000)
        .map(|i| [sound(i), -sound(i)])
        .collect();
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

/// What History says of a sound file that's dropped on an empty track, and of one dropped on an empty slot, which is two edits.
#[test]
fn a_dropped_sound_is_named_with_its_track() {
    let mut desk = Desk::new();
    let empty = |desk: &mut Desk, name: &str| {
        let made = desk.edits(json!([{"do": "add_track", "as": "?track", "name": name}]));
        made["answer"]["ids"]["?track"].clone()
    };
    let (_file, read) = desk.brings("Chop.wav", &beats(1));
    let track = empty(&mut desk, "Track 2");
    let steps = |to: Value| {
        let mut sound = json!({"do": "add_sound", "as": "?new", "sample": "?sample"});
        if to.is_string() {
            sound["to"] = to;
        }
        json!([{"do": "add_sample", "as": "?sample", "file": read["file"]}, sound])
    };
    let drops = |desk: &mut Desk, steps: Value| {
        let ask = json!({"is": "edit", "group": "drop", "steps": steps});
        let ask = desk.window.asks(ask);
        desk.window.until(ask).pop().unwrap()
    };
    let sound = drops(&mut desk, steps(track.clone()));
    assert_eq!(sound["change"]["title"], "added Chop to Track 2", "{sound}");
    let clip = drops(
        &mut desk,
        json!([{
            "do": "put_clip", "as": "?clip", "name": "Chop", "loop": 4, "from": 0,
            "notes": [{"at": 0, "pitch": 60, "len": 1, "vel": 96}],
            "to": {"in": track, "row": "new"}
        }]),
    );
    let whole = "added Chop to Track 2, with its clip";
    assert_eq!(clip["together"], whole, "{clip}");
    let undo = json!({"is": "undo", "number": clip["change"]["edit"]});
    let ask = desk.window.asks(undo);
    let undone = desk.window.until(ask).pop().unwrap();
    assert_eq!(undone["change"]["title"], format!("undid: {whole}"));
    // Without a track to go on, it makes one. The sample has the name already, so the track gets a number.
    let made = desk.edits(steps(Value::Null));
    assert_eq!(made["change"]["title"], "added the track Chop 2", "{made}");
}

#[test]
fn a_sound_from_a_picked_folder_comes_in_like_a_dropped_one_and_never_needs_the_folder_again() {
    let wav = beats(1);
    let dropped = {
        let mut desk = Desk::new();
        let (_file, read) = desk.brings("break 120bpm.wav", &wav);
        desk.edits(json!([{"do": "add_sample", "file": read["file"]}]));
        (sample(&desk.whole()), desk.kept())
    };

    let mut desk = Desk::new();
    let around = names(desk.place.at(""));
    let folder = desk.place.at("Loops");
    fs::create_dir(&folder).unwrap();
    let original = folder.join("break 120bpm.wav");
    fs::write(&original, &wav).unwrap();
    fs::write(folder.join("notes.wav"), "only some text").unwrap();
    let was = || {
        let looked = fs::metadata(&original).unwrap();
        (fs::read(&original).unwrap(), looked.modified().unwrap())
    };
    let before = was();
    let sound = desk.finds_in("Loops", "break");
    let (mut file, bytes, read) = desk.uses(&sound);
    assert_eq!((&read["is"], &bytes), (&json!("read"), &json!(wav.len())));
    let add = json!({"do": "add_sample", "as": "?sample", "file": read["file"]});
    let made = desk.edits(json!([add]));
    let id = made["answer"]["ids"]["?sample"].clone();
    file.close();
    while file.hear().is_some() {}
    assert_eq!((sample(&desk.whole()), desk.kept()), dropped);

    // Used twice, it's one recording. One that isn't used leaves nothing, nor does one that's no sound.
    let (file, _, read) = desk.uses(&sound);
    assert_eq!(read["same"], id);
    drop(file);
    let notes = {
        let mut folders = Window::at(desk.dawai.window, None).expect("it's let in");
        folders.say(
            &json!({"is": "hello", "version": 1, "secret": secret(&desk.place), "folders": true}),
        );
        let ask = folders.asks(json!({"is": "sounds", "for": "notes"}));
        folders.until(ask).pop().unwrap()["sounds"][0]["sound"].clone()
    };
    let (_, _, no) = desk.uses(&notes);
    assert_eq!(
        (&no["why"], &no["wrong"]),
        (
            &json!("not_sound"),
            &json!("notes.wav: This isn't a sound file dawai can read")
        )
    );
    assert_eq!((was(), desk.kept()), (before, dropped.1.clone()));

    // One undo takes it away.
    let undo = json!({"is": "undo", "number": made["change"]["edit"]});
    let ask = desk.window.asks(undo);
    assert_eq!(desk.window.until(ask).pop().unwrap()["is"], "change");
    assert_eq!(desk.whole(), desk.song);

    // Played by a track, it sounds the same once the folder is gone and the song is opened again.
    let (file, _, read) = desk.uses(&sound);
    let add = json!({"do": "add_sample", "as": "?sample", "file": read["file"]});
    let id = desk.edits(json!([add]))["answer"]["ids"]["?sample"].clone();
    drop(file);
    let agent = Agent::joins(&desk.place, &desk.dawai);
    agent.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Hums"},
            {"add": "node", "is": "notes", "name": "Kit", "to": "hums", "inside": [
                {"is": "sampler", "set": {"samples": [{"sample": id}]}}
            ]},
            {"add": "clip", "to": "hums", "name": "Hum", "at": "1|1", "for": "1 bar", "notes": "1|1 C4 1 v127"}
        ]}),
    );
    let song = desk.dawai.song();
    let first = render(&mut desk.dawai, &desk.place, "first.wav");
    assert!(first[1_000..].iter().any(|byte| *byte != 0), "it's silent");
    desk.dawai.stops("TERM");
    fs::remove_dir_all(&folder).unwrap();
    let mut again = Dawai::keeps(&desk.place, "data", &["--song", song.to_str().unwrap()]);
    assert!(render(&mut again, &desk.place, "again.wav") == first);

    // Nothing says where it was: not the song, nor what dawai printed. Only the list of folders does.
    again.stops("TERM");
    let mut to_go = vec![song];
    while let Some(at) = to_go.pop() {
        if at.is_dir() {
            to_go.extend(names(at.clone()).iter().map(|name| at.join(name)));
            continue;
        }
        let text = fs::read(&at).unwrap();
        let has = |what: &[u8]| text.windows(what.len()).any(|part| part == what);
        assert!(!has(b"Loops"), "{}", at.display());
    }
    assert!(!again.rest().contains("Loops"));
    for name in names(desk.place.at("")) {
        let ours = ["songs", "first.wav", "again.wav"].contains(&&*name);
        assert!(around.contains(&name) || ours, "{name}");
    }
}

/// All of the song, once its recordings are there.
fn render(dawai: &mut Dawai, place: &Place, name: &str) -> Vec<u8> {
    until("it's loaded", || {
        dawai.does(r#"{"do":"how are you"}"#)["recordings"][0]["is"] == "loaded"
    });
    let to = place.at(name);
    dawai.does(&json!({"do": "render", "to": to}).to_string());
    fs::read(to).unwrap()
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

/// As an agent does it that was only asked for a kick from the person's folders.
#[test]
fn an_agent_finds_a_sound_in_a_persons_folder_and_uses_it_by_its_number() {
    let desk = Desk::new();
    let folder = desk.place.at("Loops");
    fs::create_dir_all(folder.join("808")).unwrap();
    fs::write(folder.join("808/kick.wav"), beats(1)).unwrap();
    let was = || {
        let looked = fs::metadata(folder.join("808/kick.wav")).unwrap();
        (
            looked.modified().unwrap(),
            looked.len(),
            names(folder.join("808")),
        )
    };
    let before = was();
    let agent = Agent::joins(&desk.place, &desk.dawai);
    let asks = || agent.does("find", json!({"for": ["kick"], "kind": "folder"}));
    assert!(asks().starts_with("The person hasn't added a folder"));
    let number = desk.finds_in("Loops", "kick");
    let found = asks();
    let line = format!("  {number}: \"kick.wav\", in \"808\", in \"Loops\"\n");
    assert!(found.contains(&line), "{found}");
    // Nowhere where it is.
    let home = desk.place.at("");
    let home = home.to_str().unwrap().trim_end_matches('/');
    let steps = json!({"steps": [
        {"add": "sample", "name": "Low", "file": number},
        {"add": "track", "name": "Kicks"},
        {"add": "node", "is": "notes", "name": "Kit", "to": "kicks", "inside": [
            {"is": "sampler", "set": {"samples": [{"sample": "low"}]}}
        ]},
        {"add": "clip", "to": "kicks", "name": "Four", "at": "1|1", "for": "1 bar", "notes": "1|1 C4 1"}
    ]});
    let said = agent.does("edit", steps);
    assert!(said.contains("Added Low ("), "{said}");
    assert_eq!(desk.kept().len(), 1);
    let heard = agent.does("hear", json!({"what": ["kicks"], "bars": "1"}));
    assert!(heard.contains("LUFS"), "{heard}");
    let all = agent.does("find", json!({"kind": "folder"}));
    assert!(all.contains("  \"Loops\": 1 sound\n"), "{all}");
    assert_eq!(was(), before);
    fs::remove_file(folder.join("808/kick.wav")).unwrap();
    let gone = agent.refused(
        "edit",
        json!({"steps": [{"add": "sample", "file": number}]}),
    );
    assert!(
        gone.starts_with("\"kick.wav\": It isn't there now. "),
        "{gone}"
    );
    for said in [&found, &said, &all, &gone] {
        assert!(!said.contains(home), "{said}");
    }

    // It was one edit, so one undo takes all of it away.
    agent.does("undo", json!({}));
    assert_eq!(desk.whole(), desk.song);
}

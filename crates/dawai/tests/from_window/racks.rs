//! Racks that are saved for every song: from a window's "Save to browser" to one in another song.
use super::*;

mod for_agents;

impl Desk {
    /// Asks for something that isn't an edit. All that's said until its answer, and with it.
    fn asks(&mut self, what: Value) -> Vec<Value> {
        let ask = self.window.asks(what);
        self.window.until(ask)
    }

    /// The window goes to the song that's open now.
    fn goes_on(&mut self) {
        while self.window.hear().is_some() {}
        self.window = Window::at(self.dawai.window, None).expect("it's let in");
        let (hello, whole) = self.window.greet(&secret(&self.place), None);
        (self.name, self.song) = (hello["window"].clone(), whole["song"].clone());
    }

    /// A new song with nothing in it, open in place of the last. Gives its folder.
    fn has_a_new_song(&mut self, name: &str) -> PathBuf {
        self.window.asks(json!({"is": "new_song", "name": name}));
        self.goes_on();
        self.place.at("songs").join(format!("{name}.dawai"))
    }

    /// A rack called "Break" on a new track, that plays a recording and has an effect after it. Gives the track, the rack and
    /// the recording's name.
    fn has_a_rack(&mut self) -> (Value, Value, String) {
        let (mut file, read) = self.brings("break 120bpm.wav", &a_break());
        let made = self.edits(json!([
            {"do": "add_sample", "as": "?sample", "file": read["file"]},
            {"do": "add_sound", "as": "?track", "sample": "?sample"},
            {"do": "add_sound", "as": "?after", "sound": "compressor", "to": "?track"}
        ]));
        file.close();
        while file.hear().is_some() {}
        let ids = &made["answer"]["ids"];
        let song = self.whole();
        let is_box = |one: &&Value| {
            one["kind"] == "node" && one["in"] == ids["?track"] && one["is"] == "notes"
        };
        let mut all = song.as_array().unwrap().iter();
        let plays = &all.find(is_box).expect("it plays the recording")["id"];
        let nodes = json!([plays, ids["?after"]]);
        let rack =
            self.edits(json!([{"do": "group", "as": "?rack", "nodes": nodes, "name": "Break"}]));
        let rack = rack["answer"]["ids"]["?rack"].clone();
        assert!(rack.is_string());
        let file = read["file"].as_str().unwrap().to_string();
        (ids["?track"].clone(), rack, file)
    }

    /// Gives the number it's saved by.
    fn saves(&mut self, rack: &Value) -> Value {
        let answer = self.asks(json!({"is": "save_rack", "id": rack})).pop();
        answer.unwrap()["saved"].clone()
    }

    /// Has a saved rack copied into the song. Gives the connection, and what came of it.
    fn uses_rack(&self, saved: &Value) -> (Window, Value) {
        self.says(json!({"saved": saved}))
    }

    /// Gives the change that undid it.
    fn undoes(&mut self, made: &Value) -> Value {
        let undo = json!({"is": "undo", "number": made["change"]["edit"]});
        let undone = self.asks(undo).pop().unwrap();
        assert_eq!(undone["is"], "change", "{undone}");
        undone
    }

    /// Dawai is started once more, with the song in this folder.
    fn starts_again(&mut self, song: &std::path::Path) {
        self.dawai.stops("TERM");
        self.dawai = Dawai::keeps(&self.place, "data", &["--song", song.to_str().unwrap()]);
        self.goes_on();
    }
}

fn plays(desk: &Desk, track: &Value) {
    let agent = Agent::joins(&desk.place, &desk.dawai);
    let clip = json!({"add": "clip", "to": track, "name": "Hum", "at": "1|1", "for": "1 bar", "notes": "1|1 C4 1 v127"});
    agent.does("edit", json!({"steps": [clip]}));
}

fn of<'a>(song: &'a Value, kind: &str) -> Vec<&'a Value> {
    let all = song.as_array().unwrap().iter();
    all.filter(|one| one["kind"] == kind).collect()
}

#[test]
fn a_saved_rack_plays_in_another_song_once_its_own_song_is_gone() {
    let mut desk = Desk::new();
    let old = desk.has_a_new_song("Old");
    let (track, rack, file) = desk.has_a_rack();
    plays(&desk, &track);
    let first = render(&mut desk.dawai, &desk.place, "first.wav");
    assert!(first[1_000..].iter().any(|byte| *byte != 0), "it's silent");

    // The new list is there before the answer.
    let said = desk.asks(json!({"is": "save_rack", "id": rack}));
    let [.., list, answer] = &said[..] else {
        panic!("{said:?}")
    };
    let (saved, holds) = (&answer["saved"], json!(["break 120bpm", "Compressor"]));
    let row = json!({"saved": saved, "name": "Break", "sort": "instrument", "holds": holds});
    assert_eq!(list["racks"], json!({"how": "read", "racks": [row]}));
    assert_eq!(
        (&answer["is"], &answer["name"]),
        (&json!("answer"), &json!("Break"))
    );
    let saved = saved.clone();

    let new = desk.has_a_new_song("Another");
    desk.starts_again(&new);
    fs::remove_dir_all(&old).unwrap();
    let kept = || names(new.join("samples"));

    let (mut comes, read) = desk.uses_rack(&saved);
    assert_eq!(read, json!({"is": "read", "saved": saved, "name": "Break"}));
    assert_eq!(kept(), [file.clone()]);
    let add = json!({"do": "add_sound", "saved": saved, "as": "?rack"});
    let made = desk.edits(json!([add]));
    assert_eq!(made["is"], "change", "{made}");
    // It's heard at once, and not only once somebody has read the copy.
    let loaded = desk.dawai.does(r#"{"do":"how are you"}"#);
    assert_eq!(loaded["recordings"][0]["is"], "loaded", "{loaded}");
    comes.close();
    while comes.hear().is_some() {}
    // One undo takes all of it away, and one press brings it back.
    let undone = desk.undoes(&made);
    assert_eq!(desk.whole(), desk.song);
    desk.undoes(&undone);
    let song = desk.whole();
    let rack = made["answer"]["ids"]["?rack"].clone();
    let racks = of(&song, "rack");
    assert_eq!(
        (&racks[0]["id"], &racks[0]["name"]),
        (&rack, &json!("Break"))
    );
    plays(&desk, &racks[0]["in"]);

    // Once more: its recording and its sample are there already.
    let before = desk.whole();
    let (comes, _) = desk.uses_rack(&saved);
    let again = desk.edits(json!([{"do": "add_sound", "saved": saved}]));
    drop(comes);
    let both = desk.whole();
    let how_many = |kind| (of(&before, kind).len(), of(&both, kind).len());
    assert_eq!((how_many("rack"), how_many("sample")), ((1, 2), (1, 1)));
    desk.undoes(&again);
    assert_eq!((desk.whole(), kept()), (before, vec![file]));

    // Opened again it has all of it, and sounds as it did in the song that's gone.
    let song = desk.whole();
    desk.starts_again(&new);
    assert_eq!(desk.song, song);
    let last = render(&mut desk.dawai, &desk.place, "last.wav");
    assert!(last == first, "it sounds different");
}

#[test]
fn a_saved_rack_that_isnt_used_or_doesnt_come_leaves_nothing() {
    let mut desk = Desk::new();
    let (_, rack, file) = desk.has_a_rack();
    let saved = desk
        .asks(json!({"is": "save_rack", "id": rack}))
        .pop()
        .unwrap();
    let saved = saved["saved"].clone();
    // What an effect is to a track: at the end of it, or in an exact place.
    let song = desk.whole();
    let after = of(&song, "node")
        .into_iter()
        .find(|one| one["is"] == "compressor" && one["rack"] == rack);
    let after = after.unwrap()["id"].clone();
    let effect = desk.edits(json!([
        {"do": "ungroup", "id": rack},
        {"do": "group", "as": "?rack", "nodes": [after], "name": "Squeeze"}
    ]));
    let effect = effect["answer"]["ids"]["?rack"].clone();
    let effect = desk
        .asks(json!({"is": "save_rack", "id": effect}))
        .pop()
        .unwrap();
    let effect = effect["saved"].clone();

    let new = desk.has_a_new_song("Another");
    let kept = || names(new.join("samples"));
    let is_as_it_was = |desk: &Desk| {
        until("nothing of it is left", || kept().is_empty());
        assert_eq!(desk.whole(), desk.song);
    };

    // Nobody uses it.
    let (comes, read) = desk.uses_rack(&saved);
    assert_eq!((&read["is"], kept()), (&json!("read"), vec![file.clone()]));
    drop(comes);
    is_as_it_was(&desk);
    // Cancelled at once.
    let mut comes = Window::at(desk.dawai.window, None).expect("it's let in");
    comes.say(&json!({"is": "hello", "version": 1, "secret": secret(&desk.place), "window": desk.name, "saved": saved}));
    drop(comes);
    is_as_it_was(&desk);
    // An edit that's refused uses nothing, and one after it still can. It goes on a track of its own or on one without a sound.
    let (comes, _) = desk.uses_rack(&saved);
    let adds = |more: Value| {
        let mut add = json!({"do": "add_sound", "as": "?rack"});
        add.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        add
    };
    let own = desk.edits(json!([{"do": "add_track", "as": "?track"}, {"do": "add_sound", "sound": "saw", "to": "?track"}]));
    let own_track = own["answer"]["ids"]["?track"].clone();
    for wrong in [
        adds(json!({"saved": saved, "to": own_track})),
        adds(json!({"saved": saved, "to": "t1"})),
        adds(json!({"saved": effect})),
        adds(json!({"saved": saved, "instead": true})),
    ] {
        let no = desk.edits(json!([wrong]));
        assert_eq!(no["is"], "refused", "{no}");
    }
    drop(comes);
    until("nothing of it is left", || kept().is_empty());

    // An effect has no recording. It needs a track, and can go right after a device in the same edit.
    let (comes, _) = desk.uses_rack(&effect);
    let no = desk.edits(json!([adds(json!({"saved": effect}))]));
    assert_eq!(no["is"], "refused", "{no}");
    let song = desk.whole();
    let on_it = of(&song, "node")
        .into_iter()
        .filter(|one| one["in"] == own_track);
    let plays = on_it.filter(|one| one["is"] == "notes").next().unwrap()["id"].clone();
    let made = desk.edits(json!([
        {"do": "add_sound", "sound": "compressor", "to": own_track},
        adds(json!({"saved": effect, "to": own_track})),
        {"do": "move_rack", "id": "?rack", "after": plays}
    ]));
    assert_eq!(made["is"], "change", "{made}");
    drop(comes);
    let song = desk.whole();
    let rack = &made["answer"]["ids"]["?rack"];
    let inside = of(&song, "node")
        .into_iter()
        .find(|one| one["rack"] == *rack)
        .unwrap();
    let from_it = |one: &&Value| one["from"] == plays && one["to"] == inside["id"];
    assert_eq!(inside["name"], "Compressor 2");
    assert!(
        of(&song, "cable").iter().any(from_it),
        "it's right after it"
    );

    // What's gone, and one whose recording is another one or gone.
    let no = |desk: &Desk, saved: &Value| {
        let (mut comes, no) = desk.uses_rack(saved);
        assert_eq!((&no["is"], comes.hear()), (&json!("no"), None), "{no}");
        until("nothing of it is left", || kept().is_empty());
        no["why"].clone()
    };
    assert_eq!(no(&desk, &json!(99)), "gone");
    let its = desk.place.at("data/racks").join(saved.to_string());
    let its = its.join("samples").join(file);
    fs::remove_file(&its).unwrap();
    assert_eq!(no(&desk, &saved), "damaged");
    fs::write(&its, beats(1)).unwrap();
    assert_eq!(no(&desk, &saved), "damaged");
    // Whoever removes it is told of the list without it first.
    let said = desk.asks(json!({"is": "remove_rack", "saved": saved}));
    let [.., list, answer] = &said[..] else {
        panic!("{said:?}")
    };
    let left = list["racks"]["racks"].as_array().expect("the list");
    assert_eq!((left.len(), &left[0]["saved"]), (1, &effect));
    assert_eq!(answer["is"], "answer");
    assert_eq!(no(&desk, &saved), "gone");
}

#[test]
fn a_saved_rack_takes_the_place_of_a_sound() {
    let mut desk = Desk::new();
    let (_, rack, file) = desk.has_a_rack();
    let song = desk.whole();
    let mut nodes = of(&song, "node").into_iter();
    let after = nodes.find(|one| one["is"] == "compressor" && one["rack"] == rack);
    let after = after.unwrap()["id"].clone();
    let saved = desk.saves(&rack);
    let effect = desk.edits(json!([
        {"do": "ungroup", "id": rack},
        {"do": "group", "as": "?rack", "nodes": [after], "name": "Squeeze"}
    ]));
    let effect = desk.saves(&effect["answer"]["ids"]["?rack"]);

    // A track that's hard to hear, and another one.
    let new = desk.has_a_new_song("Another");
    let kept = || names(new.join("samples"));
    let made = desk.edits(json!([
        {"do": "add_sound", "as": "?track", "sound": "saw"},
        {"do": "add_sound", "as": "?stays", "sound": "compressor", "to": "?track"},
        {"do": "add_sound", "as": "?other", "sound": "saw"}
    ]));
    let ids = made["answer"]["ids"].clone();
    let (track, other) = (&ids["?track"], &ids["?other"]);
    plays(&desk, track);
    let song = desk.whole();
    let nodes = of(&song, "node");
    let mut boxes = nodes.iter().filter(|one| one["is"] == "notes");
    let its_box = boxes.find(|one| one["in"] == *track).unwrap()["id"].clone();
    let saw = nodes
        .iter()
        .find(|one| one["is"] == "saw" && one["in"] == its_box);
    let saw = &saw.unwrap()["id"];
    let quiet = desk.edits(json!([{"set": saw, "field": "set.level", "now": -58}]));
    assert_eq!(quiet["is"], "change", "{quiet}");
    let before = desk.whole();

    let asks = |saved: &Value| json!({"saved": saved, "instead": track});
    let left_nothing = |desk: &Desk| {
        until("nothing of it is left", || kept().is_empty());
        assert_eq!(desk.whole(), before);
    };
    // An effect makes no sound, and that's said before anything comes.
    let (mut comes, no) = desk.says(asks(&effect));
    assert_eq!((&no["is"], comes.hear()), (&json!("no"), None), "{no}");
    // Cancelled at once.
    let mut comes = Window::at(desk.dawai.window, None).expect("it's let in");
    comes.say(&json!({"is": "hello", "version": 1, "secret": secret(&desk.place), "window": desk.name, "saved": saved, "instead": track}));
    drop(comes);
    left_nothing(&desk);

    let (comes, read) = desk.says(asks(&saved));
    assert_eq!((&read["is"], kept()), (&json!("read"), vec![file]));
    // It was measured for this track, and for its place.
    let adds = |more: Value| {
        let mut add = json!({"do": "add_sound", "as": "?rack", "saved": saved});
        let add_to = add.as_object_mut().unwrap();
        add_to.extend(more.as_object().unwrap().clone());
        json!([add])
    };
    for wrong in [
        json!({"to": other, "instead": true}),
        json!({"to": track}),
        json!({"instead": true}),
    ] {
        let no = desk.edits(adds(wrong));
        assert_eq!(no["is"], "refused", "{no}");
    }
    assert_eq!(desk.whole(), before);
    let made = desk.edits(adds(json!({"to": track, "instead": true})));
    assert_eq!(made["is"], "change", "{made}");
    drop(comes);
    let lower = &made["answer"]["outcome"]["turned_down"];
    let rack = &made["answer"]["ids"]["?rack"];
    assert_eq!(lower[0]["id"], *rack, "{made}");
    assert!(lower[0]["by"].as_f64().unwrap() > 10.0, "{made}");

    // The old sound went, and its effect and the clip stay.
    let after = desk.whole();
    let is_there = |id: &Value| after.as_array().unwrap().iter().any(|one| one["id"] == *id);
    let there = [&its_box, &ids["?stays"], other, rack].map(is_there);
    assert_eq!(there, [false, true, true, true]);
    assert_eq!(of(&after, "clip"), of(&before, "clip"));
    let undone = desk.undoes(&made);
    assert_eq!(desk.whole(), before);
    desk.undoes(&undone);
    assert_eq!(desk.whole(), after);
}

/// The numbers and names in the list that came right before this answer.
fn listed(said: &[Value]) -> Vec<(u64, &str)> {
    let [.., list, answer] = said else {
        panic!("{said:?}")
    };
    assert_eq!(answer["is"], "answer", "{answer}");
    let all = list["racks"]["racks"].as_array().expect("the list").iter();
    let all = all.map(|one| {
        (
            one["saved"].as_u64().unwrap(),
            one["name"].as_str().unwrap(),
        )
    });
    all.collect()
}

#[test]
fn a_saved_rack_gets_another_name_or_the_place_of_one_and_songs_dont_change() {
    let mut desk = Desk::new();
    let (track, rack, _) = desk.has_a_rack();
    plays(&desk, &track);
    let one = desk.saves(&rack);
    let (comes, _) = desk.uses_rack(&one);
    let made = desk.edits(json!([{"do": "add_sound", "saved": one}]));
    assert_eq!(made["is"], "change", "{made}");
    drop(comes);
    let song = desk.whole();
    let first = one.as_u64().unwrap();

    let renames = |saved: &Value, name| json!({"is": "rename_rack", "saved": saved, "name": name});
    let said = desk.asks(renames(&one, "Growl"));
    assert_eq!(listed(&said), [(first, "Growl")]);
    // Its old name is free now.
    let two = desk.saves(&rack);
    let second = two.as_u64().unwrap();
    let no = desk.asks(renames(&two, "growl")).pop().unwrap();
    let why = (&no["is"], &no["field"], &no["beside"]);
    assert_eq!(why, (&json!("refused"), &json!("name"), &one), "{no}");
    assert_eq!(no["wrong"], "“Growl” is taken already");

    let said = desk.asks(json!({"is": "replace_rack", "saved": two, "beside": one}));
    assert_eq!(listed(&said), [(second, "Growl")]);
    let no = desk.asks(renames(&one, "Low")).pop().unwrap();
    assert_eq!(no["is"], "refused", "it's gone: {no}");
    let said = desk.asks(json!({"is": "bring_back_rack", "saved": one}));
    let mut both = listed(&said);
    both.sort();
    assert_eq!(both, [(first, "Growl"), (second, "Break")]);

    // It's the same after a new start, where one that was replaced is gone for good.
    desk.asks(json!({"is": "replace_rack", "saved": two, "beside": one}));
    assert_eq!(desk.whole(), song, "no song knows of any of it");
    let folder = desk.has_a_new_song("Another");
    desk.starts_again(&folder);
    let no = desk.asks(json!({"is": "bring_back_rack", "saved": one}));
    assert_eq!(no.last().unwrap()["is"], "refused", "{no:?}");
    let said = desk.asks(renames(&two, "Low"));
    assert_eq!(listed(&said), [(second, "Low")]);
    let (comes, read) = desk.uses_rack(&two);
    assert_eq!(read["name"], "Low", "{read}");
    drop(comes);
}

#[test]
fn a_saved_rack_is_heard_and_leaves_nothing() {
    let mut desk = Desk::new();
    let (_, rack, _) = desk.has_a_rack();
    let saved = desk.saves(&rack);
    let song = desk.whole();
    let mut nodes = of(&song, "node").into_iter();
    let after = nodes.find(|one| one["is"] == "compressor" && one["rack"] == rack);
    let after = after.unwrap()["id"].clone();
    let effect = desk.edits(json!([
        {"do": "ungroup", "id": rack},
        {"do": "group", "as": "?rack", "nodes": [after], "name": "Squeeze"}
    ]));
    let effect = desk.saves(&effect["answer"]["ids"]["?rack"]);

    // In a song that has nothing of it, first while it stands still and then while it plays.
    let new = desk.has_a_new_song("Another");
    let half_a_second = |desk: &mut Desk| {
        let went = desk.dawai.does(r#"{"do":"go on","samples":24000}"#);
        went["loudest"].as_f64().expect("a number")
    };
    let presses = |saved: &Value, note: u64| json!({"is": "try_sound", "saved": saved, "velocity": 100, "note": note});
    assert_eq!(half_a_second(&mut desk), 0.0);
    for note in [1, 2] {
        let answer = desk.asks(presses(&saved, note)).pop().unwrap();
        assert_eq!(answer["is"], "answer", "{answer}");
        assert!(answer["silent"].is_null(), "{answer}");
        let loudest = half_a_second(&mut desk);
        assert!((0.05..=0.51).contains(&loudest), "{loudest}");
        if note == 1 {
            let waveform = desk.window.hears("waveform");
            assert_eq!(waveform["note"], 1, "{waveform}");
        }
        desk.asks(json!({"is": "let_go_note", "note": note}));
        half_a_second(&mut desk);
        assert_eq!(half_a_second(&mut desk), 0.0, "its key is up");
        desk.asks(json!({"is": "play"}));
    }
    let no = desk.asks(presses(&effect, 3)).pop().unwrap();
    assert_eq!(no["is"], "refused");
    assert_eq!(no["wrong"], "This rack makes no sound by itself");
    let no = desk.asks(presses(&json!(99), 4)).pop().unwrap();
    assert_eq!(no["is"], "refused", "{no}");
    assert_eq!(desk.whole(), desk.song);
    assert!(names(new.join("samples")).is_empty());
}

//! Who's who when a song goes from one person to another. Each has a dawai with a folder of its own.
use super::agent::Agent;
use super::common::{Dawai, Place, refused, until, window_secret, with};
use super::window::Window;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const SONG: [&str; 2] = ["--song", "Song.dawai"];
/// Agents are looked for in this one.
const BEN: &str = "data";
const ANNA: &str = "anna";

/// A person's window: who dawai says they are, and all it was sent about the song.
fn sits_down(place: &Place, data: &str, dawai: &Dawai) -> (Window, Value, Value) {
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, whole) = window.greet(&window_secret(&place.at(data)), None);
    (window, hello["you"].clone(), whole)
}

/// Gives the song this name, and gives the change.
fn names(window: &mut Window, name: &str) -> Value {
    let steps = json!([{"set": "song", "field": "name", "now": name}]);
    does(window, json!({"is": "edit", "steps": steps}))
}

fn does(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    let last = window.until(ask).pop().expect("an answer");
    assert_eq!(last["is"], "change", "{last}");
    last["change"].clone()
}

fn name(whole: &Value) -> &Value {
    let all = whole["song"].as_array().expect("a list");
    &all.iter().find(|one| one["id"] == "song").expect("one")["name"]
}

fn person(place: &Place, data: &str) -> Value {
    let read = fs::read_to_string(place.at(data).join("person.json")).expect("it's kept");
    serde_json::from_str(&read).expect("it's JSON")
}

fn history(place: &Place) -> PathBuf {
    place.at("Song.dawai/history.jsonl")
}

#[test]
fn what_someone_else_did_is_theirs() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, ANNA, &SONG);
    let (mut window, anna, whole) = sits_down(&place, ANNA, &dawai);
    assert_eq!(anna, person(&place, ANNA)["id"]);
    assert_eq!(
        whole["people"],
        json!([{"id": anna, "name": "You", "person": true}])
    );
    let hers = names(&mut window, "Anna's");
    assert_eq!(hers["who"], anna);
    dawai.stops("TERM");

    let mut dawai = Dawai::keeps(&place, BEN, &SONG);
    let (mut window, ben, whole) = sits_down(&place, BEN, &dawai);
    assert_ne!(ben, anna);
    let her_name = &person(&place, ANNA)["name"];
    assert_ne!(her_name, "You");
    assert_eq!(
        whole["people"],
        json!([{"id": anna, "name": her_name, "person": true}, {"id": ben, "name": "You", "person": true}])
    );
    assert_eq!(whole["next"], json!({}), "it's hers to undo");
    let his = names(&mut window, "Ben's");
    let juniper = Agent::joins(&place, &dawai);
    let why = juniper.refused("undo", json!({"change": his["edit"]}));
    assert!(why.contains("the person's"), "{why}");
    let why = juniper.refused("undo", json!({"change": hers["edit"]}));
    let whose = format!("{}'s", her_name.as_str().expect("a name"));
    assert!(why.contains(&whose), "{why}");
    does(&mut window, json!({"is": "undo", "number": his["edit"]}));
    let (_, _, whole) = sits_down(&place, BEN, &dawai);
    assert_eq!(name(&whole), "Anna's");
    assert_eq!(whole["next"].get("undo"), None);
    dawai.stops("TERM");

    // She's who she was, and goes on from there.
    let dawai = Dawai::keeps(&place, ANNA, &SONG);
    let (_, you, whole) = sits_down(&place, ANNA, &dawai);
    assert_eq!(you, anna);
    assert_eq!(whole["next"], json!({"undo": hers["edit"]}));
}

/// Every dawai called its person that once, and whose Mac it was isn't in the song.
#[test]
fn p1_in_an_old_song_is_whoever_has_it_open() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, ANNA, &SONG);
    let (mut window, anna, _) = sits_down(&place, ANNA, &dawai);
    let old = names(&mut window, "Old");
    dawai.stops("TERM");
    // As dawai wrote it then.
    let id = anna.as_str().expect("an id");
    for file in [history(&place), place.at("Song.dawai/people.json")] {
        let read = fs::read_to_string(&file).expect("it's saved");
        assert!(read.contains(id));
        fs::write(&file, read.replace(id, "p1")).expect("it's written");
    }
    let was = fs::read_to_string(history(&place)).expect("it's there");

    let mut dawai = Dawai::keeps(&place, BEN, &SONG);
    let (mut window, ben, whole) = sits_down(&place, BEN, &dawai);
    assert_eq!(
        whole["people"],
        json!([{"id": ben, "name": "You", "person": true}])
    );
    assert_eq!(whole["next"], json!({"undo": old["edit"]}));
    let juniper = Agent::joins(&place, &dawai);
    let why = juniper.refused("undo", json!({"change": old["edit"]}));
    assert!(why.contains("the person's"), "{why}");
    let undo = does(&mut window, json!({"is": "undo", "number": old["edit"]}));
    assert_eq!(undo["who"], ben);
    let (_, _, whole) = sits_down(&place, BEN, &dawai);
    assert_ne!(name(&whole), "Old");
    assert_eq!(whole["next"], json!({"redo": undo["edit"]}));
    dawai.stops("TERM");
    // What it had is still there as it was.
    let now = fs::read_to_string(history(&place)).expect("it's there");
    assert!(now.starts_with(&was) && now.len() > was.len(), "{now}");
    let people = fs::read_to_string(place.at("Song.dawai/people.json")).expect("it's saved");
    assert!(people.contains(r#"{"id":"p1","#), "{people}");
}

/// What two real dawais of 24 December 2026 left behind, from before people had their own ids: the person named the song "Rain", an
/// agent added a track, and the person named the song "Snow" and undid that. `tests/old` has their files as they were. 172e4a70 kept
/// no people with a song, so there the agent's name comes from dawai's own list.
#[test]
fn songs_of_older_dawais_are_still_yours_and_the_agents() {
    for version in ["a2ed9248", "172e4a70"] {
        let place = Place::new();
        let old = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/old");
        for folder in [BEN, "Song.dawai"] {
            fs::create_dir(place.at(folder)).expect("a folder");
            let files = fs::read_dir(old.join(version).join(folder)).expect("it's there");
            for file in files.map(|file| file.expect("a file")) {
                let to = place.at(folder).join(file.file_name());
                fs::copy(file.path(), to).expect("a copy");
            }
        }
        let was = fs::read_to_string(history(&place)).expect("it's there");
        let edits = was.lines().skip(1).map(|line| {
            let line: Value = serde_json::from_str(line).expect("it's JSON");
            (line["edit"].clone(), line["who"].clone())
        });
        let edits: Vec<_> = edits.collect();
        let [(rain, _), _, _, (undo, _)] = &edits[..] else {
            panic!("{was}")
        };
        assert!([0, 2, 3].iter().all(|n| edits[*n].1 == "p1"), "{was}");

        let mut dawai = Dawai::keeps(&place, BEN, &SONG);
        let how = dawai.does(r#"{"do":"how are you"}"#);
        assert_eq!(how["notes"], json!([]), "everyone is known");
        let (mut window, you, whole) = sits_down(&place, BEN, &dawai);
        assert_eq!(whole["next"], json!({"undo": rain, "redo": undo}));
        let mut people: Vec<_> = whole["people"].as_array().expect("a list").clone();
        people.sort_by_key(|one| one["name"].to_string());
        let agent = json!({"id": edits[1].1, "name": "Juniper", "person": false});
        assert_eq!(
            people,
            [agent, json!({"id": you, "name": "You", "person": true})]
        );

        let juniper = Agent::again(&place, &dawai, "Juniper");
        let said = juniper.does("look", json!({}));
        assert!(said.starts_with("You are Juniper, as before."), "{said}");
        let why = juniper.refused("undo", json!({"change": rain}));
        assert!(why.contains("the person's"), "{why}");
        assert!(super::has(&super::song(&dawai, &place), "Lead"));
        juniper.does("undo", json!({}));
        assert!(!super::has(&super::song(&dawai, &place), "Lead"));
        does(&mut window, json!({"is": "undo", "number": rain}));
        let (_, _, whole) = sits_down(&place, BEN, &dawai);
        assert!(!["Rain", "Snow"].iter().any(|one| name(&whole) == one));
        dawai.stops("TERM");
        let now = fs::read_to_string(history(&place)).expect("it's there");
        assert!(now.starts_with(&was), "{now}");
    }
}

#[test]
fn you_are_the_same_in_the_next_song() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, BEN, &["--songs", "songs"]);
    let juniper = Agent::joins(&place, &dawai);
    juniper.does("project", json!({"do": "new", "name": "Rain"}));
    let (mut window, you, whole) = sits_down(&place, BEN, &dawai);
    assert_eq!(you, person(&place, BEN)["id"]);
    let people = whole["people"].as_array().expect("a list");
    assert!(people.contains(&json!({"id": you, "name": "You", "person": true})));
    // The agent has only called in the song before.
    let juniper = people.iter().find(|one| one["name"] == "Juniper");
    assert_eq!(juniper.expect("it came along")["is"], "here");
    let yours = names(&mut window, "Snow");
    assert_eq!(yours["who"], you);
    let (_, _, whole) = sits_down(&place, BEN, &dawai);
    assert_eq!(whole["next"], json!({"undo": yours["edit"]}));
}

/// With a new one, all that they did would be someone else's.
#[test]
fn an_id_that_cant_be_read_is_never_made_anew() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, BEN, &SONG);
    dawai.stops("TERM");
    let file = place.at(BEN).join("person.json");
    let right = fs::read_to_string(&file).expect("it's kept");
    let words = with(&place.at(BEN), (0, 0), &SONG);
    let nameless = right.replace("\"name\"", "\"nam\"");
    for wrong in [
        "",
        &right[..right.len() / 2],
        "{\"id\": \"p1\", \"name\": \"Ben\"}",
        &nameless,
    ] {
        fs::write(&file, wrong).expect("it's written");
        let why = refused(&place, &words);
        assert!(
            why.contains("which changes in your songs are yours") && why.contains("person.json"),
            "{why}"
        );
        assert_eq!(fs::read_to_string(&file).expect("it's there"), wrong);
    }
    fs::write(&file, &right).expect("it's written");
    let dawai = Dawai::keeps(&place, BEN, &SONG);
    let (_, you, _) = sits_down(&place, BEN, &dawai);
    assert_eq!(person(&place, BEN)["id"], you);
}

const OLD: &str = "Quill Oldname";
const NEW: &str = "Ana Newname";
const FIRST: &str = "songs/First song.dawai";

/// They have had dawai for a while, under a name that's made up.
fn has_an_old_name(place: &Place) {
    fs::create_dir_all(place.at(BEN)).expect("a folder");
    let is = json!({"id": "p0123456789abcdef", "name": OLD});
    fs::write(place.at(BEN).join("person.json"), is.to_string()).expect("it's written");
}

fn asks_name(window: &mut Window, name: &str) -> Vec<Value> {
    let ask = window.asks(json!({"is": "your_name", "name": name}));
    window.until(ask)
}

/// The files anywhere in this folder that have this in them.
fn with_text(folder: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = vec![];
    for file in fs::read_dir(folder).expect("a folder") {
        // It can be swapped for a new one while this looks.
        let at = file.expect("a file").path();
        if at.is_dir() {
            found.extend(with_text(&at, text));
        } else if let Ok(all) = fs::read(&at)
            && String::from_utf8_lossy(&all).contains(text)
        {
            found.push(at);
        }
    }
    found
}

/// Their old one is nowhere in a song's folder then, and all that they did is still theirs.
#[test]
fn a_person_changes_the_name_that_goes_with_their_songs() {
    let place = Place::new();
    has_an_old_name(&place);
    let more = ["--songs", "songs"];
    let first = place.at(FIRST);
    let mut dawai = Dawai::keeps(&place, BEN, &more);
    let (mut one, you, whole) = sits_down(&place, BEN, &dawai);
    assert_eq!(whole["your_name"], OLD);
    let yours = names(&mut one, "Rain");
    until("the song has their name", || {
        !with_text(&first, OLD).is_empty()
    });

    // Another song is open when it's changed.
    one.asks(json!({"is": "new_song", "name": "Snow"}));
    while one.hear().is_some() {}
    let first = place.at("songs/Rain.dawai");
    until("its folder has its name", || first.exists());
    let unread = first.join("people-unread-1.json");
    fs::write(&unread, format!("damaged {OLD}")).expect("it's written");
    let (mut one, _, _) = sits_down(&place, BEN, &dawai);
    let (mut two, _, _) = sits_down(&place, BEN, &dawai);
    let all = asks_name(&mut one, &format!(" {NEW} "));
    let news = json!({"is": "your_name", "your_name": NEW});
    assert_eq!(
        (all.len(), &all[0], &all[1]["is"]),
        (2, &news, &json!("answer"))
    );
    assert_eq!(two.hears("your_name"), news);
    let kept = json!({"id": you, "name": NEW, "renamed": true});
    assert_eq!(person(&place, BEN), kept);
    let snow = place.at("songs/Snow.dawai");
    until("it's in the song", || {
        !with_text(&snow, NEW).is_empty() && with_text(&snow, OLD).is_empty()
    });
    // The same again is no news. And what can't be a name says why.
    assert_eq!(asks_name(&mut one, NEW).len(), 1);
    for wrong in ["", "  ", "Ana\nEve", &"a".repeat(81)] {
        let why = asks_name(&mut one, wrong).pop().expect("an answer");
        assert_eq!(
            (&why["is"], &why["field"]),
            (&json!("refused"), &json!("name"))
        );
    }
    assert_eq!(person(&place, BEN), kept);

    // The other song gets it when it's opened.
    assert!(!with_text(&first, OLD).is_empty());
    one.asks(json!({"is": "open_song", "name": "Rain"}));
    while one.hear().is_some() {}
    until("the other song has it", || {
        !with_text(&first, NEW).is_empty() && with_text(&first, OLD).is_empty()
    });
    assert!(!unread.exists());
    let juniper = Agent::joins(&place, &dawai);
    let look = juniper.does("look", json!({}));
    assert!(!look.contains(NEW) && !look.contains(OLD), "{look}");
    dawai.stops("TERM");

    // Its list is damaged, and dawai starts with it.
    let people = first.join("people.json");
    fs::write(&people, format!("damaged {OLD}")).expect("it's written");
    fs::write(&unread, format!("damaged {OLD}")).expect("it's written");
    let mut dawai = Dawai::keeps(&place, BEN, &more);
    let (mut window, now, whole) = sits_down(&place, BEN, &dawai);
    assert_eq!((&now, &whole["your_name"]), (&you, &json!(NEW)));
    until("the list is made again", || {
        with_text(&first, NEW) == [people.clone()]
    });
    assert_eq!(with_text(&first, OLD), Vec::<PathBuf>::new());
    assert_eq!(whole["next"], json!({"undo": yours["edit"]}));
    does(&mut window, json!({"is": "undo", "number": yours["edit"]}));
    dawai.stops("TERM");
    assert_eq!(with_text(&place.at(""), OLD), Vec::<PathBuf>::new());
}

#[test]
fn a_name_that_cant_be_saved_stays_as_it_was() {
    let place = Place::new();
    has_an_old_name(&place);
    let dawai = Dawai::keeps(&place, BEN, &SONG);
    let (mut window, _, _) = sits_down(&place, BEN, &dawai);
    let song = place.at("Song.dawai");
    until("the song has their name", || {
        !with_text(&song, OLD).is_empty()
    });
    // Where a new one is written first, so it can't be.
    let in_the_way = place.at(BEN).join("person.json.new");
    fs::create_dir_all(in_the_way.join("full")).expect("a folder");
    let before = person(&place, BEN);
    let why = asks_name(&mut window, NEW).pop().expect("an answer");
    assert_eq!(
        (&why["is"], &why["field"]),
        (&json!("refused"), &Value::Null)
    );
    let wrong = why["wrong"].as_str().expect("why");
    assert!(wrong.starts_with("dawai couldn't save it: "), "{wrong}");
    assert_eq!(person(&place, BEN), before);
    // This is on disk after anything that was handed over before it.
    names(&mut window, "Rain");
    let ask = window.asks(json!({"is": "save"}));
    window.until(ask);
    assert_eq!(with_text(&song, NEW), Vec::<PathBuf>::new());
    let (_, _, whole) = sits_down(&place, BEN, &dawai);
    assert_eq!(whole["your_name"], OLD);
    // Once it can, it's done.
    fs::remove_dir_all(&in_the_way).expect("it's ours");
    let all = asks_name(&mut window, NEW);
    assert_eq!(all.last().expect("an answer")["is"], "answer");
    assert_eq!(person(&place, BEN)["name"], NEW);
}

//! A song has one name, whoever gave it: the same in the list, after an undo and after a restart. Its folder stays where it is.
use super::agent::{Agent, number, person, song};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

const SONGS: [&str; 2] = ["--songs", "songs"];

fn opened(place: &Place) -> Dawai {
    Dawai::keeps(place, "data", &SONGS)
}

fn named(name: &str) -> Value {
    json!({"steps": [{"set": {"song.name": name}}]})
}

/// Another song, whoever else is here. The agent has seen it after this.
fn goes(agent: &Agent, what: &str, name: &str) -> String {
    let said = agent.does("project", json!({"do": what, "name": name, "anyway": true}));
    agent.does("look", json!({}));
    said
}

/// The songs as an agent reads them.
fn list(agent: &Agent) -> Vec<String> {
    let said = agent.does("project", json!({"do": "list"}));
    said.lines().skip(1).map(String::from).collect()
}

/// What's in the songs folder.
fn folders(place: &Place) -> Vec<String> {
    let all = fs::read_dir(place.at("songs")).unwrap();
    let names = all.map(|one| one.unwrap().file_name().into_string().unwrap());
    let mut names: Vec<String> = names.collect();
    names.sort();
    names
}

/// Every file of this song, and what's in it.
fn files(place: &Place, folder: &str) -> Vec<(String, Vec<u8>)> {
    let all = fs::read_dir(place.at("songs").join(folder)).unwrap();
    let files = all.map(|one| one.unwrap().path());
    let mut files: Vec<_> = files
        .filter(|at| at.is_file())
        .map(|at| (at.display().to_string(), fs::read(&at).unwrap()))
        .collect();
    files.sort();
    files
}

/// As Finder does.
fn duplicates(from: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for one in fs::read_dir(from).unwrap() {
        let at = one.unwrap().path();
        let there = to.join(at.file_name().unwrap());
        match at.is_dir() {
            true => duplicates(&at, &there),
            false => drop(fs::copy(&at, &there).unwrap()),
        }
    }
}

#[test]
fn a_song_has_one_name_also_after_an_undo_and_a_restart() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", named("Dusk"));
    assert_eq!(list(&fern), ["Dusk (open)"]);
    let said = goes(&fern, "new", "Rain");
    assert!(said.contains("Before it, \"Dusk\" was open."), "{said}");
    assert_eq!(list(&fern), ["Dusk", "Rain (open)"]);

    // Another song has it, however it's written. Nothing changes then.
    let before = song(&dawai, &place);
    let said = fern.refused("edit", named("dusk"));
    let taken = "There's already a song called \"dusk\". Give another name.";
    assert!(said.contains(taken), "{said}");
    for wrong in ["a/b", ".Rain", " "] {
        fern.refused("edit", named(wrong));
    }
    assert_eq!(song(&dawai, &place), before);
    // Its own name doesn't count.
    fern.does("edit", named("RAIN"));
    assert_eq!(list(&fern), ["Dusk", "RAIN (open)"]);
    fern.does("undo", json!({}));
    assert_eq!(list(&fern), ["Dusk", "Rain (open)"]);
    fern.does("edit", named("Hail"));

    dawai.stops("TERM");
    let dawai = opened(&place);
    let fern = Agent::again(&place, &dawai, &fern.name);
    assert_eq!(list(&fern), ["Dusk", "Hail (open)"]);
    // It's known right after the start, too.
    fern.does("look", json!({}));
    fern.refused("edit", named("Dusk"));
    goes(&fern, "open", "Dusk");
    assert_eq!(list(&fern), ["Dusk (open)", "Hail"]);
    assert_eq!(folders(&place), ["First song.dawai", "Rain.dawai"]);
}

/// A new song may have the name that another had before, and then nobody can bring that back.
#[test]
fn a_name_thats_taken_since_stays_with_the_song_that_has_it() {
    let place = Place::new();
    let dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    let renamed = number(&fern.does("edit", named("Dusk")));
    goes(&fern, "new", "Snow");
    let dusk = files(&place, "First song.dawai");

    // Its folder is there already, with Dusk in it.
    goes(&fern, "new", "First song");
    assert_eq!(list(&fern), ["Dusk", "First song (open)", "Snow"]);
    let all = ["First song 2.dawai", "First song.dawai", "Snow.dawai"];
    assert_eq!(folders(&place), all);
    assert_eq!(files(&place, "First song.dawai"), dusk);

    goes(&fern, "open", "Dusk");
    let before = song(&dawai, &place);
    let said = fern.refused("undo", json!({"change": renamed}));
    let taken = "There's already a song called \"First song\"";
    assert!(said.contains(taken), "{said}");
    let (mut window, _) = person(&dawai, &place);
    let ask = window.asks(json!({"is": "undo", "number": renamed}));
    let no = window.until(ask).pop().unwrap();
    let taken = "There's already a song called “First song”";
    assert_eq!(
        (&no["is"], &no["wrong"]),
        (&json!("refused"), &json!(taken))
    );
    assert_eq!(song(&dawai, &place), before);

    // Once the other one is called something else, it can.
    goes(&fern, "open", "First song");
    fern.does("edit", named("Morning"));
    goes(&fern, "open", "Dusk");
    let undo = number(&fern.does("undo", json!({"change": renamed})));
    assert_eq!(list(&fern), ["First song (open)", "Morning", "Snow"]);
    fern.does("undo", json!({"change": undo}));
    assert_eq!(list(&fern), ["Dusk (open)", "Morning", "Snow"]);
    assert_eq!(folders(&place), all);
}

/// The ordinary edit of the window, as "Rename this song…" sends it.
#[test]
fn a_person_renames_the_song_by_the_same_rules() {
    let place = Place::new();
    let dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    goes(&fern, "new", "Rain");
    let (mut window, _) = person(&dawai, &place);
    let names = |window: &mut Window, name: &str| {
        let steps = json!([{"set": "song", "field": "name", "now": name}]);
        let ask = window.asks(json!({"is": "edit", "steps": steps}));
        window.until(ask).pop().unwrap()
    };
    let songs = |window: &mut Window| {
        let ask = window.asks(json!({"is": "songs"}));
        window.until(ask).pop().unwrap()["songs"].clone()
    };
    let no = names(&mut window, "first song");
    assert_eq!(no["is"], "refused", "{no}");
    assert_eq!(no["wrong"], "There's already a song called “first song”");
    assert_eq!(no["fix"], "Give another name");
    let no = names(&mut window, "a/b");
    assert_eq!(no["wrong"], "A name can't have /, \\ or : in it");
    assert_eq!(names(&mut window, " ")["wrong"], "Give it a name");
    let both = json!([{"name": "First song"}, {"name": "Rain", "open": true}]);
    assert_eq!(songs(&mut window), both);

    let yes = names(&mut window, "Dusk");
    assert_eq!(yes["is"], "change", "{yes}");
    let both = json!([{"name": "Dusk", "open": true}, {"name": "First song"}]);
    assert_eq!(songs(&mut window), both);
    // The same name again is no change.
    let same = names(&mut window, "Dusk");
    assert_eq!((&same["is"], same.get("change")), (&json!("answer"), None));
}

#[test]
fn two_songs_with_one_name_are_told_apart_and_a_damaged_one_goes_by_its_folder() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    goes(&fern, "new", "Rain");
    dawai.stops("TERM");
    let at = |name: &str| place.at("songs").join(name);
    duplicates(&at("Rain.dawai"), &at("Rain copy.dawai"));
    fs::create_dir(at("Broken.dawai")).unwrap();
    fs::write(at("Broken.dawai/song.jsonl"), "nonsense").unwrap();

    let dawai = opened(&place);
    let fern = Agent::again(&place, &dawai, &fern.name);
    let copy = "Rain (in Rain copy)";
    let all = ["Broken", "First song", "Rain (open)", copy];
    assert_eq!(list(&fern), all);
    fern.does("look", json!({}));
    let said = goes(&fern, "open", copy);
    assert!(said.contains("Before it, \"Rain\" was open."), "{said}");
    let open = format!("{copy} (open)");
    assert_eq!(list(&fern), ["Broken", "First song", "Rain", &open]);
    // Now it has a name of its own, so its folder is no matter.
    fern.does("edit", named("Drizzle"));
    let all = ["Broken", "Drizzle (open)", "First song", "Rain"];
    assert_eq!(list(&fern), all);
    let said = fern.refused("project", json!({"do": "open", "name": "Broken"}));
    assert!(said.contains("Broken.dawai"), "{said}");
    fern.refused("project", json!({"do": "new", "name": "broken"}));
    goes(&fern, "new", "Rain copy");
    assert!(at("Rain copy 2.dawai").is_dir());
    let all = [
        "Broken",
        "Drizzle",
        "First song",
        "Rain",
        "Rain copy (open)",
    ];
    assert_eq!(list(&fern), all);
    assert_eq!(
        fs::read(at("Broken.dawai/song.jsonl")).unwrap(),
        b"nonsense"
    );
}

#[test]
fn a_new_name_isnt_another_song() {
    let place = Place::new();
    let dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    goes(&fern, "new", "Rain");
    let tempo = json!({"steps": [{"set": {"song.tempo": 97}}]});
    let said = moss.refused("edit", tempo.clone());
    assert!(said.contains("another song, \"Rain\""), "{said}");
    moss.does("look", json!({}));
    fern.does("edit", named("Snow"));
    // Moss isn't stopped by that.
    let said = moss.does("edit", tempo);
    assert!(!said.contains("another song"), "{said}");
    for one in [&fern, &moss] {
        let said = one.does("look", json!({}));
        assert!(!said.contains("another song"), "{said}");
    }
    // Then there is another, and Moss hears what its own is called by now.
    goes(&fern, "open", "First song");
    let said = moss.does("look", json!({}));
    assert!(said.contains("another song, \"First song\""), "{said}");
    assert!(said.contains("are all in \"Snow\""), "{said}");
}

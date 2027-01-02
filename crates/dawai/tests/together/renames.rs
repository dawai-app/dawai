//! A song has one name, whoever gave it: the same in the list, after an undo and after a restart. Its folder gets it once the song
//! is closed.
use super::agent::{Agent, number, person, song};
use super::common::{Dawai, Place};
use super::window::Window;
use super::{has, until};
use serde_json::{Value, json};
use std::fs;

const SONGS: [&str; 2] = ["--songs", "songs"];
const HOW: &str = r#"{"do":"how are you"}"#;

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

#[test]
fn a_song_has_one_name_also_after_an_undo_and_a_restart() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", named("Dusk"));
    assert_eq!(list(&fern), ["Dusk (open)"]);
    // Nothing moves while it's being saved there.
    assert_eq!(folders(&place), ["First song.dawai"]);
    let said = goes(&fern, "new", "Rain");
    assert!(said.contains("Before it, \"Dusk\" was open."), "{said}");
    assert_eq!(list(&fern), ["Dusk", "Rain (open)"]);
    assert_eq!(folders(&place), ["Dusk.dawai", "Rain.dawai"]);

    // Another song has it, however it's written. Nothing changes then.
    let before = song(&dawai, &place);
    let said = fern.refused("edit", named("dusk"));
    let taken = "There's already a song called \"dusk\" in this folder. Give another name.";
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
    assert_eq!(folders(&place), ["Dusk.dawai", "Hail.dawai"]);
    let dawai = opened(&place);
    assert!(dawai.song().ends_with("Hail.dawai"));
    let fern = Agent::again(&place, &dawai, &fern.name);
    assert_eq!(list(&fern), ["Dusk", "Hail (open)"]);
    // It's known right after the start, too.
    fern.does("look", json!({}));
    fern.refused("edit", named("Dusk"));
    goes(&fern, "open", "Dusk");
    assert_eq!(list(&fern), ["Dusk (open)", "Hail"]);

    // In Finder, while it's closed.
    fs::rename(place.at("songs/Hail.dawai"), place.at("songs/Storm.dawai")).unwrap();
    assert_eq!(list(&fern), ["Dusk (open)", "Storm"]);
    goes(&fern, "open", "Storm");
    assert!(has(&song(&dawai, &place), "Storm"));
    assert_eq!(list(&fern), ["Dusk", "Storm (open)"]);
    assert_eq!(folders(&place), ["Dusk.dawai", "Storm.dawai"]);
}

/// Killed, so nothing is done in order: the next start gives the folder its name.
#[test]
fn a_rename_outlives_a_crash() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", named("Dusk"));
    until("it's saved", || dawai.does(HOW)["saved"] == true);
    dawai.dies();
    assert_eq!(folders(&place), ["First song.dawai"]);
    let dawai = opened(&place);
    assert!(dawai.song().ends_with("Dusk.dawai"));
    let fern = Agent::again(&place, &dawai, &fern.name);
    assert_eq!(list(&fern), ["Dusk (open)"]);
    assert_eq!(folders(&place), ["Dusk.dawai"]);
}

/// A new song may have the name that another had before, and then nobody can bring that back.
#[test]
fn a_name_thats_taken_since_stays_with_the_song_that_has_it() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    let renamed = number(&fern.does("edit", named("Dusk")));
    // The folder of that name is still the one that's open. So this one's gets the name when it's closed itself.
    goes(&fern, "new", "First song");
    assert_eq!(list(&fern), ["Dusk", "First song (open)"]);
    assert_eq!(folders(&place), ["Dusk.dawai", "First song 2.dawai"]);

    goes(&fern, "open", "Dusk");
    assert_eq!(folders(&place), ["Dusk.dawai", "First song.dawai"]);
    let before = song(&dawai, &place);
    let said = fern.refused("undo", json!({"change": renamed}));
    let taken = "There's already a song called \"First song\" in this folder";
    assert!(said.contains(taken), "{said}");
    let (mut window, _) = person(&dawai, &place);
    let ask = window.asks(json!({"is": "undo", "number": renamed}));
    let no = window.until(ask).pop().unwrap();
    let taken = "There's already a song called “First song” in this folder";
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
    assert_eq!(list(&fern), ["First song (open)", "Morning"]);
    fern.does("undo", json!({"change": undo}));
    assert_eq!(list(&fern), ["Dusk (open)", "Morning"]);
    dawai.stops("TERM");
    assert_eq!(folders(&place), ["Dusk.dawai", "Morning.dawai"]);
}

/// Somebody puts another thing there in Finder after the rename.
#[test]
fn a_folder_that_cant_follow_keeps_its_name_and_thats_told() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", named("Dusk"));
    let dusk = place.at("songs/Dusk.dawai");
    fs::create_dir(&dusk).unwrap();
    let said = goes(&fern, "new", "Rain");
    let told = "“Dusk” is still called “First song” in Finder.";
    assert_eq!(said.matches(told).count(), 1, "{said}");
    assert!(dawai.does(HOW)["notes"].to_string().contains(told));
    assert_eq!(list(&fern), ["First song", "Rain (open)"]);
    goes(&fern, "open", "First song");
    assert!(has(&song(&dawai, &place), "First song"));
    assert!(
        dawai.does(HOW)["notes"]
            .to_string()
            .contains("was called “Dusk”")
    );
    assert_eq!(fs::read_dir(dusk).unwrap().count(), 0);
    let all = ["Dusk.dawai", "First song.dawai", "Rain.dawai"];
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
    assert_eq!(
        no["wrong"],
        "There's already a song called “first song” in this folder"
    );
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

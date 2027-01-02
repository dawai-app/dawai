//! Versions of a song in a real dawai: a window makes and names them while an agent works on the song, and they're there after a
//! restart and after a crash.
use super::agent::{Agent, person, song};
use super::common::{Dawai, Place, until};
use super::window::Window;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::PermissionsExt;

fn opened(place: &Place) -> Dawai {
    Dawai::keeps(place, "data", &["--songs", "songs"])
}

fn tempo(bpm: u32) -> Value {
    json!({"steps": [{"set": {"song.tempo": bpm}}]})
}

/// The person's window, from right after it was sent the song.
fn comes(dawai: &Dawai, place: &Place) -> Window {
    let (mut window, _) = person(dawai, place);
    window.hears_versions = true;
    window
}

/// What the window is told of the versions, once the song is on this one and has changed since or not.
fn hears(window: &mut Window, on: (u64, bool)) -> Value {
    let on = json!({"version": on.0, "changed": on.1});
    loop {
        let next = window.hear().expect("it's open");
        if next["is"] == "versions" && next["on"] == on {
            return next["versions"].clone();
        }
    }
}

/// What it's answered, and the last list that came before that.
fn asks(window: &mut Window, ask: Value) -> (Value, Option<Value>) {
    let ask = window.asks(ask);
    let mut all = window.until(ask);
    let answer = all.pop().expect("an answer");
    let list = all.into_iter().rev().find(|one| one["is"] == "versions");
    (answer, list)
}

/// The song gets to be on this version, if the last list before the answer didn't say so already.
fn is_on(window: &mut Window, list: Option<Value>, on: (u64, bool)) {
    let now = json!({"version": on.0, "changed": on.1});
    if list.is_none_or(|list| list["on"] != now) {
        hears(window, on);
    }
}

fn names(versions: &Value) -> Vec<(u64, &str, &str)> {
    let all = versions.as_array().expect("a list").iter();
    all.map(|one| {
        let text = |field: &str| one[field].as_str().unwrap_or("-");
        (one["version"].as_u64().unwrap(), text("name"), text("by"))
    })
    .collect()
}

#[test]
fn a_window_makes_versions_and_they_are_there_after_a_crash() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    let mut window = comes(&dawai, &place);
    let make = |name: &str| json!({"is": "new_version", "name": name});
    let (answer, list) = asks(&mut window, make("First"));
    assert_eq!((&answer["version"], answer.get("same")), (&json!(1), None));
    let list = list.expect("it's in the list by then");
    assert_eq!(names(&list["versions"]), [(1, "First", "You")]);
    assert_eq!(list["on"], json!({"version": 1, "changed": false}));
    let folder = dawai.song().join("versions");
    let first = fs::read(folder.join("1/song.jsonl")).unwrap();

    // An edit and its undo.
    fern.does("edit", tempo(124));
    hears(&mut window, (1, true));
    fern.does("undo", json!({}));
    hears(&mut window, (1, false));
    let (answer, _) = asks(&mut window, make("Nothing new"));
    assert_eq!(
        (&answer["version"], &answer["same"]),
        (&json!(1), &json!(true))
    );
    // Nor is another name for the song anything new.
    let renamed = json!({"steps": [{"set": {"song.name": "Dusk"}}]});
    fern.does("edit", renamed);
    let (answer, _) = asks(&mut window, make("Nothing new"));
    assert_eq!(answer["same"], true);

    // What still waits for its bar is in it.
    dawai.does(r#"{"do":"play"}"#);
    dawai.does(r#"{"do":"go on","samples":1000}"#);
    fern.does("edit", tempo(125));
    let (answer, _) = asks(&mut window, json!({"is": "new_version"}));
    assert_eq!(answer["version"], 2);
    let second = fs::read_to_string(folder.join("2/song.jsonl")).unwrap();
    assert!(second.contains("\"bpm\":125"), "{second}");

    let named = json!({"is": "name_version", "version": 2, "name": " Faster "});
    let (answer, list) = asks(&mut window, named);
    assert_ne!(answer["is"], "refused", "{answer}");
    let all = [(2, "Faster", "You"), (1, "First", "You")];
    assert_eq!(names(&list.expect("it's told")["versions"]), all);
    let none = json!({"is": "name_version", "version": 9, "name": "Nobody"});
    let (answer, _) = asks(&mut window, none);
    assert_eq!(answer["is"], "refused", "{answer}");

    // It was told, so it's on the disk.
    dawai.dies();
    let mut dawai = opened(&place);
    let mut window = comes(&dawai, &place);
    assert_eq!(names(&hears(&mut window, (2, false))), all);
    let fern = Agent::again(&place, &dawai, &fern.name);
    fern.does("look", json!({}));
    fern.does("edit", tempo(90));
    hears(&mut window, (2, true));
    dawai.stops("TERM");
    // One from a newer dawai is listed as that, and nothing touches it.
    let third = dawai.song().parent().unwrap().join("Dusk.dawai/versions/3");
    fs::create_dir(&third).unwrap();
    let newer = "{\"dawai\":\"version\",\"version\":99}\n";
    fs::write(third.join("version.json"), newer).unwrap();
    let dawai = opened(&place);
    let mut window = comes(&dawai, &place);
    let list = hears(&mut window, (2, true));
    assert_eq!(list[0]["cant"], "newer", "{list}");
    let (answer, _) = asks(&mut window, make("After it"));
    assert_eq!(answer["version"], 4, "{answer}");
    let folder = dawai.song().join("versions");
    assert_eq!(
        fs::read(folder.join("3/version.json")).unwrap(),
        newer.as_bytes()
    );
    assert_eq!(fs::read(folder.join("1/song.jsonl")).unwrap(), first);
}

/// While the song plays and an agent's edit waits for its bar.
#[test]
fn a_person_opens_a_version_and_takes_it_back() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    let mut window = comes(&dawai, &place);
    asks(&mut window, json!({"is": "new_version", "name": "First"}));
    let first = song(&dawai, &place);
    fern.does("edit", tempo(91));
    let before = song(&dawai, &place);
    dawai.does(r#"{"do":"play"}"#);
    dawai.does(r#"{"do":"go on","samples":1000}"#);
    fern.does("edit", tempo(125));

    let open = |number: u64| json!({"is": "open_version", "version": number});
    // Where the work can't be kept, nothing is opened.
    let folder = dawai.song().join("versions");
    let may_write = |may: bool| {
        let mode = if may { 0o755 } else { 0o555 };
        fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    };
    may_write(false);
    // Root may write anywhere, so there it can't be tried.
    if fs::write(folder.join("try"), "").is_err() {
        let (answer, _) = asks(&mut window, open(1));
        assert_eq!(answer["is"], "refused", "{answer}");
        assert_ne!(song(&dawai, &place), first);
    }
    may_write(true);
    let _ = fs::remove_file(folder.join("try"));

    let (answer, list) = asks(&mut window, open(1));
    assert_eq!(answer["made_version"], 2, "{answer}");
    assert_eq!(song(&dawai, &place), first);
    is_on(&mut window, list, (1, false));
    let kept = fs::read_to_string(folder.join("2/song.jsonl")).unwrap();
    assert!(kept.contains("\"bpm\":125"), "{kept}");
    let told = fern.does("look", json!({}));
    let news = "opened another version of the song, and Version 2 has it";
    assert!(told.contains(news), "{told}");
    until("look says which one it's on", || {
        let said = fern.does("look", json!({}));
        said.contains("\nVersions: 2, 1 \"First\". The song is on 1, unchanged.\n")
    });

    let undo = json!({"is": "undo", "number": answer["change"]});
    let (answer, list) = asks(&mut window, undo);
    assert_ne!(answer["is"], "refused", "{answer}");
    assert_eq!(song(&dawai, &place), before);
    is_on(&mut window, list, (2, true));

    let (answer, _) = asks(&mut window, open(9));
    assert_eq!(answer["is"], "refused", "{answer}");
    let (answer, _) = asks(&mut window, open(1));
    assert_eq!(answer["made_version"], 3, "{answer}");
    dawai.stops("TERM");
    let dawai = opened(&place);
    let mut window = comes(&dawai, &place);
    hears(&mut window, (1, false));
    assert_eq!(song(&dawai, &place), first);
    let (answer, _) = asks(&mut window, json!({"is": "new_version"}));
    assert_eq!(
        (&answer["version"], &answer["same"]),
        (&json!(1), &json!(true))
    );
}

/// What an agent is told: when a version is made, when there's nothing new for one, and what `look` says.
#[test]
fn an_agent_makes_versions_and_look_says_which_the_song_is_on() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    let version = |fields: Value| fern.does("project", fields);
    let named = |name: &str| json!({"do": "version", "name": name});
    // The disk is another thread's, so `look` can be a moment behind.
    let looks = |line: &str| {
        until(line, || {
            let said = fern.does("look", json!({}));
            said.contains(&format!("\n{line}\n"))
        })
    };
    let said = fern.does("look", json!({}));
    assert!(!said.contains("Versions:"), "{said}");

    let made = "is made: it has the song as it is now.";
    let said = version(named(" Before the drop "));
    assert!(
        said.ends_with(&format!("Version 1, \"Before the drop\", {made}")),
        "{said}"
    );
    looks("Versions: 1 \"Before the drop\". The song is on 1, unchanged.");
    let said = version(named("Again"));
    let same = "Nothing has changed since version 1, \"Before the drop\", so no new one is made: \
        that one has the song as it is now.";
    assert!(
        said.ends_with(&format!("{same} It isn't renamed.")),
        "{said}"
    );

    fern.does("edit", tempo(124));
    looks("Versions: 1 \"Before the drop\". The song is on 1, changed since.");
    // What still waits for its bar is in it, also while it plays.
    dawai.does(r#"{"do":"play"}"#);
    dawai.does(r#"{"do":"go on","samples":1000}"#);
    fern.does("edit", tempo(125));
    let said = version(json!({"do": "version"}));
    assert!(said.ends_with(&format!("Version 2 {made}")), "{said}");
    let second = fs::read_to_string(dawai.song().join("versions/2/song.jsonl")).unwrap();
    assert!(second.contains("\"bpm\":125"), "{second}");
    looks("Versions: 2, 1 \"Before the drop\". The song is on 2, unchanged.");

    let said = fern.refused("project", named("two\nlines"));
    assert!(said.contains("A name is one line of plain text."), "{said}");
}

/// Back, forward and back to what was there before, while it plays, with a person's window and a second agent there.
#[test]
fn an_agent_opens_versions_and_nobody_loses_anything() {
    let place = Place::new();
    let mut dawai = opened(&place);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    let mut window = comes(&dawai, &place);
    let version = |name: &str| json!({"do": "version", "name": name});
    let open = |name: &str| json!({"do": "open version", "name": name});
    let said = fern.does("project", json!({"do": "open version"}));
    assert!(said.contains("This song has no versions yet."), "{said}");
    fern.does("project", version("First"));
    let first = song(&dawai, &place);
    fern.does("edit", tempo(91));
    fern.does("project", version("Faster"));
    let second = song(&dawai, &place);
    fern.does("edit", tempo(92));
    moss.does("look", json!({}));

    let plays_to = |dawai: &mut Dawai, samples: u32| {
        dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
    };
    dawai.does(r#"{"do":"play"}"#);
    plays_to(&mut dawai, 1_000);
    // Each has an edit that waits for its bar.
    fern.does("edit", tempo(125));
    let softer = json!({"steps": [{"set": {"bass.level": "-20 dB"}}]});
    moss.does("edit", softer);
    let third = song(&dawai, &place);

    let said = fern.does("project", open("fIRST"));
    for says in [
        " lands at bar 2, in ",
        " s: the song is as in version 1, \"First\", then. What was there before is version 3: open that, or `undo`, to go back. 1 of your edits that still waited is in version 3 and not in the song, also after `undo`. Call `look` before you go on.",
    ] {
        assert!(said.contains(says), "{said}");
    }
    assert_eq!(song(&dawai, &place), first);
    let kept = fs::read_to_string(dawai.song().join("versions/3/song.jsonl")).unwrap();
    assert!(
        kept.contains("\"bpm\":125") && kept.contains("-20"),
        "{kept}"
    );
    // The person's window hears whose it is, and it's one line in what waits.
    let told = loop {
        let next = window.hear().expect("it's open");
        if next["is"] == "version_opened" {
            break next;
        }
    };
    assert_eq!(
        (&told["version"], &told["made_version"]),
        (&json!(1), &json!(3))
    );
    assert_eq!(told["name"], "First");
    let number = told["change"].as_u64().unwrap();
    assert!(said.contains(&format!("#{number} lands")), "{said}");
    let news = moss.does("look", json!({}));
    let its = format!(
        "{} opened another version of the song, and Version 3 has it",
        fern.name
    );
    assert!(news.contains(&its), "{news}");
    // Its own isn't told once more.
    let news = fern.does("look", json!({}));
    assert!(
        !news.contains("won't happen") && !news.contains("taken out"),
        "{news}"
    );

    // Before that has landed, on to a newer one, and back to what was there at first: nothing new has to be kept.
    let said = fern.does("project", open("2"));
    assert!(
        said.contains("as in version 2, \"Faster\", then."),
        "{said}"
    );
    assert!(
        said.contains("What was there before is version 1:"),
        "{said}"
    );
    assert_eq!(song(&dawai, &place), second);
    plays_to(&mut dawai, 200_000);
    let said = moss.does("project", open("3"));
    assert!(said.contains("as in version 3 then."), "{said}");
    assert!(!dawai.song().join("versions/4").exists());
    assert_eq!(song(&dawai, &place), third);
    let said = moss.does("project", open("3"));
    assert!(
        said.contains("The song is the same as version 3 already"),
        "{said}"
    );
    // Whoever did it takes it back, as any change.
    moss.does("undo", json!({}));
    assert_eq!(song(&dawai, &place), second);
    moss.does("project", open("3"));
    // With only its own waiting edit in between, taking that out is all there is to do, and that's dawai's change.
    plays_to(&mut dawai, 200_000);
    moss.does("edit", tempo(130));
    let said = moss.does("project", open("3"));
    for says in [
        " is in the song now: it's as in version 3. What was there before is version 4: open that to go back. ",
        "1 of your edits that still waited is in version 4 and not in the song. Call",
    ] {
        assert!(said.contains(says), "{said}");
    }

    let said = fern.refused("project", open("9"));
    assert!(said.contains("This song has no version 9."), "{said}");
    let damaged = dawai.song().join("versions/1/song.jsonl");
    fs::write(&damaged, "nothing").unwrap();
    let said = fern.refused("project", open("1"));
    assert!(
        said.contains("its file is damaged. The song is as it was."),
        "{said}"
    );
    let list = fern.does("project", json!({"do": "open version"}));
    let on = "\n3, just now, by you (the song is on it, unchanged)\n2 \"Faster\", ";
    assert!(list.contains(on), "{list}");
    assert!(list.contains("(damaged, can't be opened)"), "{list}");

    dawai.stops("TERM");
    let dawai = opened(&place);
    assert_eq!(song(&dawai, &place), third);
    let moss = Agent::again(&place, &dawai, &moss.name);
    until("look says which one it's on", || {
        let said = moss.does("look", json!({}));
        said.contains(" The song is on 3, unchanged.\n")
    });
}

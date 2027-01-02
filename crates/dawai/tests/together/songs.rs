//! `project`: from one song to another and back, in a real dawai. Every folder is made for the test.
use super::agent::{Agent, listed, person, song};
use super::common::{Dawai, Place};
use super::has;
use super::moved::is_open_alone;
use serde_json::{Value, json};
use std::fs;
use std::os::unix::fs::symlink;
use tools::Example;

const SONGS: [&str; 2] = ["--songs", "songs"];

fn adds(track: &str) -> Value {
    // A track that nothing would come out of is refused.
    json!({"steps": [
        {"add": "track", "name": track},
        {"add": "node", "is": "notes", "to": track, "inside": [{"is": "saw"}]},
    ]})
}

fn opens(name: &str) -> Value {
    json!({"do": "open", "name": name})
}

#[test]
fn an_agent_goes_to_another_song_and_back() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", adds("Lead"));
    let first = song(&dawai, &place);
    assert_eq!(
        fern.does("project", json!({"do": "list"})),
        "Songs:\nFirst song (open)"
    );

    let said = fern.does("project", json!({"do": "new", "name": "Rain"}));
    assert!(
        said.starts_with("\"Rain\" is made, and it's open now."),
        "{said}"
    );
    assert!(
        said.contains("Before it, \"First song\" was open."),
        "{said}"
    );
    let list = fern.does("project", json!({"do": "list"}));
    assert_eq!(list, "Songs:\nFirst song\nRain (open)");
    let rain = song(&dawai, &place);
    assert!(!has(&rain, "Lead") && has(&rain, "Rain"), "{rain}");
    fern.does("look", json!({}));
    fern.does("edit", adds("Drops"));

    // Exactly as it was, and its edits can still be undone.
    fern.does("project", opens("first song"));
    assert_eq!(song(&dawai, &place), first);
    fern.does("look", json!({}));
    fern.does("undo", json!({}));
    assert!(!has(&song(&dawai, &place), "Lead"));
    fern.does("project", opens("Rain"));
    assert!(has(&song(&dawai, &place), "Drops"));

    // It's the one that opens the next time.
    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    assert!(dawai.song().ends_with("Rain.dawai"));
}

#[test]
fn a_copy_has_everything_and_the_original_stays_as_it_is() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("edit", adds("Lead"));
    // The music goes on, so this does too.
    fern.does("cue", json!({"do": [{"play": true}]}));
    let said = fern.does("project", json!({"do": "copy", "name": "Try"}));
    let says = "\"Try\" is open now, with everything that \"First song\" has";
    assert!(said.starts_with(says), "{said}");
    assert!(has(&song(&dawai, &place), "Lead"));
    // It knows the song, and can take back what it did before.
    fern.does("edit", adds("Only here"));
    fern.does("undo", json!({}));
    fern.does("undo", json!({}));
    fern.does("cue", json!({"do": [{"stop": true}]}));
    let here = song(&dawai, &place);
    assert!(!has(&here, "Lead") && !has(&here, "Only here"));
    fern.does("project", opens("First song"));
    let first = song(&dawai, &place);
    assert!(has(&first, "Lead") && !has(&first, "Only here"));
}

#[test]
fn whoever_makes_a_song_can_edit_it_at_once_and_nobody_else_can() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    let project = |act: &str, name: &str| json!({"do": act, "name": name});
    let not_looked = "dawai doesn't know what you've seen of this song. ";

    // It looked when it joined, and a copy is the same song.
    fern.does("project", project("copy", "Try"));
    fern.does("edit", adds("Found"));

    // Nothing is looked at between these.
    fern.does("project", project("new", "Rain"));
    fern.does("edit", adds("Drops"));
    fern.does(
        "edit",
        json!({"steps": [{"set": {"Drops.level": "-9 dB"}}]}),
    );
    fern.does("edit", json!({"steps": [{"set": {"song.tempo": 124}}]}));

    // First it hears that another song is open, and then that it has to look, whatever is wrong with its steps.
    moss.refused("edit", adds("Lost"));
    let wrong = json!({"steps": [{"set": {"Nothing.level": "-9 dB"}}]});
    let said = moss.refused("edit", wrong);
    assert!(said.starts_with(not_looked), "{said}");

    let (mut window, whole) = person(&dawai, &place);
    let all = whole.as_array().expect("a list");
    let is_it = |one: &&Value| {
        let id = one["id"].as_str().unwrap_or_default();
        id.starts_with('t') && one["name"] == "Drops"
    };
    let id = &all.iter().find(is_it).expect("the song has it")["id"];
    let steps = json!([{"set": id, "field": "name", "now": "Beat"}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let last = window.until(ask).pop().expect("an answer");
    assert_eq!(last["is"], "change", "{last}");
    let said = fern.refused("edit", json!({"steps": [{"set": {"Beat.name": "Deep"}}]}));
    let is_told = said.starts_with("Someone else changed this") && said.contains(" the person: ");
    assert!(is_told, "{said}");

    // One it never looked at is no better for having been opened by it, but it still knows its copy.
    moss.does("project", project("new", "Hail"));
    fern.refused("edit", adds("Lost"));
    fern.does("project", project("open", "Try"));
    fern.does("edit", adds("Known"));
    fern.does("project", project("open", "Hail"));
    let said = fern.refused("edit", adds("Lost"));
    assert!(said.starts_with(not_looked), "{said}");
    assert!(!has(&song(&dawai, &place), "Lost"));
}

#[test]
fn every_project_call_in_the_help_works() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    // The page "rack" saves this one.
    fern.does(
        "edit",
        json!({"steps": [{"group": ["bass/duck"], "name": "Growl"}]}),
    );
    let mut tried = 0;
    for page in tools::pages() {
        for example in page.examples() {
            if let Example::Call {
                tool: "project",
                fields,
            } = example
            {
                let mut fields: Value = serde_json::from_str(&fields).unwrap();
                fields.as_object_mut().unwrap().remove("me");
                fern.does("project", fields);
                tried += 1;
            }
        }
    }
    assert!(tried > 1);
}

#[test]
fn others_keep_no_agent_from_another_song_and_are_told() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    let (mut window, _) = person(&dawai, &place);
    let to = |what: &str, name: &str| json!({"do": what, "name": name});

    // Whoever listens is never cut off, whoever started it. But first comes what's wrong with the name.
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    for starts in [false, true] {
        if starts {
            fern.does("cue", json!({"do": [{"play": true}]}));
        }
        let said = fern.refused("project", to("new", "Rain"));
        assert!(said.contains("This song is playing"), "{said}");
        assert!(!place.at("songs/Rain.dawai").exists());
        let said = fern.refused("project", opens("Nowhere"));
        assert!(said.contains("no song called \"Nowhere\""), "{said}");
        let said = fern.refused("project", to("new", "first SONG"));
        assert!(said.contains("already a song called"), "{said}");
        fern.does("cue", json!({"do": [{"stop": true}], "when": "now"}));
    }

    // Nobody is asked, and `anyway`, which some still send, does nothing.
    let said = fern.does("project", to("new", "Rain"));
    assert!(said.contains("It isn't playing."), "{said}");
    assert!(said.contains("told in their next reply"), "{said}");
    while window.hear().is_some() {}
    let said = moss.refused("edit", adds("Lost"));
    let told = format!("{} has opened another song, \"Rain\"", fern.name);
    assert!(said.contains(&told), "{said}");
    assert!(!has(&song(&dawai, &place), "Lost"));
    moss.does("look", json!({}));
    moss.does("edit", adds("Found"));
    assert!(has(&song(&dawai, &place), "Found"));
    let (mut window, whole) = super::opens(&dawai, &place);
    for old in [true, false] {
        let name = format!("Old {old}");
        fern.does("project", json!({"do": "new", "name": name, "anyway": old}));
        fern.does(
            "project",
            json!({"do": "open", "name": "Rain", "anyway": old}),
        );
    }
    while window.hear().is_some() {}
    let how = dawai.does(r#"{"do":"how are you"}"#);
    assert_eq!(how["notes"], json!([]));

    // `copy` takes everybody along, and every window hears who did it, after the new name and number.
    let (mut window, _) = super::opens(&dawai, &place);
    fern.does("project", to("copy", "Dusk"));
    let mut heard = vec![];
    while heard
        .last()
        .is_none_or(|one: &Value| one["is"] != "saved_as")
    {
        heard.push(window.hear().expect("it stays connected"));
    }
    let before = json!({"song": whole["song_number"], "name": "Rain"});
    let people = whole["people"].as_array().unwrap();
    let who = people.iter().find(|one| one["name"] == *fern.name).unwrap();
    assert_eq!(
        heard.pop().unwrap(),
        json!({"is": "saved_as", "by": who["id"], "name": "Dusk", "before": before})
    );
    assert!(heard.iter().any(|one| one["is"] == "song_number"));
    let renamed = |one: &Value| one["is"] == "change" && one.to_string().contains("Dusk");
    assert!(heard.iter().any(renamed), "{heard:?}");
    // One that comes later isn't told what's long past.
    let (mut later, _) = super::opens(&dawai, &place);
    let ask = later.asks(json!({"is": "play"}));
    let all = later.until(ask);
    assert!(all.iter().all(|one| one["is"] != "saved_as"), "{all:?}");
}

#[test]
fn private_tries_wait_with_their_song_and_come_back() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Rain"}));
    is_open_alone(&place, "songs/Rain.dawai");
    // As the song is now, for later.
    let first = place.at("songs/First song.dawai");
    let older = place.at("older");
    fs::create_dir(&older).unwrap();
    for file in fs::read_dir(&first).unwrap() {
        let file = file.unwrap();
        if file.file_type().unwrap().is_file() {
            fs::copy(file.path(), older.join(file.file_name())).unwrap();
        }
    }
    let goes_back = || {
        fern.does("project", opens("First song"));
        for agent in [&fern, &moss] {
            agent.told("look", json!({}));
        }
    };
    goes_back();
    // Both have one of the same name, and they stay apart. One makes a track, which takes ids.
    fern.does("edit", adds("Lead"));
    let softer = |db: &str| json!({"steps": [{"set": {"bass.level": db}}], "try": "dark"});
    fern.does("edit", softer("-20 dB"));
    let mut glow = adds("Glow");
    let clip = json!({"add": "clip", "to": "Glow", "name": "Long", "at": "1|1", "loop": "1 bar", "for": "8 bars", "notes": "1|1 C3 4"});
    glow["steps"].as_array_mut().unwrap().push(clip);
    glow["try"] = "dark".into();
    moss.does("edit", glow);

    fern.does("project", opens("Rain"));
    let said = moss.refused("edit", json!({"apply": "dark"}));
    assert!(said.contains("your private tries wait there"), "{said}");
    for agent in [&fern, &moss] {
        agent.does("look", json!({}));
        let said = agent.refused("edit", json!({"apply": "dark"}));
        assert!(said.contains("You have no try called"), "{said}");
    }
    fern.does("edit", adds("Drops"));
    goes_back();
    assert!(!has(&song(&dawai, &place), "Glow"));
    fern.does("edit", adds("Bells"));
    let said = moss.does("look", json!({}));
    assert!(said.contains("\"dark\" (1 edit)"), "{said}");
    moss.does("edit", json!({"apply": "dark"}));
    let now = song(&dawai, &place);
    assert!(has(&now, "Glow") && has(&now, "Bells"), "{now}");

    // Somebody puts an older copy of the song in its place. What was tried on a later one doesn't go on that.
    fern.does("project", opens("Rain"));
    is_open_alone(&place, "songs/Rain.dawai");
    fs::rename(&first, place.at("newer")).unwrap();
    fs::rename(&older, &first).unwrap();
    fern.does("project", opens("First song"));
    let said = fern.does("look", json!({}));
    assert!(
        said.contains("Your private try \"dark\" is gone: an older copy of this song"),
        "{said}"
    );
    let said = fern.does("look", json!({}));
    assert!(!said.contains("dark"), "{said}");
    fern.refused("edit", json!({"apply": "dark"}));
    assert!(!has(&song(&dawai, &place), "Lead"));
}

#[test]
fn who_missed_two_songs_hears_where_its_own_edits_are() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    moss.does("edit", adds("Lead"));
    let new = |name: &str| json!({"do": "new", "name": name});
    fern.does("project", new("Rain"));
    fern.does("project", new("Snow"));
    let said = moss.refused("edit", adds("Lost"));
    assert!(said.contains("another song, \"Snow\""), "{said}");
    assert!(said.contains("are all in \"First song\""), "{said}");
    // Moss has done nothing in Snow yet, and Fern nothing since it opened that. Both still hear of the next one.
    moss.does("project", new("Hail"));
    fern.does("project", json!({"do": "open", "name": "Rain"}));
    let said = moss.refused("edit", adds("Lost"));
    assert!(said.contains("are all in \"Hail\""), "{said}");
    moss.does("project", new("Mist"));
    let said = fern.refused("edit", adds("Lost"));
    assert!(said.contains("are all in \"Rain\""), "{said}");
    assert!(!has(&song(&dawai, &place), "Lost"));
}

#[test]
fn agents_stay_listed_when_another_song_opens() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    let all = ["You", &fern.name, &moss.name];
    assert_eq!(listed(&dawai, &place), all);
    // Through two songs, too. Neither has done anything in them.
    for name in ["Rain", "Snow"] {
        let new = json!({"do": "new", "name": name});
        fern.does("project", new);
        assert_eq!(listed(&dawai, &place), all, "in {name}");
    }
    let saved = || fs::read_to_string(place.at("songs/Snow.dawai/people.json")).unwrap_or_default();
    assert!(!saved().contains(&moss.name), "{}", saved());
    moss.does("look", json!({}));
    moss.does("edit", adds("Lead"));
    super::until("it's saved with the song", || saved().contains(&moss.name));
    // Once each, and those who worked on the song come first.
    let mut now = listed(&dawai, &place);
    now.sort();
    let mut all = all.map(String::from);
    all.sort();
    assert_eq!(now, all);
}

/// Nothing is left behind, and nothing outside the songs folder can be reached.
#[test]
fn a_name_thats_taken_or_goes_elsewhere_is_refused() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let before = song(&dawai, &place);
    for name in [
        "",
        " ",
        "../Rain",
        "a/b",
        "a:b",
        ".Rain",
        "Rain.",
        "Ra\nin",
        "first SONG",
    ] {
        for what in ["new", "copy"] {
            fern.refused("project", json!({"do": what, "name": name}));
        }
    }
    fs::write(place.at("songs/Notes.dawai"), "mine").unwrap();
    for wrong in [
        json!({"do": "new", "name": "Notes"}),
        json!({"do": "new"}),
        opens("Notes"),
        opens("../data"),
        opens("First song"),
    ] {
        fern.refused("project", wrong);
    }
    // A link that leads to where nothing is yet.
    symlink(place.at("elsewhere"), place.at("songs/Rain.dawai")).unwrap();
    for what in ["new", "copy"] {
        fern.refused("project", json!({"do": what, "name": "Rain"}));
    }
    assert!(!place.at("elsewhere").exists());
    fs::remove_file(place.at("songs/Rain.dawai")).unwrap();
    assert_eq!(fs::read(place.at("songs/Notes.dawai")).unwrap(), b"mine");
    assert_eq!(fs::read_dir(place.at("songs")).unwrap().count(), 2);
    assert_eq!(song(&dawai, &place), before);
}

#[test]
fn a_song_that_cant_be_saved_stays_open() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Rain"}));
    fern.does("project", opens("First song"));
    fern.does("look", json!({}));
    // Its history is taken away, so nothing more can go in it.
    let history = place.at("songs/First song.dawai/history.jsonl");
    let aside = place.at("aside");
    fs::rename(&history, &aside).unwrap();
    fern.does("edit", adds("Lead"));
    let said = fern.refused("project", opens("Rain"));
    assert!(
        said.contains("can't be saved now, so it stays open"),
        "{said}"
    );
    assert!(has(&song(&dawai, &place), "Lead"));
    // Once that's put right it goes on, with nothing lost.
    fs::rename(&aside, &history).unwrap();
    fern.does("edit", adds("Bells"));
    // The edit is in the file a little before the disk says that it's safe there. Until then dawai says no.
    super::until("it's saved again", || {
        let how = dawai.does(r#"{"do":"how are you"}"#);
        (&how["saved"], &how["saving"]) == (&json!(true), &json!("yes"))
    });
    assert!(fs::read_to_string(&history).unwrap().contains("Bells"));
    fern.does("project", opens("Rain"));
    fern.does("project", opens("First song"));
    let first = song(&dawai, &place);
    assert!(has(&first, "Lead") && has(&first, "Bells"));
}

/// One that's given by itself isn't in a folder of songs, so there's nowhere to make another.
/// Its folder is Mine, and nobody has given the song a name yet.
#[test]
fn with_only_one_song_nothing_is_made() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &["--song", "Mine.dawai"]);
    let fern = Agent::joins(&place, &dawai);
    let list = fern.does("project", json!({"do": "list"}));
    assert!(
        list.lines().any(|line| line.ends_with("/Untitled (open)")),
        "{list}"
    );
    fern.refused("project", json!({"do": "new", "name": "Rain"}));
}

#[test]
fn a_person_saves_the_song_that_plays_under_another_name_with_what_waits_to_land() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    fern.does("project", json!({"do": "new", "name": "Rain"}));
    let rain = || fs::read(place.at("songs/Rain.dawai/song.jsonl")).unwrap();
    fern.does("project", opens("First song"));
    let rains = rain();
    fern.does("look", json!({}));
    // All of a song but its name.
    let all_of_it = |mut song: Value| {
        let all = song.as_array_mut().expect("records");
        all.retain(|one| one["kind"] != "song");
        song
    };
    let before = all_of_it(song(&dawai, &place));
    let (mut window, _) = person(&dawai, &place);
    let ask = window.asks(json!({"is": "play"}));
    window.until(ask);
    let edit = json!({"steps": [{"set": {"drums.level": -9}}], "when": "bar 9"});
    let said = fern.does("edit", edit);
    assert!(said.contains("bar 9"), "it waits: {said}");
    let waiting = all_of_it(song(&dawai, &place));
    assert_ne!(waiting, before);

    // A name that's taken, however it's written, changes nothing there.
    let ask = window.asks(json!({"is": "save_as", "name": "rain"}));
    let no = window.until(ask).pop().unwrap();
    assert_eq!(
        (&no["is"], &no["field"]),
        (&json!("refused"), &json!("name")),
        "{no}"
    );
    assert_eq!(rain(), rains);

    let ask = window.asks(json!({"is": "save_as", "name": "Try"}));
    let said = window.until(ask).pop().unwrap();
    assert_eq!(said["is"], "answer", "{said}");
    let copy = song(&dawai, &place);
    assert!(has(&copy, "Try"), "{copy}");
    assert_eq!(all_of_it(copy), waiting);
    is_open_alone(&place, "songs/Try.dawai");
    window.asks(json!({"is": "open_song", "name": "First song"}));
    while window.hear().is_some() {}
    let first = song(&dawai, &place);
    assert!(has(&first, "First song"), "{first}");
    assert_eq!(all_of_it(first), waiting);
    assert_eq!(rain(), rains);
}

//! A sound file in an agent's private try, in a real dawai: nobody else gets any of it until it's applied, and then it sounds the same.
use super::agent::{Agent, opens, song};
use super::common::{Dawai, Place, until};
use super::files::break_wav;
use super::has;
use super::moved::is_open_alone;
use super::window::Window;
use serde_json::{Value, json};
use std::fs;

const SONGS: [&str; 2] = ["--songs", "songs"];

fn kept(dawai: &Dawai) -> usize {
    let all = fs::read_dir(dawai.song().join("samples"));
    all.map_or(0, |all| all.count())
}

/// The numbers of the track, as `hear` gives them.
fn numbers(agent: &Agent, tried: bool) -> Vec<String> {
    let mut ask = json!({"what": ["chops"], "bars": "1"});
    if tried {
        ask["try"] = "cut up".into();
    }
    let said = agent.does("hear", ask);
    assert!(!said.contains("is still loading"), "{said}");
    let lines = said.lines().filter(|line| line.contains("LUFS"));
    let lines: Vec<String> = lines.map(String::from).collect();
    assert!(!lines.is_empty(), "{said}");
    lines
}

/// Brings in a break, cut at its hits and played, in the try "cut up".
fn tries(agent: &Agent, place: &Place) {
    fs::create_dir(place.at("Music")).unwrap();
    fs::write(place.at("Music/break_120bpm.wav"), break_wav()).unwrap();
    let said = agent.does("edit", json!({"try": "cut up", "steps": [
        {"add": "sample", "file": "~/Music/break_120bpm.wav", "name": "Break"},
        {"set": {"break.slices": "hits"}},
        {"add": "track", "name": "Chops"},
        {"add": "node", "is": "notes", "name": "Kit", "to": "chops", "inside": [
            {"is": "sampler", "set": {"samples": [{"slices": "break", "from": "C2"}]}}
        ]},
        {"add": "clip", "to": "chops", "name": "Cut", "at": "1|1", "for": "1 bar", "notes": "1|1 C2 1\n1|3 C#2 1"}
    ]}));
    assert!(said.contains("a sample: 2 s, 4 beats long"), "{said}");
}

/// The song is closed meanwhile, so the sound has gone. The edit that needs it is named, and nothing of it gets into the song.
#[test]
fn back_in_the_song_an_edit_whose_sound_has_gone_is_left_out_and_named() {
    let place = Place::new();
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let first = dawai.song().join("samples");
    let names = || fs::read_dir(&first).map_or(0, |all| all.count());
    let before = song(&dawai, &place);
    let sets = |what: Value| json!({"try": "cut up", "steps": [{"set": what}]});
    fern.does("edit", sets(json!({"song.tempo": 97})));
    tries(&fern, &place);
    fern.does("edit", sets(json!({"chops.level": "-6 dB"})));
    assert_eq!(names(), 1);

    fern.does("project", json!({"do": "new", "name": "Rain"}));
    until("its sound has gone", || names() == 0);
    fern.does("project", json!({"do": "open", "name": "First song"}));
    fern.does("look", json!({}));
    for said in [
        fern.does("look", json!({"try": "cut up"})),
        fern.refused("edit", json!({"apply": "cut up"})),
    ] {
        let why = "the sound that came in with it went when another song was opened, so bring it in again";
        assert!(
            said.contains("Edit 2 of \"cut up\"") && said.contains(why),
            "{said}"
        );
        assert!(
            said.contains("it needs something that edit 2 makes"),
            "{said}"
        );
        assert!(!said.contains("Edit 1 of"), "{said}");
    }
    assert!(song(&dawai, &place) == before);
    // "Save as" brings the try along, and tells nobody of a sound that isn't missing in the song.
    is_open_alone(&place, "songs/First song.dawai");
    let (mut window, _) = opens(&dawai, &place);
    let saved = asks(&mut window, json!({"is": "save_as", "name": "Dusk"}));
    assert_eq!(saved.get("left_out"), None, "{saved}");
    for _ in 0..2 {
        fern.does("undo", json!({"try": "cut up"}));
    }
    fern.does("edit", json!({"apply": "cut up"}));
    assert!(!has(&song(&dawai, &place), "Chops"));
}

fn asks(window: &mut Window, what: Value) -> Value {
    let ask = window.asks(what);
    let said = window.until(ask).pop().unwrap();
    assert_ne!(said["is"], "refused", "{said}");
    said
}

#[test]
fn a_file_in_a_try_is_heard_by_its_agent_alone_until_its_applied() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let (fern, moss) = (Agent::joins(&place, &dawai), Agent::joins(&place, &dawai));
    let whole = opens(&dawai, &place).1;
    tries(&fern, &place);
    let tried = numbers(&fern, true);
    assert_eq!(kept(&dawai), 1);

    // A window and another agent have nothing of it.
    let now = opens(&dawai, &place).1;
    for what in ["song", "not_loaded"] {
        assert_eq!(now[what], whole[what]);
    }
    assert_eq!(
        dawai.does(r#"{"do":"how are you"}"#)["recordings"],
        json!([])
    );
    for said in [
        moss.does("look", json!({})),
        moss.refused("hear", json!({"try": "cut up"})),
        moss.does("find", json!({"for": ["break"]})),
    ] {
        assert!(
            !said.contains("break_120bpm") && !said.contains("Chops"),
            "{said}"
        );
    }

    fern.does("edit", json!({"apply": "cut up"}));
    let applied = song(&dawai, &place);
    assert!(has(&applied, "Break") && has(&applied, "Chops"));
    assert_eq!(numbers(&fern, false), tried);
    assert_eq!(numbers(&moss, false), tried);

    dawai.stops("TERM");
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    assert!(song(&dawai, &place) == applied);
    let fern = Agent::again(&place, &dawai, &fern.name);
    fern.does("look", json!({}));
    until("the recording is there", || {
        let said = fern.does("hear", json!({"what": ["chops"], "bars": "1"}));
        !said.contains("is still loading")
    });
    assert_eq!(numbers(&fern, false), tried);
}

/// The person opens an older version, and saves the song under another name. The try goes on through both.
#[test]
fn a_try_keeps_its_sound_when_the_song_goes_on_as_another() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &SONGS);
    let fern = Agent::joins(&place, &dawai);
    let (mut window, _) = opens(&dawai, &place);
    window.hears_versions = true;
    asks(&mut window, json!({"is": "new_version", "name": "First"}));
    fern.does("edit", json!({"steps": [{"set": {"song.tempo": 91}}]}));
    tries(&fern, &place);
    asks(&mut window, json!({"is": "open_version", "version": 1}));
    assert_eq!(kept(&dawai), 1);
    let tried = numbers(&fern, true);

    let before = dawai.song();
    asks(&mut window, json!({"is": "save_as", "name": "Dusk"}));
    assert_eq!(numbers(&fern, true), tried);
    let new = place.at("songs/Dusk.dawai/samples");
    let count = || fs::read_dir(&new).map_or(0, |all| all.count());
    assert_eq!(count(), 1);
    assert!(before.is_dir());
    fern.does("edit", json!({"apply": "cut up"}));
    assert_eq!(numbers(&fern, false), tried);
    dawai.stops("TERM");
    assert_eq!(count(), 1);

    // Only the new one has it. Quitting takes along what no song has.
    let dawai = Dawai::keeps(&place, "data", &SONGS);
    assert!(has(&song(&dawai, &place), "Break"));
    assert_eq!(
        fs::canonicalize(dawai.song()).unwrap(),
        fs::canonicalize(place.at("songs/Dusk.dawai")).unwrap()
    );
}

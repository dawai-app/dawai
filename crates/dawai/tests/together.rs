//! Several agents and a person work on one song, each connected to a real dawai as they would be. The jobs that go all
//! the way through are here, in one test program, because each program takes long to link.

mod common;

use common::{Dawai, Place, until};
use nodes as _; // so that this test program has them too
use serde_json::{Value, json};

#[path = "together/about.rs"]
mod about;
#[path = "common/agent.rs"]
mod agent;
#[path = "together/albums.rs"]
mod albums;
#[path = "together/anywhere.rs"]
mod anywhere;
#[path = "together/back_again.rs"]
mod back_again;
#[path = "together/became.rs"]
mod became;
#[path = "together/chosen.rs"]
mod chosen;
#[path = "together/drags.rs"]
mod drags;
#[path = "together/exports.rs"]
mod exports;
#[path = "together/files.rs"]
mod files;
#[path = "together/folders.rs"]
mod folders;
#[path = "together/inside.rs"]
mod inside;
#[path = "together/instrument.rs"]
mod instrument;
#[path = "together/jam.rs"]
mod jam;
#[path = "together/listens.rs"]
mod listens;
#[path = "together/makes_samples.rs"]
mod makes_samples;
#[path = "together/moved.rs"]
mod moved;
#[path = "together/people.rs"]
mod people;
#[path = "together/picks.rs"]
mod picks;
#[path = "together/players.rs"]
mod players;
#[path = "together/ramp.rs"]
mod ramp;
#[path = "together/renames.rs"]
mod renames;
#[path = "together/restart.rs"]
mod restart;
#[path = "together/rewrites.rs"]
mod rewrites;
#[path = "together/save_as.rs"]
mod save_as;
#[path = "together/songs.rs"]
mod songs;
#[path = "together/still_heard.rs"]
mod still_heard;
#[path = "together/swapped.rs"]
mod swapped;
#[path = "together/tried.rs"]
mod tried;
#[path = "together/versions.rs"]
mod versions;
#[path = "../../link/tests/common/window.rs"]
mod window;
use agent::{Agent, number, opens, person, song};
use window::Window;

fn level(db: &str) -> Value {
    json!({"steps": [{"set": {"bass.level": db}}]})
}

fn has(song: &Value, name: &str) -> bool {
    let all = song.as_array().expect("records");
    all.iter().any(|record| record["name"] == name)
}

#[test]
fn two_agents_each_take_back_their_own() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let marlow = Agent::joins(&place, &dawai);
    assert_ne!(juniper.name, marlow.name);
    let new = song(&dawai, &place);

    juniper.does("edit", level("-9 dB"));
    let softer = song(&dawai, &place);
    assert_ne!(softer, new);
    marlow.does(
        "edit",
        json!({"steps": [
            {"add": "track", "name": "Lead"},
            {"add": "node", "is": "notes", "name": "Voice", "to": "lead", "inside": [{"is": "saw"}]},
            {"add": "clip", "to": "lead", "name": "Hook", "at": "1|1", "loop": "1 bar", "for": "2 bars", "notes": "1|1 C4 1"}
        ]}),
    );
    let both = song(&dawai, &place);
    assert!(has(&both, "Lead") && has(&both, "Hook"));
    assert!(
        juniper
            .does("look", json!({"at": ["bass.level"]}))
            .contains("-9 dB")
    );

    // The older one is undone, and the newer one stays.
    juniper.does("undo", json!({}));
    let only_marlows = song(&dawai, &place);
    assert!(has(&only_marlows, "Lead") && has(&only_marlows, "Hook"));
    assert_ne!(only_marlows, both);
    let bass = marlow.does("look", json!({"at": ["bass.level"]}));
    assert!(!bass.contains("-9 dB"), "{bass}");
    marlow.does("undo", json!({}));
    assert!(song(&dawai, &place) == new, "something stayed behind");
}

#[test]
fn an_agent_cant_undo_past_the_person_until_they_do() {
    let place = Place::new();
    let dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let new = song(&dawai, &place);
    juniper.does("edit", level("-9 dB"));
    let (mut window, softer) = person(&dawai, &place);

    // The person takes hold of the same knob: the one record that isn't as it was.
    let changed = |one: &&Value| !new.as_array().expect("records").contains(one);
    let all = softer.as_array().expect("records");
    let node = &all.iter().find(changed).expect("it changed")["id"];
    let steps = json!([{"set": node, "field": "set.level", "now": -3}]);
    let ask = window.asks(json!({"is": "edit", "steps": steps}));
    let answer = window.until(ask).pop().expect("an answer");
    let theirs = answer["change"]["edit"].clone();
    assert!(theirs.is_number(), "{answer}");

    let why = juniper.refused("undo", json!({}));
    assert!(why.contains(&format!("#{theirs} the person: ")), "{why}");
    let ask = window.asks(json!({"is": "undo", "number": theirs}));
    window.until(ask);
    assert!(
        song(&dawai, &place) == softer,
        "the person's undo left something"
    );
    juniper.does("undo", json!({}));
    assert!(song(&dawai, &place) == new, "something stayed behind");
}

#[test]
fn an_edit_while_it_plays_lands_on_the_next_bar() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    dawai.does(r#"{"do":"play"}"#);
    let mut goes_on = |samples: u32| {
        let line = json!({"do": "go on", "samples": samples});
        dawai.does(&line.to_string())["landed"].clone()
    };
    goes_on(1_000);
    let edit = number(&juniper.does("edit", level("-9 dB")));
    // Song 1 has 91 beats a minute, so its second bar begins after 126,593 samples.
    assert_eq!(goes_on(125_000), json!([]));
    assert_eq!(goes_on(1_000), json!([edit]));
}

/// Loudness and peak of everything heard together, from what `hear` says.
fn how_loud(agent: &Agent, tracks: &[&str], bars: &str) -> [f64; 2] {
    let said = agent.does("hear", json!({"what": tracks, "bars": bars}));
    let mut lines = said.lines();
    let line = lines.find(|line| line.starts_with("Together"));
    let line = line.unwrap_or_else(|| panic!("{said}"));
    println!("{tracks:?} in {bars}: {line}");
    ["loudness ", "peak "].map(|word| {
        let (_, rest) = line.split_once(word).unwrap_or_else(|| panic!("{said}"));
        let number = rest.split(' ').next().expect("a number").parse();
        number.unwrap_or_else(|_| panic!("{line}"))
    })
}

/// Until every recording of the song is loaded, and how many there are.
fn loaded(dawai: &mut Dawai) -> usize {
    let mut many = 0;
    until("the recordings are loaded", || {
        let how = dawai.does(r#"{"do":"how are you"}"#);
        let all = how["recordings"].as_array().expect("a list").clone();
        many = all.len();
        all.iter().all(|one| one["is"] == "loaded")
    });
    many
}

/// What the owner asked for (#391): a slice of the tune, chopped and mixed with a kick. It's the same after dawai was
/// closed and opened again, and the recording is as loud as what it was made from.
#[test]
#[ignore = "takes seconds: checks/full/tests-in-full runs it"]
fn an_agent_records_the_tune_chops_it_and_plays_it_with_a_kick_in_full() {
    let place = Place::new();
    let songs = ["--songs", "songs", "--first-song"];
    let mut dawai = Dawai::keeps(&place, "data", &songs);
    let song_folder = dawai.song();
    let juniper = Agent::joins(&place, &dawai);
    let edit = |steps: Value| {
        let said = juniper.does("edit", json!({"steps": steps}));
        println!("{said}\n");
        said
    };
    let said = edit(json!([
        {"add": "sample", "name": "Chop", "render": ["bass", "chord"], "bars": "17-18"},
        {"add": "track", "name": "Slab"},
        {"add": "node", "is": "notes", "name": "Whole", "to": "slab",
         "inside": [{"is": "sampler", "set": {"samples": [{"sample": "chop"}]}}]},
        {"add": "clip", "to": "slab", "name": "All of it", "at": "65|1", "for": "2 bars", "notes": "1|1 C4 8 v127"}
    ]));
    let line = "\nRecorded Chop: bars 17-18 of Bass and Chord, 8 beats long";
    assert!(said.contains(line), "{said}");
    let was = how_loud(&juniper, &["bass", "chord"], "17-18");
    let is = how_loud(&juniper, &["slab"], "65-66");
    for (was, is) in was.into_iter().zip(is) {
        assert!((was - is).abs() < 0.3, "it was {was}, and is {is}");
    }

    let said = edit(json!([
        {"set": {"chop.slices": "8 equal"}},
        {"add": "track", "name": "Boom"},
        {"add": "node", "is": "notes", "name": "Drum", "to": "boom", "set": {"until": "The end"}, "inside": [{"is": "kick"}]},
        {"add": "clip", "to": "boom", "name": "Four", "at": "67|1", "loop": "1 bar", "for": "2 bars",
         "notes": "1|1 C2 1\n1|2 C2 1\n1|3 C2 1\n1|4 C2 1"},
        {"add": "track", "name": "Chops"},
        {"add": "node", "is": "notes", "name": "Cuts", "to": "chops", "inside": [{"is": "sampler", "set": {"samples": [
            {"sample": "chop/1", "lowest": "C2", "highest": "C2", "follow": "off"},
            {"sample": "chop/4", "lowest": "D2", "highest": "D2", "follow": "off"},
            {"sample": "chop/7", "lowest": "E2", "highest": "E2", "follow": "off"}]}}]},
        {"add": "clip", "to": "chops", "name": "Cut up", "at": "67|1", "loop": "1 bar", "for": "2 bars",
         "notes": "1|1.5 D2 .5\n1|2 C2 1\n1|3.5 E2 .5\n1|4 D2 1"}
    ]));
    assert!(said.contains("Chop has 8 slices, 1 beat each"), "{said}");
    for track in ["boom", "chops"] {
        let [loudness, _] = how_loud(&juniper, &[track], "67-68");
        assert!(loudness > -40.0, "{track} is heard: {loudness}");
    }

    // Only the bars where the recording plays, whole and in slices.
    let sounds = |agent: &Agent| {
        let what = ["slab", "boom", "chops"];
        let said = agent.does("hear", json!({"what": what, "bars": "65-68"}));
        let lines = said.lines().filter(|line| line.contains("loudness "));
        let lines: Vec<String> = lines.map(String::from).collect();
        println!("{}\n", lines.join("\n"));
        assert_eq!(
            lines.len(),
            1 + what.len(),
            "each, and all together: {said}"
        );
        lines
    };
    assert_eq!(loaded(&mut dawai), 1);
    let before = sounds(&juniper);
    dawai.stops("TERM");
    drop(dawai);
    let samples = std::fs::read_dir(song_folder.join("samples")).expect("they're there");
    assert_eq!(samples.count(), 1, "the recording, and nothing else");

    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    assert_eq!(dawai.song(), song_folder);
    assert_eq!(loaded(&mut dawai), 1);
    let after = sounds(&Agent::joins(&place, &dawai));
    assert_eq!(
        before, after,
        "it doesn't sound the same after opening it again"
    );
}

/// It only plays, and never edits, so nothing in the song is by it. The window still has to know who that is.
#[test]
fn a_window_is_told_whose_ramp_moves_a_setting() {
    let place = Place::new();
    let mut dawai = Dawai::stepped(&place, "data", 1);
    let juniper = Agent::joins(&place, &dawai);
    let secret = common::window_secret(&place.at("data"));
    let mut window = Window::at(dawai.window, None).expect("it's let in");
    let (hello, _) = window.greet(&secret, None);
    let mut places = Window::at(dawai.window, None).expect("it's let in");
    let name = &hello["window"];
    places.say(&json!({"is": "hello", "version": 1, "secret": secret, "window": name}));
    let ask = window.asks(json!({"is": "play"}));
    window.plays(ask);
    let ramp = json!({"ramp": "bass.level", "to": "-20 dB", "over": "2 bars"});
    juniper.does("cue", json!({"do": [ramp]}));

    let mut hears = |on: bool| {
        let samples = 24_000;
        (0..100).find_map(|_| {
            dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
            let told = places.hears("place");
            let nodes = told["movers"].as_object().expect("a list");
            let mut all = nodes.values().filter_map(|node| node.get("level"));
            all.find(|by| by["does"] == "ramp" && by["on"] == on)
                .cloned()
        })
    };
    let on = hears(true).expect("it's on its way");
    assert_eq!(on["to"], -20.0);
    assert!(on["ends"].as_f64() > Some(0.0), "{on}");
    let left = hears(false).expect("it arrives");
    let (_, whole) = opens(&dawai, &place);
    let people = whole["people"].as_array().expect("a list");
    let who = people.iter().find(|one| one["name"] == *juniper.name);
    let who = &who.expect("it's there")["id"];
    assert_eq!((&on["by"], &left["by"]), (who, who));
}

//! A player on the whole song that gives every track other notes on each loop, and one undo that takes it away (#47).
use super::agent::{Agent, number, song};
use super::common::{Dawai, Place};
use serde_json::{Value, json};

/// At 400 beats a minute and 48,000 samples a second.
const BAR: u32 = 28_800;

/// Each loop is a semitone higher than the one before.
const HIGHER: &str = "const higher = (tracks, n) => Object.fromEntries(Object.entries(tracks)\
    .map(([name, notes]) => [name, notes.map(x => ({...x, pitch: x.pitch + n}))]));\n";

fn goes_on(dawai: &mut Dawai, samples: u32) {
    dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
}

fn look(agent: &Agent, at: &str) -> String {
    agent.does("look", json!({"at": [at]}))
}

fn says(said: &str, so: &str) {
    assert!(said.contains(so), "{so:?} isn't in:\n{said}");
}

/// The line of a look at a player that says what a track gets.
fn gets<'a>(said: &'a str, track: &str) -> &'a str {
    let begins = format!("{track} gets ");
    let line = said.lines().find(|line| line.starts_with(&begins));
    line.unwrap_or_else(|| panic!("nothing for {track}:\n{said}"))
}

/// Two tracks with a written note each, for 32 bars, playing.
fn a_song(place: &Place) -> (Dawai, Agent) {
    let dawai = Dawai::keeps(place, "data", &["--songs", "songs"]);
    let juniper = Agent::joins(place, &dawai);
    let track = |name: &str, clip: &str, note: &str| {
        [
            json!({"add": "track", "name": name}),
            json!({"add": "node", "is": "notes", "name": format!("{name} voice"), "to": name,
                "inside": [{"is": "saw"}, {"is": "filter", "set": {"cutoff": "400 Hz"}}]}),
            json!({"add": "clip", "to": name, "name": clip, "at": "1|1", "loop": "1 bar", "for": "32 bars",
                "notes": note}),
        ]
    };
    let mut steps = vec![json!({"set": {"song.tempo": 400}})];
    steps.extend(track("Low", "Floor", "1|1 C2 1"));
    steps.extend(track("Top", "Call", "1|2 E4 1"));
    juniper.does("edit", json!({"steps": steps}));
    (dawai, juniper)
}

/// The records of the clips, as a window has them.
fn clips(dawai: &Dawai, place: &Place) -> Vec<Value> {
    let all = song(dawai, place);
    let all = all.as_array().expect("records").iter();
    let is_clip = |one: &&Value| one["name"] == "Floor" || one["name"] == "Call";
    let clips: Vec<Value> = all.filter(is_clip).cloned().collect();
    assert_eq!(clips.len(), 2);
    clips
}

fn adds(juniper: &Agent, code: &str) -> u64 {
    let player = json!({"add": "player", "name": "restless", "to": "song", "code": code});
    number(&juniper.does("edit", json!({"steps": [player]})))
}

fn cue(agent: &Agent, act: Value) -> String {
    agent.does("cue", json!({"do": [act]}))
}

#[test]
fn each_loop_has_other_notes_and_one_undo_brings_the_written_ones_back() {
    let place = Place::new();
    let (mut dawai, juniper) = a_song(&place);
    let written = clips(&dawai, &place);
    let code = format!("{HIGHER}function loop({{n, tracks}}) {{ return higher(tracks, n) }}");
    let added = adds(&juniper, &code);
    cue(&juniper, json!({"start": "restless"}));
    cue(&juniper, json!({"play": true}));
    goes_on(&mut dawai, BAR);
    let first = look(&juniper, "restless");
    says(&first, "in loop 1, at bar 1");
    says(gets(&first, "Low"), "C#2");
    says(gets(&first, "Top"), "F4");
    goes_on(&mut dawai, 4 * BAR);
    let second = look(&juniper, "restless");
    says(&second, "in loop 2, at bar 5");
    says(gets(&second, "Low"), "D2");
    says(gets(&second, "Top"), "F#4");
    assert!(clips(&dawai, &place) == written, "a clip changed");

    juniper.does("undo", json!({"change": added}));
    goes_on(&mut dawai, 6 * BAR);
    assert!(clips(&dawai, &place) == written, "a clip changed");
    juniper.refused("look", json!({"at": ["restless"]}));
    // What was heard since, written down: the notes as the clips have them.
    juniper.does(
        "edit",
        json!({"steps": [{"keep": "last 4 bars", "at": "41|1"}]}),
    );
    let kept = juniper.does("look", json!({"at": ["low@41", "top@41"]}));
    says(&kept, "1|1 C2 1 v");
    says(&kept, "1|2 E4 1 v");
}

#[test]
fn a_setting_it_moved_stays_after_the_undo_until_its_automation_is_back_on() {
    let place = Place::new();
    let (mut dawai, juniper) = a_song(&place);
    let curve =
        json!({"curve": "low/filter.cutoff", "bars": "1-32", "are": "1|1 500 Hz\n33|1 500 Hz"});
    juniper.does("edit", json!({"steps": [curve]}));
    let code = format!(
        "{HIGHER}function loop({{n, tracks}}) {{ return {{...higher(tracks, n), set: {{'low/filter.cutoff': 2000}}}} }}"
    );
    let added = adds(&juniper, &code);
    cue(&juniper, json!({"start": "restless"}));
    cue(&juniper, json!({"play": true}));
    goes_on(&mut dawai, BAR);
    says(
        &look(&juniper, "low/filter.cutoff"),
        "Low/Filter.cutoff is 2 kHz now",
    );

    juniper.does("undo", json!({"change": added}));
    goes_on(&mut dawai, 5 * BAR);
    juniper.refused("look", json!({"at": ["restless"]}));
    let left = look(&juniper, "low/filter.cutoff");
    says(&left, "Low/Filter.cutoff is 2 kHz now");
    says(&left, "its automation in the song is off");
    cue(&juniper, json!({"automation_on": "low/filter.cutoff"}));
    goes_on(&mut dawai, 2 * BAR);
    says(
        &look(&juniper, "low/filter.cutoff"),
        "It's automated in the song, and these points are heard",
    );
}

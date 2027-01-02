//! Another song and back (#2368): what was played in a song and not kept is still there, as long as dawai runs.
use super::agent::{Agent, opens as comes, person, song};
use super::common::{Dawai, Place};
use super::window::Window;
use serde_json::{Value, json};

/// At 300 beats a minute and 48,000 samples a second.
const BAR: u32 = 38_400;

fn goes_on(dawai: &mut Dawai, samples: u32) {
    dawai.does(&json!({"do": "go on", "samples": samples}).to_string());
}

/// What a window that opens now is told of everything that's only played.
fn played(dawai: &Dawai, place: &Place) -> Value {
    let (_, whole) = comes(dawai, place);
    let names = [
        "moved",
        "taken",
        "plays",
        "solo",
        "tempo_taken",
        "loop",
        "play_marker",
    ];
    names
        .into_iter()
        .map(|name| (name.to_string(), whole[name].clone()))
        .collect()
}

fn to(what: &str, name: &str) -> Value {
    json!({"do": what, "name": name})
}

fn says(said: &str, so: &str) {
    assert!(said.contains(so), "{so:?} isn't in:\n{said}");
}

/// A hand takes the level of Low to this, and lets go.
fn rides(window: &mut Window, level: &Value, db: f64) {
    for is in ["turn", "let_go"] {
        let all = json!([{"set": level, "field": "set.level", "now": db}]);
        let ask = window.asks(json!({"is": is, "group": "ride", "all": all}));
        window.until(ask);
    }
}

#[test]
fn what_was_played_can_still_be_kept_after_another_song() {
    let place = Place::new();
    let mut dawai = Dawai::keeps(&place, "data", &["--songs", "songs"]);
    let fern = Agent::joins(&place, &dawai);
    let moss = Agent::joins(&place, &dawai);
    let clip = |name: &str, row: &str, notes: &str| json!({"add": "clip", "to": "Low", "name": name, "row": row, "loop": "1 bar", "notes": notes});
    fern.does("project", to("new", "Rain"));
    fern.does("look", json!({}));
    fern.does(
        "edit",
        json!({"steps": [
            {"set": {"song.tempo": 300}},
            {"add": "track", "name": "Low"},
            {"add": "node", "is": "notes", "to": "Low", "inside": [{"is": "saw"}]},
            {"add": "row", "name": "Row 1"},
            clip("Riff", "Row 1", "1|1 C2 1\n1|3 C2 1"),
            {"curve": "Low.level", "are": "1|1 -12 dB\n9|1 -6 dB"},
        ]}),
    );
    fern.does(
        "cue",
        json!({"do": [{"launch": "Low/Riff"}, {"solo": "Low"}, {"play": true}]}),
    );
    moss.does("look", json!({}));
    let (mut window, records) = person(&dawai, &place);
    let records = records.as_array().expect("records");
    let low = { records.iter() }.find(|one| one["kind"] == "track" && one["name"] == "Low");
    let low = low.expect("the track")["id"].clone();
    let is_its = |one: &&Value| one["is"] == "level" && one["own"] == true && one["in"] == low;
    let level = records.iter().find(is_its).expect("its level")["id"].clone();

    goes_on(&mut dawai, 2 * BAR);
    rides(&mut window, &level, -20.0);
    goes_on(&mut dawai, 2 * BAR);
    rides(&mut window, &level, -6.0);
    goes_on(&mut dawai, 2 * BAR + BAR / 2);
    // Each has something that waits when the person pauses. The cue won't happen, and the edit will.
    moss.does(
        "cue",
        json!({"do": [{"ramp": "song.tempo", "to": 200, "over": "8 bars"}], "when": "now"}),
    );
    goes_on(&mut dawai, BAR);
    moss.does(
        "cue",
        json!({"do": [{"ramp": "Low.level", "to": "0 dB", "over": "4 bars"}], "when": "bar 90"}),
    );
    let pan = json!({"steps": [{"set": {"Low.pan": "-30 %"}}]});
    fern.does("edit", pan);
    let ask = window.asks(json!({"is": "pause"}));
    window.until(ask);
    let before = played(&dawai, &place);
    let as_it_is = song(&dawai, &place);
    for (name, list) in [
        ("moved", &before["moved"]),
        ("taken", &before["taken"]),
        ("plays", &before["plays"]),
        ("solo", &before["solo"]["tracks"]),
    ] {
        assert!(
            list.as_array().is_some_and(|all| !all.is_empty()),
            "{name}: {list}"
        );
    }
    assert!(!before["tempo_taken"].is_null(), "{before}");

    let said = fern.does("project", to("open", "First song"));
    says(&said, "Cues that waited, ramps and players have ended.");
    assert_ne!(played(&dawai, &place)["solo"], before["solo"]);
    // Right away, and not only once the other one is open again.
    let said = moss.does("look", json!({}));
    says(
        &said,
        "any cue you had waiting won't happen, and any ramp or player of yours has ended",
    );

    fern.does("project", to("open", "Rain"));
    assert_eq!(song(&dawai, &place), as_it_is);
    let after = played(&dawai, &place);
    for name in ["plays", "solo", "moved", "taken", "loop", "play_marker"] {
        assert_eq!(after[name], before[name], "{name}");
    }
    let tempo = |all: &Value| all["tempo_taken"].clone();
    assert!(!tempo(&after).is_null(), "{after}");
    let (_, whole) = comes(&dawai, &place);
    let waiting = whole["waiting"].as_array().expect("a list");
    assert_eq!(waiting.len(), 1, "only the edit: {waiting:?}");

    fern.does("look", json!({}));
    let kept = fern.does(
        "edit",
        json!({"steps": [{"keep": "last 6 bars", "at": "17|1"}]}),
    );
    says(
        &kept,
        "Kept 6 bars of what was heard, as bars 17-22 of Low.",
    );
    says(&kept, "It wrote automation for Low.level.");

    // What's done now is saved as ever, and it goes on from there the next time.
    let with_it = song(&dawai, &place);
    fern.does("project", to("open", "First song"));
    fern.does("project", to("open", "Rain"));
    assert_eq!(song(&dawai, &place), with_it);
    assert_eq!(played(&dawai, &place)["plays"], before["plays"]);
    fern.does("look", json!({}));
    fern.does("undo", json!({}));
    assert_eq!(song(&dawai, &place), as_it_is);
    // The edit that waited lands, and nothing moves by itself.
    dawai.does(r#"{"do":"play"}"#);
    goes_on(&mut dawai, 3 * BAR);
    let (_, whole) = comes(&dawai, &place);
    assert_eq!(whole["waiting"], json!([]));
    assert_eq!(whole["tempo_taken"], tempo(&after));
    dawai.does(r#"{"do":"pause"}"#);

    // A song that isn't the same any more opens as it's saved.
    fern.does("project", to("open", "First song"));
    fern.does(
        "project",
        json!({"do": "rename", "name": "Rain", "to": "Drizzle"}),
    );
    fern.does("project", to("open", "Drizzle"));
    let now = played(&dawai, &place);
    assert_eq!(now["solo"]["tracks"], json!([]));
    assert!(now["tempo_taken"].is_null(), "{now}");
    dawai.stops("TERM");
}

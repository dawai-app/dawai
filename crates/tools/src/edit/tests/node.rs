//! `copy` and `move` for a node.
use super::*;

/// What a node's track or box has in it, by name.
fn names_in(desk: &Pretend, holder: Id) -> Vec<String> {
    let records = desk.song.made.song().records();
    let nodes = records.naming_of(holder, Kind::Node);
    let mut all: Vec<String> = nodes
        .filter_map(|id| records.name(id).map(str::to_string))
        .collect();
    all.sort();
    all
}

fn has(says: &str, line: &str) {
    assert!(says.lines().any(|one| one.trim() == line), "{line}: {says}");
}

#[test]
fn an_effect_is_copied_to_another_track_or_beside_itself() {
    let mut desk = desk();
    let before = desk.song.made.song().records().clone();
    let says = no_ids(&desk.does(json!([{"copy": "bass/filter", "to": "pads"}])));
    has(
        &says,
        "Added Pads/Filter 2, a copy of Bass/Filter. Its connections, triggers and curves stay with Bass/Filter",
    );
    desk.call(crate::undo, json!({})).unwrap();
    assert!(before == *desk.song.made.song().records(), "{says}");

    desk.does(json!([
        {"add": "node", "is": "compressor", "to": "bass", "set": {"amount": "70 %"}},
        {"add": "node", "is": "delay", "to": "bass"}
    ]));
    // With neither "to" nor "after" it's in line with the first.
    let says = no_ids(&desk.does(json!([{"copy": "bass/compressor"}])));
    has(&says, "Added Bass/Compressor 2, a copy of Bass/Compressor");
    has(
        &says,
        "Sound: Voice → Compressor → Compressor 2 → Delay → level",
    );
    let says = desk.look("bass/compressor 2");
    assert!(says.contains("70 %"), "{says}");
}

#[test]
fn a_box_is_copied_with_names_of_its_own() {
    let mut desk = desk();
    let bass = desk.song.bass;
    let says = no_ids(&desk.does(json!([{"copy": "bass/voice"}])));
    has(
        &says,
        "Added Bass/Voice 2, a copy of Bass/Voice. Its connections, triggers and curves stay with Bass/Voice",
    );
    let records = desk.song.made.song().records();
    let copy = records
        .naming_of(bass, Kind::Node)
        .find(|id| records.name(*id) == Some("Voice 2"))
        .expect("the copy");
    assert_eq!(names_in(&desk, copy), ["Filter 2", "Saw 2"]);
    // The other track has a Saw already.
    let says = no_ids(&desk.does(json!([{"copy": "bass/saw", "to": "pads"}])));
    has(&says, "Added Pads/Saw 2, a copy of Bass/Saw");
}

#[test]
fn a_node_is_moved_and_keeps_what_moves_it() {
    let mut desk = desk();
    desk.does(json!([
        {"add": "node", "is": "compressor", "to": "bass"},
        {"add": "node", "is": "delay", "to": "bass"}
    ]));
    let before = desk.song.made.song().records().clone();
    let says = no_ids(&desk.does(json!([{"move": "bass/delay", "after": "voice"}])));
    has(&says, "Moved Bass/Delay");
    has(&says, "Sound: Voice → Delay → Compressor → level");
    desk.call(crate::undo, json!({})).unwrap();
    assert!(before == *desk.song.made.song().records(), "{says}");
    let says = no_ids(&desk.does(json!([{"move": "bass/compressor", "to": "bass"}])));
    has(&says, "Sound: Voice → Delay → Compressor → level");
    // Energy still moves the filter.
    desk.does(json!([{"move": "bass/filter", "to": "bass/voice", "name": "Tone"}]));
    let says = desk.look("bass/tone.cutoff");
    assert!(says.contains("Energy"), "{says}");
}

#[test]
fn a_node_goes_out_of_its_box_and_back_and_keeps_its_settings() {
    let mut desk = desk();
    desk.does(json!([{"set": {"bass/filter.cutoff": "400 Hz"}}]));
    let before = desk.song.made.song().records().clone();
    let says = no_ids(&desk.does(json!([{"move": "bass/filter", "after": "voice"}])));
    has(&says, "Sound: Voice → Filter → level");
    let says = desk.look("bass/filter");
    assert!(says.contains("400 Hz"), "{says}");
    desk.call(crate::undo, json!({})).unwrap();
    assert!(before == *desk.song.made.song().records(), "{says}");
    desk.does(json!([{"move": "bass/filter", "after": "voice"}]));
    let says = no_ids(&desk.does(json!([{"move": "bass/filter", "to": "bass/voice"}])));
    assert!(says.contains("Saw → Filter"), "{says}");
}

#[test]
fn what_cant_be_copied_or_moved_says_what_to_do() {
    let mut desk = desk();
    for (step, says) in [
        (
            json!({"move": "bass/filter"}),
            "Say where Bass/Filter goes. Use \"after\" with the name of what should come before it, \
             or \"to\": \"bass/voice\" to put it last",
        ),
        (
            json!({"move": "bass/filter", "to": "pads"}),
            "Bass/Filter can't move there: a node stays on its track. Copy it there and remove this \
             one, but what moves it, its triggers and its curves don't come along",
        ),
        (
            json!({"move": "energy", "to": "bass"}),
            "A macro isn't on a track, so it has no place to move to. Connect it to what it should move",
        ),
        (
            json!({"copy": "energy", "to": "bass"}),
            "dawai can't copy a macro. Add another with {\"add\": \"macro\", \"name\": \"Bite\"}",
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert_eq!(no, format!("{says}. Nothing was changed."));
    }
    // A name that isn't there is said to be so.
    let no = desk.refuses(json!([{"move": "bass/filtre", "after": "voice"}]));
    assert!(no.contains("filtre"), "{no}");
}

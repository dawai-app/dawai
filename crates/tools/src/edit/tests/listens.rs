//! What a trigger listens to: another source on the cable that's there (#1711).
use super::*;

fn duck() -> Pretend {
    let mut desk = desk();
    desk.does(json!([
        {"add": "node", "is": "compressor", "name": "Duck", "to": "bass"},
        {"connect": "pads", "to": "bass/duck.trigger", "tap": "after"}
    ]));
    desk
}

/// Each cable into a trigger: its id, where it comes from by name, and where that's taken.
fn into_triggers(desk: &Pretend) -> Vec<(Id, String, Option<Value>)> {
    let records = desk.song.made.song().records();
    let all = records.of(Kind::Cable).filter_map(|(id, cable)| {
        let is_one = cable.get("into")?.text()? == "trigger";
        let from = records.name(cable.get("from")?.id()?)?;
        is_one.then(|| (id, from.to_string(), cable.get("tap").cloned()))
    });
    all.collect()
}

fn newest(desk: &Pretend) -> &song::Change {
    desk.song.made.song().since(0).next_back().unwrap()
}

#[test]
fn one_off_and_one_on_in_one_edit_is_another_source_on_the_same_cable() {
    let off = json!({"disconnect": "pads", "from": "bass/duck.trigger"});
    let on = json!({"connect": "reverb", "to": "bass/duck.trigger"});
    let to_a_box = json!({"connect": "pads/voice", "to": "bass/duck.trigger"});
    for (steps, from, tap) in [
        (json!([off, on]), "Reverb", Some("raw".into())),
        (json!([on, off]), "Reverb", Some("raw".into())),
        (json!([off, to_a_box]), "Voice", None),
    ] {
        let mut desk = duck();
        let before = desk.song.made.song().records().clone();
        let [(cable, ..)] = into_triggers(&desk)[..] else {
            panic!("one trigger");
        };
        let says = no_ids(&desk.does(steps.clone()));
        assert_eq!(into_triggers(&desk), [(cable, from.to_string(), tap)]);
        let only_sets =
            |fact: &song::Fact| matches!(fact, song::Fact::Set { id, .. } if *id == cable);
        assert!(newest(&desk).facts.iter().all(only_sets), "{steps}");
        // The reply is as ever.
        for line in [
            "Disconnected Pads from Bass/Duck.trigger",
            "to Bass/Duck.trigger",
        ] {
            assert!(says.contains(line), "{says}");
        }
        assert!(!says.contains("has no trigger now"), "{says}");
        desk.call(crate::undo, json!({})).unwrap();
        assert!(before == *desk.song.made.song().records());
    }
}

#[test]
fn with_several_or_a_source_that_goes_too_it_is_done_as_it_was_asked() {
    let on = json!({"connect": "reverb", "to": "bass/duck.trigger"});
    let off = json!({"disconnect": "pads", "from": "bass/duck.trigger"});
    // Two into one trigger, and one of them goes.
    let mut desk = duck();
    desk.does(json!([{"connect": "pads/voice", "to": "bass/duck.trigger"}]));
    desk.does(json!([off, on]));
    let mut from: Vec<String> = into_triggers(&desk).into_iter().map(|one| one.1).collect();
    from.sort();
    assert_eq!(from, ["Reverb", "Voice"]);
    // The old source is removed in between, and its cables with it.
    let mut desk = duck();
    desk.does(json!([off, {"remove": "pads"}, on]));
    let from: Vec<String> = into_triggers(&desk).into_iter().map(|one| one.1).collect();
    assert_eq!(from, ["Reverb"]);
    // Off, and on again the same.
    let mut desk = duck();
    let same = json!({"connect": "pads", "to": "bass/duck.trigger", "tap": "after"});
    let before = desk.song.made.song().records().clone();
    desk.does(json!([off, same]));
    assert!(before == *desk.song.made.song().records());
}

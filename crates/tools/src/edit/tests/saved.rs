//! Saved racks that an agent finds and adds. What a real dawai does with their recordings and their loudness is tried in
//! crates/dawai.
use super::*;
use crate::{CantUse, InPlaceOf, RackHere, SavedOne, SavedRacks};
use song::saving::SavedRack;
use std::sync::Arc;

/// Of the small song: Bass's own box, and a filter with a drive behind it.
fn saved(names: &[&str], source: bool) -> Vec<Arc<SavedRack>> {
    let mut desk = desk();
    let made = match source {
        true => json!([{"group": ["bass/voice"], "name": "Any"}]),
        false => json!([
            {"add": "node", "is": "filter", "name": "Tone", "to": "bass"},
            {"add": "node", "is": "drive", "to": "bass"},
            {"group": ["bass/tone", "bass/drive"], "name": "Any"}
        ]),
    };
    desk.does(made);
    let records = desk.song.made.song().records();
    let (id, _) = records.of(Kind::Rack).next().unwrap();
    let one = SavedRack::of(records, id, None).unwrap().0;
    let named = names.iter().map(|name| {
        let mut one = one.clone();
        one.name = (*name).into();
        Arc::new(one)
    });
    named.collect()
}

/// Growl is an effect and Pluck an instrument.
fn has_racks() -> Pretend {
    let mut all = saved(&["Growl", "Dirt / dust", "WIDE", "Wide", "3"], false);
    all.extend(saved(&["Pluck"], true));
    let mut racks: Vec<SavedOne> = (1..)
        .zip(all)
        .map(|(number, rack)| SavedOne {
            number,
            name: rack.name.clone(),
            rack: Ok(rack),
        })
        .collect();
    for (number, name, why) in [(7, "Later", CantUse::Newer), (8, "", CantUse::Damaged)] {
        racks.push(SavedOne {
            number,
            name: name.into(),
            rack: Err(why),
        });
    }
    Pretend {
        racks: SavedRacks::Read(racks),
        ..desk()
    }
}

fn add(saved: serde_json::Value) -> serde_json::Value {
    json!([{"add": "rack", "saved": saved, "to": "pads"}])
}

#[test]
fn a_saved_rack_goes_on_a_track_and_one_undo_takes_it_away() {
    let mut desk = has_racks();
    let before = desk.song.made.song().records().clone();
    let says = no_ids(&desk.does(json!([{"add": "rack", "saved": "growl", "to": "bass"}])));
    let first =
        "Added the rack Bass/Growl, a copy of the saved \"Growl\", with Tone and Drive in it";
    assert!(says.contains(first), "{says}");
    let sound = "Sound: Voice → rack Growl [Tone → Drive] → level";
    assert!(no_ids(&desk.look("bass")).contains(sound));
    // Behind a device, by its track's name alone.
    let says =
        no_ids(&desk.does(json!([{"add": "rack", "saved": "Growl", "after": "bass/voice"}])));
    assert!(says.contains("Added the rack Bass/Growl 2"), "{says}");
    assert!(
        says.contains("Those names were taken there: Tone is Bass/Tone 2"),
        "{says}"
    );
    let sound = "Sound: Voice → rack Growl 2 [Tone 2 → Drive 2] → rack Growl [";
    assert!(no_ids(&desk.look("bass")).contains(sound));
    for _ in 0..2 {
        desk.call(crate::undo::undo, json!({})).unwrap();
    }
    assert!(*desk.song.made.song().records() == before);
}

#[test]
fn an_instrument_says_what_it_plays_beside_and_takes_a_place_only_once_its_measured() {
    let mut desk = has_racks();
    let says = no_ids(&desk.does(json!([{"add": "rack", "saved": "Pluck", "to": "bass"}])));
    assert!(says.contains("It plays beside Voice"), "{says}");
    let says = no_ids(&desk.does(json!([{"swap": "bass", "saved": "Pluck"}])));
    for part in [
        "Bass has the saved rack \"Pluck\" now: Bass/Pluck",
        "Gone with the old one: ",
        "It's 4.5 dB lower than it was saved, to be no louder than what was there",
    ] {
        assert!(says.contains(part), "{part}: {says}");
    }
    assert_eq!(desk.brought, [6]);
    // In a private try there's nothing to measure by.
    let steps = json!([{"swap": "bass", "saved": "Pluck"}]);
    let no = desk
        .call(edit, json!({"steps": steps, "try": "other"}))
        .unwrap_err();
    assert!(no.contains("takes work of its own first"), "{no}");
    let steps = json!([{"add": "rack", "saved": "Growl", "to": "bass"}]);
    desk.call(edit, json!({"steps": steps, "try": "other"}))
        .unwrap();
}

#[test]
fn every_refusal_says_what_to_do_next() {
    let mut desk = has_racks();
    let cases = [
        (
            add(json!("Grwl")),
            "There's no saved rack called \"Grwl\". Saved are \"Growl\", \"Dirt / dust\", ",
        ),
        (
            add(json!("wide")),
            "2 saved racks are called \"wide\". Use a number: \"saved\": 3 (an effect, with Tone and Drive in it) or \"saved\": 4 (",
        ),
        (
            add(json!(99)),
            "No saved rack has the number 99. Saved are ",
        ),
        (
            add(json!("Later")),
            "\"Later\" was saved by a newer dawai. Ask the person to update dawai, or use another",
        ),
        (
            add(json!(8)),
            "The file of a rack without a name is damaged. Use another, or",
        ),
        (add(json!("")), "There's no saved rack called \"\""),
        (
            json!([{"add": "rack", "saved": "Growl"}]),
            "Say where \"Growl\" goes. Use \"to\" with a track",
        ),
        (
            json!([{"add": "rack", "to": "bass"}]),
            "Only a saved rack can be added. Use {\"add\": \"rack\", \"saved\"",
        ),
        (
            json!([{"add": "rack", "saved": "Growl", "to": "bass", "name": "Roar"}]),
            "A saved rack comes under its own name. Leave",
        ),
        (
            json!([{"swap": "bass", "saved": "Growl"}]),
            "\"Growl\" is an effect, so it can't be what makes the sound of Bass. Add it to what's there: {\"add\": \"rack\", \"saved\": \"Growl\", \"to\": \"bass\"}",
        ),
        (
            json!([{"swap": "bass/voice", "saved": "Pluck"}]),
            "A \"saved\" rack takes the place of a track's whole instrument",
        ),
        (
            json!([{"swap": "bass", "saved": "Pluck"}, {"swap": "pads", "saved": "Pluck"}]),
            "Only one saved rack in an edit can take the place of a sound",
        ),
        (
            json!([
                add(json!(1))[0],
                add(json!(1))[0],
                add(json!(1))[0],
                add(json!(1))[0],
                add(json!(1))[0]
            ]),
            "That's 5 saved racks in one edit. Send 4 at most",
        ),
    ];
    for (steps, says) in cases {
        let no = desk.refuses(steps);
        assert!(no.contains(says), "{says}\n{no}");
    }
    // A name counts whole, whatever is in it, and just as it's written before anything else.
    for (asked, name) in [
        (json!("Dirt / dust"), "\"Dirt / dust\""),
        (json!("Wide"), "\"Wide\""),
        (json!("3"), "\"3\""),
        (json!(3), "\"WIDE\""),
    ] {
        let says = desk.does(add(asked));
        assert!(
            says.contains(&format!("a copy of the saved {name}, ")),
            "{says}"
        );
    }
    for (racks, says) in [
        (
            SavedRacks::Reading,
            "The saved racks haven't been read yet. Try again in a moment",
        ),
        (
            SavedRacks::Cant("no".into()),
            "The saved racks can't be read: no. Ask the person to look at the disk",
        ),
        (
            SavedRacks::Read(vec![]),
            "There are none. Only the person can save one",
        ),
    ] {
        desk.racks = racks;
        let no = desk.refuses(add(json!("Growl")));
        assert!(no.contains(says), "{no}");
    }
}

#[test]
fn find_has_them_by_name_and_says_how_to_use_them() {
    let desk = has_racks();
    let find = |fields: serde_json::Value| {
        let records = desk.song.made.song().records();
        crate::find::find_beside(records, &[], &desk.racks, 0, fields.as_object().unwrap()).unwrap()
    };
    let all = find(json!({"kind": "sound"}));
    for line in [
        "Saved racks, there for every song:",
        "  \"Growl\": an effect, with Tone and Drive in it",
        "  \"WIDE\": an effect, with Tone and Drive in it. Its number is 3",
        "  \"Later\": saved by a newer dawai, so it can't be used here",
        "  a rack without a name: its file is damaged, so it can't be used. Its number is 8",
    ] {
        assert!(all.lines().any(|one| one == line), "{line}\n{all}");
    }
    let growl = find(json!({"for": ["growl"]}));
    let add = "Last on a track: {\"add\": \"rack\", \"saved\": \"Growl\", \"to\": \"bass\"}";
    assert!(growl.contains(add), "{growl}");
    let pluck = find(json!({"for": ["Pluck"]}));
    assert!(
        pluck.contains("{\"swap\": \"bass\", \"saved\": \"Pluck\"}"),
        "{pluck}"
    );
    assert!(find(json!({"for": ["saved racks"]})).contains("\"Growl\""));
    let records = desk.song.made.song().records();
    let fields = json!({"for": ["growl"]});
    let not_yet = crate::find::find_beside(
        records,
        &[],
        &SavedRacks::Reading,
        0,
        fields.as_object().unwrap(),
    );
    assert!(
        not_yet
            .unwrap()
            .contains("haven't been read yet: ask again in a moment")
    );
}

/// As dawai would, with nothing to copy: every one is 4.5 dB too loud.
pub fn brings(
    racks: &SavedRacks,
    number: u64,
    instead: Option<InPlaceOf>,
) -> Result<crate::BringsRack, Refusal> {
    let SavedRacks::Read(all) = racks else {
        return Err(Refusal::new("There are none", "Try again"));
    };
    let one = all.iter().find(|one| one.number == number).unwrap();
    let rack = one.rack.clone().unwrap();
    Ok(Box::new(move |_| {
        Ok(RackHere {
            rack,
            new: vec![],
            lower: instead.map(|_| 4.5),
        })
    }))
}

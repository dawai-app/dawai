use super::*;

/// Every section, in order: where it starts in quarter notes, and its name.
fn sections(desk: &Pretend) -> Vec<(f64, String)> {
    let records = desk.song.made.song().records();
    let at = |id| crate::about::time_in(records, id, "at").unwrap().quarters();
    let mut all: Vec<(f64, String)> = records
        .of(Kind::Section)
        .map(|(id, _)| (at(id), records.name(id).unwrap_or_default().to_string()))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all
}

/// Everything but the sections: none of the four steps may change it.
fn the_rest(desk: &Pretend) -> Vec<String> {
    let records = desk.song.made.song().records();
    let others = records.iter().filter(|(id, _)| id.kind() != Kind::Section);
    others
        .map(|(id, record)| format!("{id} {record:?}"))
        .collect()
}

#[test]
fn a_section_is_added_named_moved_and_removed() {
    let mut desk = desk();
    let was = sections(&desk);
    let rest = the_rest(&desk);
    let says = no_ids(&desk.does(json!([{"add": "section", "name": "Drop", "at": "17|1"}])));
    assert_eq!(says, "Added the section Drop at 17|1");
    let says = no_ids(&desk.does(json!([{"add": "section", "name": "Build", "at": "17|1"}])));
    assert_eq!(says, "The section at 17|1 is called Build now. It was Drop");
    let says = desk.does(json!([{"set": {"section@17.at": "25|1"}}]));
    assert!(!says.contains("took the place"), "{says}");
    let says = no_ids(&desk.does(json!([{"remove": "Build"}])));
    assert_eq!(says, "Removed the section Build. No clip was changed");
    assert_eq!(sections(&desk), was);
    assert_eq!(the_rest(&desk), rest);
}

#[test]
fn a_section_moved_onto_another_takes_its_place() {
    let mut desk = desk();
    for (name, at) in [("Drop", "17|1"), ("Back", "25|1")] {
        desk.does(json!([{"add": "section", "name": name, "at": at}]));
    }
    let before = sections(&desk);
    let says = no_ids(&desk.does(json!([{"set": {"section@17.at": "25|1"}}])));
    assert!(
        says.ends_with(". It took the place of the section Back"),
        "{says}"
    );
    assert_eq!(sections(&desk).len(), before.len() - 1);
    assert!(sections(&desk).contains(&(96.0, "Drop".to_string())));
    desk.call(crate::undo, json!({})).unwrap();
    assert_eq!(sections(&desk), before);

    // Two that change places both stay.
    let says = desk.does(json!([{"set": {"section@17.at": "25|1", "section@25.at": "17|1"}}]));
    assert!(!says.contains("took the place"), "{says}");
    assert!(sections(&desk).contains(&(64.0, "Back".to_string())));
    assert!(sections(&desk).contains(&(96.0, "Drop".to_string())));

    let no = desk.refuses(json!([{"set": {"section@17.at": "33|1", "section@25.at": "33|1"}}]));
    assert!(no.starts_with("Two sections would start at 33|1"), "{no}");
}

#[test]
fn a_section_needs_a_name_nothing_else_has_and_a_place() {
    let mut desk = desk();
    for (step, says) in [
        (
            json!({"add": "section", "name": "Drop"}),
            "A section needs a place. Use {\"add\"",
        ),
        (
            json!({"add": "section", "at": "17|1"}),
            "A section needs a name. Use {\"add\"",
        ),
        (
            json!({"add": "section", "name": "Energy", "at": "17|1"}),
            "There's already a macro called Energy",
        ),
    ] {
        let no = desk.refuses(json!([step]));
        assert!(no.starts_with(says), "{no}");
    }
}

/// A song has two verses, and the small song has one already.
#[test]
fn two_sections_of_one_name_can_be_added_in_one_edit() {
    let mut desk = desk();
    desk.does(json!([
        {"add": "section", "name": "Verse", "at": "17|1"},
        {"add": "section", "name": "Verse", "at": "25|1"}
    ]));
    let now = sections(&desk);
    assert!(now.contains(&(64.0, "Verse".to_string())), "{now:?}");
    assert!(now.contains(&(96.0, "Verse".to_string())), "{now:?}");
}

#[test]
fn a_track_and_a_section_can_have_one_name_made_in_either_order() {
    let mut desk = desk();
    let says = desk.does(json!([{"add": "section", "name": "Bass", "at": "17|1"}]));
    assert!(
        says.contains("There's a section Bass too: section@17"),
        "{says}"
    );
    let looked = desk.look("bass");
    assert!(
        looked.contains("There's a section Bass too: section@17"),
        "{looked}"
    );
    // The edit that makes the second of the two says it, and no later one.
    let says = desk.does(json!([{"set": {"bass.level": "-3 dB"}}]));
    assert!(!says.contains("too:"), "{says}");

    desk.does(json!([{"add": "section", "name": "Keys", "at": "25|1"}]));
    // A later step finds the track by the name too.
    let says = desk.does(json!([
        {"add": "track", "name": "Keys"},
        {"add": "node", "is": "notes", "to": "keys", "inside": [{"is": "saw"}]}
    ]));
    assert!(
        says.contains("There's a section Keys too: section@25"),
        "{says}"
    );

    let no = desk.refuses(json!([{"remove": "bass"}]));
    assert!(no.contains("could be two things"), "{no}");
    assert!(
        no.contains("the track Bass (") && no.contains("the section Bass ("),
        "{no}"
    );
    let no = desk.refuses(json!([{"set": {"bass.name": "Low"}}]));
    assert!(no.contains("could be two things"), "{no}");
    let was = sections(&desk).len();
    desk.does(json!([{"remove": "section@17"}]));
    assert_eq!(sections(&desk).len(), was - 1);
    desk.does(json!([{"remove": "bass"}]));
}

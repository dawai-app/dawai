//! An agent saves a rack: the rack first and then its line in History, and only in the song it came from. What a real dawai
//! writes is tried in crates/dawai.
use super::*;
use crate::RackSaved;
use song::{StayedBehind, StaysBehind};

/// Gets what the agent is called.
pub type Saves = Arc<dyn Fn(&str) -> Result<RackSaved, Refusal> + Send + Sync>;

/// The small song with a rack called Growl, and an agent called Juniper. `saves` is done where the disk is waited for.
fn saves(
    saves: impl Fn(&str, &Mutex<Stand>) -> Result<RackSaved, Refusal> + Send + Sync + 'static,
) -> (Desk, Arc<Mutex<Stand>>) {
    let (desk, stand) = desk();
    let there = Arc::downgrade(&stand);
    let saves = move |name: &str| saves(name, &there.upgrade().expect("it's there"));
    {
        let mut stand = stand.lock().unwrap();
        stand.stage = small().made.stage;
        stand.saves_racks = Some(Arc::new(saves));
    }
    look(&desk, json!({"me": "Juniper"}));
    let group = json!([{"group": ["bass/voice"], "name": "Growl"}]);
    let (says, is_error) = call(&desk, "edit", json!({"me": "Juniper", "steps": group}));
    assert!(!is_error, "{says}");
    (desk, stand)
}

fn save(desk: &Desk, name: Value) -> (String, bool) {
    let fields = json!({"me": "Juniper", "do": "save rack", "name": name});
    call(desk, "project", fields)
}

fn as_2() -> RackSaved {
    RackSaved {
        name: "Growl 2".into(),
        was_taken: true,
        without: vec![StayedBehind {
            is: StaysBehind::Sidechain,
            id: Id::SONG,
            name: "Kick".into(),
        }],
    }
}

#[test]
fn a_rack_is_saved_and_then_it_has_a_line() {
    let (desk, stand) = saves(|name, stand| {
        assert_eq!(name, "Juniper");
        assert!(stand.lock().unwrap().lines.is_empty(), "it isn't saved yet");
        Ok(as_2())
    });
    let (says, is_error) = save(&desk, json!("bass/growl"));
    let expected = "\"Growl 2\" is saved to the browser, for every song. There was \"Growl\" already, and that one is as it was.\n\
        Saved without what it was connected to outside the rack: \"Kick\" (sidechain).\n\
        In any song: {\"add\":\"rack\",\"saved\":\"Growl 2\",\"to\":\"bass\"}. `undo` doesn't take this back. Only the person can \
        rename or remove it, in dawai's window.";
    assert_eq!((says.as_str(), is_error), (expected, false));
    assert_eq!(stand.lock().unwrap().lines, ["Growl 2"]);

    for (name, wrong) in [
        (json!("bass"), "Bass isn't a rack. Only a rack can be saved"),
        (json!("bass/howl"), "howl"),
        (Value::Null, "`save rack` needs `name`"),
    ] {
        let (says, is_error) = save(&desk, name);
        assert!(is_error && says.contains(wrong), "{says}");
    }
    assert_eq!(stand.lock().unwrap().lines.len(), 1);
}

#[test]
fn without_a_rack_there_is_no_line() {
    let (desk, stand) = saves(|_, _| Err(Refusal::new("Growl isn't saved: no", "Make room")));
    let (says, is_error) = save(&desk, json!("bass/growl"));
    assert_eq!(
        (says.as_str(), is_error),
        ("Growl isn't saved: no. Make room.", true)
    );
    assert!(stand.lock().unwrap().lines.is_empty());
}

#[test]
fn a_song_that_was_opened_meanwhile_gets_no_line() {
    let (desk, stand) = saves(|_, stand| {
        stand.lock().unwrap().opens_another();
        Ok(as_2())
    });
    let (says, is_error) = save(&desk, json!("bass/growl"));
    assert!(!is_error, "it's saved all the same: {says}");
    let missing = format!("\nOnly its line in History is missing. {OPENED}");
    assert!(
        says.starts_with("\"Growl 2\" is saved") && says.contains(&missing),
        "{says}"
    );
    assert!(stand.lock().unwrap().lines.is_empty());
}

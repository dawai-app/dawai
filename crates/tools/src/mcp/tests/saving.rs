//! What an agent reads while the song can't be saved.
use super::*;

const WHY: &str = "The disk is full. Make room, and dawai saves again by itself.";

#[test]
fn each_agent_is_told_once_that_saving_fails_and_once_that_it_works_again() {
    let (desk, stand) = desk();
    let fails = |why: Option<&str>| stand.lock().unwrap().unsaved = why.map(String::from);
    let failing = format!(
        "The song isn't being saved right now. {WHY} What's changed meanwhile is lost if dawai stops, so tell the \
         person.\n\n"
    );
    let again = "The song is being saved again.\n\n";
    let edit = |me: &str, tempo: Value| {
        let steps = json!([{"set": {"song.tempo": tempo}}]);
        call(&desk, "edit", json!({"me": me, "steps": steps})).0
    };
    look(&desk, json!({"me": "Juniper"}));
    look(&desk, json!({"me": "Marlow"}));
    fails(Some(WHY));
    // A refusal doesn't count: the next reply still says it.
    assert!(!edit("Juniper", json!("fast")).contains("being saved"));
    assert!(edit("Juniper", json!(121)).starts_with(&failing));
    assert!(!edit("Juniper", json!(122)).contains("being saved right now"));
    let (says, _) = look(&desk, json!({"me": "Marlow"}));
    assert!(
        says.starts_with(&format!("You are Marlow, as before.\n\n{failing}")),
        "{says}"
    );
    // The line stays for as long as it fails.
    assert!(
        says.contains(&format!("\nNot being saved. {WHY}\n")),
        "{says}"
    );
    // One that comes later is told in its first look.
    let (says, _) = look(&desk, json!({"me": "Sorrel"}));
    assert!(says.contains(&format!("\n\n{failing}")), "{says}");

    fails(None);
    assert!(edit("Juniper", json!(123)).starts_with(again));
    assert!(!edit("Juniper", json!(124)).contains("being saved"));
    let (says, _) = look(&desk, json!({"me": "Marlow"}));
    assert!(
        says.contains(again) && !says.contains("Not being saved"),
        "{says}"
    );

    // Failed and back between two calls: nothing is lost, so nothing is said.
    fails(Some(WHY));
    fails(None);
    assert!(!edit("Juniper", json!(125)).contains("being saved"));
}

#[test]
fn a_node_inside_a_box_has_no_after() {
    let (desk, _) = desk();
    look(&desk, json!({"me": "Juniper"}));
    let steps = json!([{"add": "track", "name": "Bass"}, {"add": "node", "is": "notes", "to": "bass", "inside": [{"is": "saw", "after": "x"}]}]);
    let (says, is_error) = call(&desk, "edit", json!({"me": "Juniper", "steps": steps}));
    assert!(
        is_error && says.contains("has no \"after\". They work in the order you list them."),
        "{says}"
    );
}

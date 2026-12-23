//! What plan/node-files.md says about real nodes is true of them. It shows two in full.
use kit::describe::{Gives, Input, Runs};
use nodes as _;

#[test]
fn the_page_shows_the_real_nodes() {
    let page = include_str!("../../../plan/node-files.md");
    for (file, text) in [
        ("lfo.rs", include_str!("../src/all/lfo.rs")),
        ("compressor.rs", include_str!("../src/all/compressor.rs")),
    ] {
        assert!(
            page.contains(&format!("```rust\n{text}```")),
            "{file} isn't as plan/node-files.md shows it. Change whichever is wrong"
        );
    }
}

/// The engine does the Notes box's work, so no shared rule tries its settings. This at least holds them to the page.
#[test]
fn the_notes_box_has_what_the_page_says() {
    let page = include_str!("../../../plan/node-files.md");
    let start = page.find("**The Notes box's settings:**").unwrap();
    let text = page[start..].split("\n\n").next().unwrap();
    let (settings, rows) = text.split_once("Its list is").unwrap();
    /// What's written `like this`.
    fn named(text: &str) -> Vec<&str> {
        text.split('`').skip(1).step_by(2).collect()
    }

    let def = kit::describe::find("notes").unwrap();
    let mut described = vec![];
    for setting in def.settings {
        described.push(setting.id);
        described.extend(setting.choices);
    }
    assert_eq!(named(settings), described);
    let list = def.list.as_ref().unwrap();
    let mut described = vec![list.id];
    described.extend(list.each.iter().map(|value| value.id));
    assert_eq!(named(rows), described);

    assert_eq!(def.takes, [Input::Notes]);
    assert_eq!((def.gives, def.runs), (Gives::Sound, Runs::Once));
    assert!(def.holds_nodes && def.eight.is_none());
}

#[test]
fn only_these_core_nodes_can_go_inside_a_notes_box() {
    let core = ["feed", "in", "level", "macro", "mute", "notes", "out"];
    let inside = core.map(|id| kit::describe::find(id).unwrap()).into_iter();
    let inside: Vec<_> = inside.filter(|def| def.eight.is_some()).collect();
    let inside: Vec<_> = inside.iter().map(|def| def.id).collect();
    assert_eq!(inside, ["level", "mute"]);
}

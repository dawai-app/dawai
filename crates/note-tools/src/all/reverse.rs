use crate::Tool;
use time::Ticks;

pub fn tool() -> Tool {
    Tool {
        id: "reverse",
        name: "Reverse",
        help: "Turns the notes backwards in time, so the last comes first. Each still sounds forwards.",
        changes_pitch: false,
        amount: None,
        example: None,
        settings: vec![],
        change: |given, notes| {
            let both = given.from.0 + given.to.0;
            for note in notes {
                // One that rings on past the stretch starts where the stretch does.
                note.at = Ticks(both - note.at.0 - note.len.0).max(given.from);
            }
        },
    }
}

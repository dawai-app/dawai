use crate::{Hold, Setting, Tool};
use time::{TICKS_PER_QUARTER, Ticks};

pub fn tool() -> Tool {
    Tool {
        id: "snap",
        name: "Snap to grid",
        help: "Moves the start of each note to the nearest line of a grid, to tighten it (quantize, quantise).",
        changes_pitch: false,
        amount: Some("grid"),
        example: Some("1/16".into()),
        settings: vec![Setting {
            id: "grid",
            name: "Grid",
            help: "T is for triplets.",
            holds: Hold::Choice(&[
                "1 bar", "1/2", "1/4", "1/8", "1/16", "1/32", "1/2 T", "1/4 T", "1/8 T", "1/16 T",
                "1/32 T",
            ]),
            start: "1/16".into(),
            unit: "",
            is_the_grid: true,
        }],
        change: |given, notes| {
            let step = step(given.choice("grid")).unwrap_or(given.bar.0);
            for note in notes {
                let bar = given.bar_start(note.at).0;
                let before = note.at.0 - (note.at.0 - bar) % step;
                // The next bar's start is a line too, wherever the grid has got to.
                let after = (before + step).min(bar + given.bar.0);
                let is_nearer_before = note.at.0 - before < after - note.at.0;
                let at = match is_nearer_before || after >= given.end.0 {
                    true => before,
                    false => after,
                };
                note.at = Ticks(at);
            }
        },
    }
}

/// How far apart the lines are. Nothing for a bar.
fn step(grid: &str) -> Option<i64> {
    let part = grid.strip_prefix("1/")?;
    let (part, is_triplet) = match part.strip_suffix(" T") {
        Some(part) => (part, true),
        None => (part, false),
    };
    let straight = 4 * TICKS_PER_QUARTER / part.parse::<i64>().ok()?;
    Some(match is_triplet {
        true => straight * 2 / 3,
        false => straight,
    })
}

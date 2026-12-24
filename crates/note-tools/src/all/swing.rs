use crate::{Hold, Setting, Tool};
use time::Ticks;

pub fn tool() -> Tool {
    Tool {
        id: "swing",
        name: "Swing",
        help: "Moves every second note later, for a groove that swings or shuffles.",
        changes_pitch: false,
        amount: Some("percent"),
        example: Some(60i64.into()),
        settings: vec![
            Setting {
                id: "percent",
                name: "Amount",
                help: "How far through each pair the second note comes. 50 % is straight. Triplets stay.",
                holds: Hold::Whole { low: 50, high: 70 },
                start: 50i64.into(),
                unit: "%",
                is_the_grid: false,
            },
            Setting {
                id: "notes",
                name: "Which notes",
                help: "Which notes make the pairs.",
                holds: Hold::Choice(&["1/8", "1/16"]),
                start: "1/16".into(),
                unit: "",
                is_the_grid: false,
            },
        ],
        change: |given, notes| {
            let percent = given.whole("percent");
            let pair = match given.choice("notes") {
                "1/8" => 960,
                _ => 480,
            };
            for note in notes {
                let bar = given.bar_start(note.at).0;
                let into = (note.at.0 - bar) % pair;
                let start = note.at.0 - into;
                // A pair that the bar or the loop cuts short has no second half to speak of.
                let is_whole = start + pair <= (bar + given.bar.0).min(given.end.0);
                let is_late = 8 * into > 3 * pair && 10 * into <= 7 * pair;
                // Off the middle, 1/64s and 1/32 triplets are meant as they are. No percent lands on one.
                let is_loose = 2 * into == pair || (into % 60 != 0 && into % 80 != 0);
                if is_whole && is_late && is_loose {
                    note.at = Ticks(start + (pair * percent + 50) / 100);
                }
            }
        },
    }
}

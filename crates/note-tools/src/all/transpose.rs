use crate::{Hold, Setting, Tool};

pub fn tool() -> Tool {
    Tool {
        id: "transpose",
        name: "Transpose",
        help: "Moves notes up or down.",
        changes_pitch: true,
        amount: Some("semitones"),
        example: Some(12i64.into()),
        settings: vec![Setting {
            id: "semitones",
            name: "Semitones",
            help: "How far.",
            holds: Hold::Whole { low: -48, high: 48 },
            start: 0i64.into(),
            unit: "st",
            is_the_grid: false,
        }],
        change: |given, notes| {
            let by = given.whole("semitones");
            for note in notes {
                note.pitch = note.pitch.saturating_add(by);
            }
        },
    }
}

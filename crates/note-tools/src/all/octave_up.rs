use crate::Tool;

pub fn tool() -> Tool {
    Tool {
        id: "octave_up",
        name: "Octave up",
        help: "Moves notes up by an octave.",
        changes_pitch: true,
        amount: None,
        example: None,
        settings: vec![],
        change: |_, notes| {
            for note in notes {
                note.pitch = note.pitch.saturating_add(12);
            }
        },
    }
}

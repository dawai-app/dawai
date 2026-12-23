//! What a note's pitch is called. 60 is C4.

pub fn note_name(pitch: i64) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let name = NAMES[pitch.rem_euclid(12) as usize];
    format!("{name}{}", pitch.div_euclid(12) - 1)
}

/// The pitch of `C4`, `c#4`, `Db4` or `D♭4`. `None` for anything else, and for one that no note can have.
pub fn read_note_name(text: &str) -> Option<i64> {
    let mut rest = text.trim().chars();
    let note = match rest.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = rest.as_str();
    let signs = [("#", 1), ("♯", 1), ("b", -1), ("♭", -1)];
    let mut sharper = signs.iter();
    let sign = sharper.find_map(|(sign, by)| Some((rest.strip_prefix(sign)?, by)));
    let (octave, by) = sign.unwrap_or((rest, &0));
    // Rust would read "+4" too.
    let octave: i64 = octave.parse().ok().filter(|_| !octave.starts_with('+'))?;
    let pitch = octave.checked_add(1)?.checked_mul(12)? + note + by;
    (0..=127).contains(&pitch).then_some(pitch)
}

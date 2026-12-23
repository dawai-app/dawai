//! What a note's pitch is called. 60 is C4.
use crate::{Id, Records, Value};

/// How the black keys are spelled in a song's key: `Ab` in F minor, and `G#` in E major. White keys are never spelled another way.
/// Worked out once for a reply, not for each note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoteNames {
    flats: bool,
    /// With flats, the one that leads up to the home note is still a sharp: `C#` in D minor.
    leads: Option<i64>,
}

impl NoteNames {
    /// For a key as a song has it, such as `F minor`. Sharps for none, and for one with neither flats nor sharps.
    pub fn of(key: Option<&str>) -> NoteNames {
        key.and_then(read_key).unwrap_or_default()
    }

    pub fn write(self, pitch: i64) -> String {
        const SHARPS: [&str; 12] = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        const FLATS: [&str; 12] = [
            "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
        ];
        let step = pitch.rem_euclid(12);
        let names = match self.flats && self.leads != Some(step) {
            true => FLATS,
            false => SHARPS,
        };
        format!("{}{}", names[step as usize], pitch.div_euclid(12) - 1)
    }
}

impl Records {
    /// How notes are spelled in the song's key.
    pub fn note_names(&self) -> NoteNames {
        let song = self.get(Id::SONG);
        NoteNames::of(song.and_then(|song| song.get("key")).and_then(Value::text))
    }
}

fn read_key(key: &str) -> Option<NoteNames> {
    let (home, mode) = key.split_once(' ')?;
    // How many sharps its major key has. Below 0 they're flats.
    let (letter, step) = match home.chars().next()? {
        'F' => (-1, 5),
        'C' => (0, 0),
        'G' => (1, 7),
        'D' => (2, 2),
        'A' => (3, 9),
        'E' => (4, 4),
        'B' => (5, 11),
        _ => return None,
    };
    let sign = match &home[1..] {
        "" => 0,
        "#" => 7,
        "b" => -7,
        _ => return None,
    };
    let mode = match mode {
        "lydian" => 1,
        "major" => 0,
        "mixolydian" => -1,
        "dorian" => -2,
        "minor" => -3,
        "phrygian" => -4,
        "locrian" => -5,
        _ => return None,
    };
    let flats = letter + sign + mode < 0;
    // Only under a home note without a sign: half a step below Cb it's Bb, and that's right already.
    let leads = (flats && sign == 0).then_some((step + 11) % 12);
    Some(NoteNames { flats, leads })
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The five black keys from C4 up.
    fn blacks(key: Option<&str>) -> String {
        let names = NoteNames::of(key);
        [61, 63, 66, 68, 70]
            .map(|pitch| names.write(pitch))
            .join(" ")
    }

    #[test]
    fn black_keys_are_spelled_as_the_key_has_them() {
        let sharps = "C#4 D#4 F#4 G#4 A#4";
        let flats = "Db4 Eb4 Gb4 Ab4 Bb4";
        for (key, says) in [
            (None, sharps),
            (Some("C major"), sharps),
            (Some("A minor"), sharps),
            (Some("D dorian"), sharps),
            (Some("E minor"), sharps),
            (Some("F# major"), sharps),
            (Some("F minor"), flats),
            (Some("Bb lydian"), flats),
            // Half a step below the home note leads up to it.
            (Some("D minor"), "C#4 Eb4 Gb4 Ab4 Bb4"),
            (Some("G minor"), "Db4 Eb4 F#4 Ab4 Bb4"),
            // There that's a B flat already.
            (Some("Cb major"), flats),
        ] {
            assert_eq!(blacks(key), says, "{key:?}");
        }
    }

    #[test]
    fn white_keys_stay_and_every_name_reads_back() {
        for mode in crate::MODES {
            for home in ["C", "F", "Bb", "Eb", "Gb", "Cb", "Fb", "G", "B", "F#", "C#"] {
                let names = NoteNames::of(Some(&format!("{home} {mode}")));
                for pitch in 0..=127 {
                    let name = names.write(pitch);
                    assert_eq!(read_note_name(&name), Some(pitch), "{name}");
                    if [0, 2, 4, 5, 7, 9, 11].contains(&(pitch % 12)) {
                        assert_eq!(name, NoteNames::default().write(pitch));
                    }
                }
            }
        }
    }
}

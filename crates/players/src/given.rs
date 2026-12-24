//! What a player is given. To give it one more thing, add it to [`Ask`], [`Ask::lines`] and [`MAKE_GIVEN`].

use serde_json::{Value, json};
use std::sync::Arc;

use crate::Note;

/// One loop to run.
#[derive(Clone, Debug)]
pub struct Ask {
    pub to: To,
    pub code: String,
    /// Two players with the same seed get the same chances, so each needs its own.
    pub seed: u64,
    /// Which loop, from 1.
    pub n: u64,
    /// The bar of the song in which this loop begins, from 1.
    pub bar: i64,
    /// How long the loop is, in quarter notes.
    pub beats: f64,
    /// Such as "F minor".
    pub key: String,
    /// Every track's name, and the notes it has for this loop.
    pub tracks: Arc<Vec<(String, Vec<Note>)>>,
}

/// What the player plays.
#[derive(Clone, Debug)]
pub enum To {
    /// A clip, with the notes written in it.
    Clip(Vec<Note>),
    Setting,
    Song,
}

impl Ask {
    /// This as two lines of text, for the helper: about the player, and what it's given. The second can be big, so only
    /// the JavaScript engine reads it.
    pub(crate) fn lines(&self) -> String {
        let notes = |notes: &[Note]| -> Value {
            let note = |x: &Note| json!({ "at": x.at, "pitch": x.pitch, "length": x.length, "velocity": x.velocity });
            notes.iter().map(note).collect()
        };
        let mut given = json!({
            "n": self.n,
            "bar": self.bar,
            "beats": self.beats,
            "key": self.key,
            // In the song's order, which names alone wouldn't keep.
            "tracks": self.tracks.iter().map(|(name, all)| json!([name, notes(all)])).collect::<Value>(),
        });
        if let To::Clip(written) = &self.to {
            given["notes"] = notes(written);
        }
        format!(
            "{}\n{given}",
            json!({ "code": self.code, "seed": self.seed, "n": self.n })
        )
    }
}

/// Makes what `loop` is called with, inside the helper. It runs before any of the player's code.
///
/// Capitals don't matter in a track's name. Asking for one that isn't there says which are. A name that two tracks
/// have is refused when it's asked for, and left out when a player goes through them all.
pub(crate) const MAKE_GIVEN: &str = r#"(given, random, pitch) => {
    const names = new Map();
    const twice = new Set();
    for (const [name] of given.tracks) {
        const lower = name.toLowerCase();
        if (names.has(lower)) twice.add(lower);
        else names.set(lower, name);
    }
    // The name as it is in the song.
    const real = key => {
        if (typeof key != "string") return key;
        const lower = key.toLowerCase();
        if (twice.has(lower)) {
            throw new TypeError(`Two tracks are called ${names.get(lower)}, so it isn't clear which is meant. Rename one of them.`);
        }
        return names.get(lower) ?? key;
    };
    const tracks = {};
    for (const [name, value] of given.tracks) {
        if (twice.has(name.toLowerCase())) continue;
        Object.defineProperty(tracks, name, { value, writable: true, enumerable: true, configurable: true });
    }
    const missing = key => {
        const all = [...names.values()].join(", ");
        const short = String(key).slice(0, 60);
        throw new TypeError(`There's no track called ${short}. ${all ? `There are: ${all}.` : "There are none."}`);
    };
    // What JavaScript itself looks for in an object, which nobody means as a track.
    const known = (all, key) => typeof key == "symbol" || key in all || key == "toJSON" || key == "then";
    given.tracks = new Proxy(tracks, {
        get: (all, key) => known(all, real(key)) ? all[real(key)] : missing(key),
        set: (all, key, value) => known(all, real(key)) ? Reflect.set(all, real(key), value) : missing(key),
        has: (all, key) => real(key) in all,
        deleteProperty: (all, key) => delete all[real(key)],
        getOwnPropertyDescriptor: (all, key) => Reflect.getOwnPropertyDescriptor(all, real(key)),
    });
    // Agents write Math.random from habit. Here it's the same chance as random(), so it repeats too.
    Math.random = random;
    return Object.assign(given, { random, pitch });
}"#;

/// The number of a pitch such as "Ab1". C4 is 60.
pub(crate) fn pitch(name: &str) -> Option<i32> {
    let mut letters = name.trim().chars();
    let mut number = match letters.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut rest = letters.as_str();
    loop {
        let (step, sign) = match rest.chars().next()? {
            sign @ ('#' | '♯') => (1, sign),
            sign @ ('b' | '♭') => (-1, sign),
            _ => break,
        };
        number += step;
        rest = &rest[sign.len_utf8()..];
    }
    let octave: i32 = rest
        .parse()
        .ok()
        .filter(|octave| (-2..=10).contains(octave))?;
    number += (octave + 1) * 12;
    (0..=127).contains(&number).then_some(number)
}

#[cfg(test)]
mod tests {
    use super::pitch;

    #[test]
    fn pitches_have_their_numbers() {
        let all = [
            ("C4", 60),
            ("Ab1", 32),
            ("a♭1", 32),
            ("F#3", 54),
            ("Cb4", 59),
            ("B#3", 60),
            ("Bb2", 46),
            ("bb2", 46),
        ];
        for (name, number) in
            all.into_iter()
                .chain([("C-1", 0), ("G9", 127), ("Ebb4", 62), (" D4 ", 62)])
        {
            assert_eq!(pitch(name), Some(number), "{name}");
        }
        for name in [
            "",
            "H2",
            "C",
            "C#",
            "60",
            "4C",
            "C4x",
            "G#9",
            "Cb-1",
            "C99999999999",
            "é4",
        ] {
            assert_eq!(pitch(name), None, "{name}");
        }
    }
}

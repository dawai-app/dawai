//! What's in a song that isn't open, as a window asks for it and is told: its sounds, and its versions. It goes over the connection
//! for folders, see [`browse`](crate::Browses). Whoever has the songs reads them elsewhere.
use crate::messages;
use crate::versions::{VersionRow, rows};
use serde_json::{Map, Value, json};

/// What's asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WantsInside {
    /// The number it has everywhere.
    pub song: u64,
    /// The sounds as they were in this version of it. Without it they're those of the song as it is, and its versions come too.
    pub version: Option<u64>,
    /// How many sounds to leave out at the start.
    pub from: usize,
}

/// [`ROWS`](crate::ROWS) sounds at most, by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FoundInside {
    pub sounds: Vec<SoundInSong>,
    /// How many there are in all.
    pub all: usize,
    /// Newest first. None if one version was asked for.
    pub versions: Vec<VersionRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundInSong {
    /// As good as that of a sound in a folder.
    pub number: u64,
    /// The one it has in that song.
    pub name: String,
    /// In seconds.
    pub length: f64,
    /// Its file isn't there, or isn't the one it was.
    pub is_missing: bool,
}

/// Why its sounds can't be read, in words for a person, and what messages.ts has for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotInside {
    pub wrong: String,
    pub fix: Option<&'static str>,
    pub why: &'static str,
    /// Its versions, if those were asked for and can be read.
    pub versions: Option<Vec<VersionRow>>,
}

impl NotInside {
    /// What's said if nobody says anything, which only a fault does.
    pub(crate) fn failed() -> NotInside {
        NotInside {
            wrong: "dawai couldn't look into that song".into(),
            fix: Some("Try again"),
            why: "failed",
            versions: None,
        }
    }
}

impl WantsInside {
    /// What isn't as it should be is refused and never left out, or it'd be the sounds of something else.
    pub(crate) fn read(ask: &Map<String, Value>) -> Option<WantsInside> {
        let number = |field: &str| match ask.get(field) {
            Some(given) => given.as_u64().map(Some),
            None => Some(None),
        };
        Some(WantsInside {
            song: number("song")??,
            version: number("version")?,
            from: usize::try_from(number("from")?.unwrap_or(0)).unwrap_or(usize::MAX),
        })
    }
}

pub(crate) fn told(ask: u64, went: &Result<FoundInside, NotInside>) -> Value {
    let found = match went {
        Ok(found) => found,
        Err(no) => {
            let mut refused = messages::plain(ask, &no.wrong, no.fix);
            refused["why"] = no.why.into();
            if let Some(versions) = &no.versions {
                refused["versions"] = rows(versions);
            }
            return refused;
        }
    };
    let sounds = found.sounds.iter().map(|one| {
        let mut sound = json!({"sound": one.number, "name": one.name, "length": one.length});
        if one.is_missing {
            sound["missing"] = true.into();
        }
        sound
    });
    let sounds: Vec<Value> = sounds.collect();
    json!({
        "is": "inside",
        "ask": ask,
        "sounds": sounds,
        "all": found.all,
        "versions": rows(&found.versions),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(name: &str) -> Value {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
        serde_json::from_str(&text.expect(name)).expect(name)
    }

    #[test]
    fn what_goes_over_it_is_as_in_the_examples() {
        let read = |ask: &Value| WantsInside::read(ask.as_object().unwrap());
        let plain = WantsInside {
            song: 12,
            version: None,
            from: 0,
        };
        assert_eq!(read(&example("window-inside")), Some(plain));
        let second = WantsInside {
            version: Some(2),
            from: 200,
            ..plain
        };
        assert_eq!(read(&example("window-inside-version")), Some(second));
        for (field, wrong) in [
            ("song", json!("12")),
            ("version", json!(-1)),
            ("version", Value::Null),
            ("from", json!("all")),
        ] {
            let mut ask = example("window-inside");
            ask[field] = wrong;
            assert_eq!(read(&ask), None, "{ask}");
        }
        assert_eq!(read(&json!({"is": "inside", "ask": 1})), None);

        let row = |version, name: Option<&str>, date, by: &str| VersionRow {
            version,
            name: name.map(String::from),
            date,
            by: by.into(),
            cant: None,
        };
        let sound = |number, name: &str, length, is_missing| SoundInSong {
            number,
            name: name.into(),
            length,
            is_missing,
        };
        let first = row(1, None, 1_798_710_600_000, "You");
        let found = FoundInside {
            sounds: vec![
                sound(61, "Kick", 0.75, false),
                sound(62, "Rain on the roof", 84.5, true),
            ],
            all: 2,
            versions: vec![
                row(2, Some("Warmer bass"), 1_798_802_400_000, "Moss"),
                first.clone(),
            ],
        };
        assert_eq!(told(10, &Ok(found)), example("dawai-inside"));
        let no = NotInside {
            wrong: "“Rain” is damaged, so dawai can't read it. Nothing in its folder was changed."
                .into(),
            fix: None,
            why: "damaged",
            versions: Some(vec![first]),
        };
        assert_eq!(told(10, &Err(no)), example("dawai-refused-inside"));
        let no = told(3, &Err(NotInside::failed()));
        assert_eq!((&no["why"], no.get("versions")), (&json!("failed"), None));
    }
}

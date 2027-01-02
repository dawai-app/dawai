//! What every window is told once, as it happens, and never again: that the song was saved under another name, or that it became one of
//! its versions. It's in no whole song, so a window that comes later hears nothing of what's long past.
use serde_json::json;
use song::Who;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Once {
    /// The song goes on under another name, and the one before stays as it was.
    SavedAs {
        by: Who,
        /// What it's called now.
        name: String,
        /// The number of the one before, and what it's called in the list of songs.
        before: (u64, String),
        /// What couldn't be brought along, by name.
        left_out: Vec<String>,
    },
    VersionOpened {
        /// The one to undo.
        change: u64,
        by: Who,
        version: u64,
        /// What the version was called then.
        name: Option<String>,
        /// The version that the work until then became, if it was in none.
        made: Option<u64>,
    },
}

/// As messages.ts has it.
pub(crate) fn told(once: &Once) -> Vec<u8> {
    let said = match once {
        Once::SavedAs {
            by,
            name,
            before: (song, was),
            left_out,
        } => {
            let before = json!({"song": song, "name": was});
            let mut said = json!({"is": "saved_as", "by": by.id(), "name": name, "before": before});
            if !left_out.is_empty() {
                said["left_out"] = left_out.clone().into();
            }
            said
        }
        Once::VersionOpened {
            change,
            by,
            version,
            name,
            made,
        } => {
            let mut said = json!({"is": "version_opened", "change": change, "by": by.id(), "version": version});
            if let Some(name) = name {
                said["name"] = name.as_str().into();
            }
            if let Some(made) = made {
                said["made_version"] = (*made).into();
            }
            said
        }
    };
    said.to_string().into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    #[test]
    fn both_are_as_their_examples() {
        let example = |name: &str| {
            let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
            let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
            serde_json::from_str::<Json>(&text.expect(name)).expect(name)
        };
        let saved = Once::SavedAs {
            by: Who::new("a7"),
            name: "Dusk".into(),
            before: (1, "Rain song".into()),
            left_out: vec!["rain.wav".into(), "Version 3".into()],
        };
        let opened = Once::VersionOpened {
            change: 431,
            by: Who::new("a7"),
            version: 2,
            name: Some("Warmer bass".into()),
            made: Some(5),
        };
        for (once, name) in [(saved, "dawai-saved_as"), (opened, "dawai-version_opened")] {
            let said: Json = serde_json::from_slice(&told(&once)).expect("it's JSON");
            assert_eq!(said, example(name));
        }
    }
}

//! The song's versions, as a window is told of them and asks for them. Whoever has the song waits for the disk elsewhere: a
//! window's request goes the way of [`OfSongs`](crate::OfSongs).
use serde_json::{Map, Value as Json, json};
use song::saving::CantUse;

/// What a window is told of all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VersionsNow {
    /// Newest first.
    pub all: Vec<VersionRow>,
    /// The one that the song is on, and whether it has changed since.
    pub on: Option<(u64, bool)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionRow {
    pub version: u64,
    pub name: Option<String>,
    /// In milliseconds since 1970, and 0 if it can't be read.
    pub date: i64,
    /// What whoever made it is called, and nothing if that isn't known. The person at this Mac is "You".
    pub by: String,
    pub cant: Option<CantUse>,
}

/// What a window wants of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfVersions {
    /// One of the song as it is when it's asked, with this name.
    New(Option<String>),
    Name(u64, String),
    /// The song becomes what's in this one.
    Open(u64),
}

impl OfVersions {
    /// `None` if it's about something else.
    pub(crate) fn read(
        is: &str,
        ask: &Map<String, Json>,
    ) -> Option<Result<OfVersions, &'static str>> {
        let name = || ask.get("name").and_then(Json::as_str).map(String::from);
        match is {
            "new_version" => Some(match (ask.contains_key("name"), name()) {
                (true, None) => Err("a version's name is text"),
                (_, name) => Ok(OfVersions::New(name)),
            }),
            "open_version" => {
                let version = ask.get("version").and_then(Json::as_u64);
                let wants = version.map(OfVersions::Open);
                Some(wants.ok_or("it doesn't say which version"))
            }
            "name_version" => {
                let version = ask.get("version").and_then(Json::as_u64);
                let both = version.zip(name());
                let wants = both.map(|(version, name)| OfVersions::Name(version, name));
                Some(wants.ok_or("it doesn't say which version, or its name"))
            }
            _ => None,
        }
    }
}

/// The message with all of them.
pub(crate) fn told(now: &VersionsNow) -> Json {
    let mut said = json!({"is": "versions", "versions": rows(&now.all)});
    if let Some((version, changed)) = now.on {
        said["on"] = json!({"version": version, "changed": changed});
    }
    said
}

/// Each as messages.ts has it.
pub(crate) fn rows(all: &[VersionRow]) -> Json {
    let each = all.iter().map(|one| {
        let mut row = json!({"version": one.version, "date": one.date, "by": one.by});
        if let Some(name) = &one.name {
            row["name"] = name.as_str().into();
        }
        match one.cant {
            Some(CantUse::Damaged) => row["cant"] = "damaged".into(),
            Some(CantUse::Newer) => row["cant"] = "newer".into(),
            None => {}
        }
        row
    });
    each.collect::<Vec<_>>().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::Answer;
    use crate::songs::{OfSongs, SongsWent};

    fn example(name: &str) -> Json {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
        serde_json::from_str(&text.expect(name)).expect(name)
    }

    #[test]
    fn what_goes_over_it_is_as_in_the_examples() {
        let row = |version, name: Option<&str>, date, by: &str, cant| VersionRow {
            version,
            name: name.map(String::from),
            date,
            by: by.into(),
            cant,
        };
        let now = VersionsNow {
            all: vec![
                row(
                    3,
                    Some("Chorus with strings"),
                    1_798_811_100_000,
                    "You",
                    None,
                ),
                row(2, None, 1_798_802_400_000, "Moss", None),
                row(1, None, 1_798_710_600_000, "You", Some(CantUse::Newer)),
            ],
            on: Some((3, true)),
        };
        assert_eq!(told(&now), example("dawai-versions"));

        let answer = |ask, went| {
            let text = Answer::songs(ask, &went).text();
            serde_json::from_slice::<Json>(&text).unwrap()
        };
        let same = SongsWent::Version {
            version: 4,
            same: true,
        };
        assert_eq!(answer(31, same), example("dawai-answer-version"));
        let opened = SongsWent::OpenedVersion {
            change: 128,
            made: Some(5),
        };
        assert_eq!(answer(33, opened), example("dawai-answer-opened"));
        let new = SongsWent::Version {
            version: 5,
            same: false,
        };
        assert!(answer(1, new).get("same").is_none());

        let read = |ask: &Json| OfSongs::read(ask.as_object().unwrap());
        for (name, wants) in [
            (
                "window-new_version",
                OfVersions::New(Some("Warmer bass".into())),
            ),
            (
                "window-name_version",
                OfVersions::Name(3, "Chorus with strings".into()),
            ),
            ("window-open_version", OfVersions::Open(2)),
        ] {
            let wants = OfSongs::Versions(wants);
            assert_eq!(read(&example(name)), Some(Ok(wants)), "{name}");
        }
        let plain = read(&json!({"is": "new_version", "ask": 1}));
        assert_eq!(plain, Some(Ok(OfSongs::Versions(OfVersions::New(None)))));
        for wrong in [
            json!({"is": "new_version", "ask": 1, "name": 4}),
            json!({"is": "name_version", "ask": 1, "name": "Warm"}),
            json!({"is": "name_version", "ask": 1, "version": 4}),
            json!({"is": "open_version", "ask": 1}),
        ] {
            assert!(matches!(read(&wrong), Some(Err(_))), "{wrong}");
        }
    }
}

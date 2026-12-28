//! The racks that are saved for every song, as a window is told of them and asks for them. They belong to no song. Whoever has them
//! waits for the disk elsewhere: a window's request goes the way of [`OfSongs`](crate::OfSongs).
use crate::NotTaken;
use serde_json::{Value as Json, json};
use song::saving::SavedRack;
use song::{Id, RackSort, StayedBehind};
use std::sync::Arc;

/// What a window is told of all of them.
#[derive(Clone, Debug, PartialEq)]
pub enum RacksNow {
    /// They haven't been read yet.
    Reading,
    /// They couldn't be, and this is why, for a person.
    Cant(String),
    /// In the order they were saved.
    Read(Vec<Arc<SavedRow>>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedRow {
    /// Its own for good.
    pub number: u64,
    pub name: String,
    /// What the agent was called that saved it, if it's one.
    pub by: Option<String>,
    /// What it is, and the names of what's in it, in the order of the sound.
    pub has: Result<(RackSort, Vec<String>), CantUse>,
}

/// Why one can only be removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CantUse {
    Newer,
    Unreadable,
}

/// What a window wants done to them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfRacks {
    /// This one of the song that's open, as it is when it's asked.
    Save(Id),
    Remove(u64),
    /// One that was removed or replaced.
    BringBack(u64),
    Rename(u64, String),
    /// `new` gets the name of `old`, which goes.
    Replace {
        new: u64,
        old: u64,
    },
}

/// What came of saving one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RackSaved {
    pub number: u64,
    /// The name it got.
    pub name: String,
    /// The one that has the name it would have had.
    pub beside: Option<u64>,
    pub without: Vec<StayedBehind>,
}

/// One that has come into the song's folder with its recordings, for an edit to use.
#[derive(Clone)]
pub struct BroughtRack {
    pub number: u64,
    pub rack: Arc<SavedRack>,
    pub instead: Option<Instead>,
}

/// What a rack is to take the place of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instead {
    /// All that makes this track's sound.
    pub track: Id,
    /// By how many dB it has to be turned down, so that it's no louder than that. Nothing if it couldn't be measured.
    pub lower: Option<f64>,
}

/// Has a saved rack come into the song, on the thread of its connection. What it brought is gone when that ends, unless an edit
/// used it.
pub trait BringsRack: Send {
    /// Waits for the disk, and asks now and then whether it's still wanted. Once this is done,
    /// [`Dawai::brought`](crate::Dawai::brought) has it.
    fn brings(&mut self, is_wanted: &dyn Fn() -> bool) -> Result<(), NotTaken>;
}

pub(crate) fn told(now: &RacksNow) -> Json {
    let all = match now {
        RacksNow::Reading => return json!({"how": "reading"}),
        RacksNow::Cant(why) => {
            let wrong = format!("Your saved racks can't be read: {why}");
            return json!({"how": "cant", "wrong": wrong, "fix": "Quit dawai and open it again"});
        }
        RacksNow::Read(all) => all,
    };
    let each = all.iter().map(|one| {
        let mut row = json!({"saved": one.number, "name": one.name});
        if let Some(by) = &one.by {
            row["by"] = by.as_str().into();
        }
        match &one.has {
            Ok((sort, holds)) => {
                row["sort"] = sort.word().into();
                row["holds"] = holds.clone().into();
            }
            Err(CantUse::Newer) => row["wrong"] = "newer".into(),
            Err(CantUse::Unreadable) => row["wrong"] = "unreadable".into(),
        }
        row
    });
    json!({"how": "read", "racks": each.collect::<Vec<_>>()})
}

/// The answer to saving one.
pub(crate) fn saved(ask: u64, went: &RackSaved) -> Json {
    let mut saved = json!({"is": "answer", "ask": ask, "saved": went.number, "name": went.name});
    if let Some(beside) = went.beside {
        saved["beside"] = beside.into();
    }
    if !went.without.is_empty() {
        let each = went.without.iter();
        let each = each.map(|one| json!({"is": one.is.word(), "name": one.name}));
        saved["without"] = each.collect::<Vec<_>>().into();
    }
    saved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::songs::OfSongs;
    use song::{Kind, StaysBehind};

    fn example(name: &str) -> Json {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/messages");
        let text = std::fs::read_to_string(format!("{folder}/{name}.json"));
        serde_json::from_str(&text.expect(name)).expect(name)
    }

    #[test]
    fn what_goes_over_it_is_as_in_the_examples() {
        let row = |number, name: &str, by: Option<&str>, has| {
            Arc::new(SavedRow {
                number,
                name: name.into(),
                by: by.map(String::from),
                has,
            })
        };
        let has = |sort, holds: &[&str]| {
            let holds = holds.iter().map(|name| name.to_string());
            Ok((sort, holds.collect()))
        };
        let all = vec![
            row(
                3,
                "Growl",
                None,
                has(RackSort::Instrument, &["Saw", "Filter", "Echo"]),
            ),
            row(
                4,
                "Wide echo",
                Some("Moss"),
                has(RackSort::Effect, &["Delay", "Width"]),
            ),
            row(5, "Wobble", None, has(RackSort::Control, &["LFO", "Speed"])),
            row(8, "Choir", None, Err(CantUse::Newer)),
            row(9, "", None, Err(CantUse::Unreadable)),
        ];
        for (now, name) in [
            (RacksNow::Read(all), "dawai-racks"),
            (RacksNow::Reading, "dawai-racks-reading"),
            (
                RacksNow::Cant("permission denied".into()),
                "dawai-racks-cant",
            ),
        ] {
            let said = json!({"is": "racks", "racks": told(&now)});
            assert_eq!(said, example(name), "{name}");
        }

        let mut went = RackSaved {
            number: 3,
            name: "Growl".into(),
            beside: None,
            without: vec![],
        };
        assert_eq!(saved(30, &went), example("dawai-answer-saved"));
        (went.number, went.name, went.beside) = (7, "Growl 2".into(), Some(3));
        let left = [
            (StaysBehind::Sidechain, "Kick"),
            (StaysBehind::Control, "Energy"),
        ];
        let left = left.map(|(is, name)| StayedBehind {
            is,
            id: Id::new(Kind::Track, 2),
            name: name.into(),
        });
        went.without = left.into();
        assert_eq!(saved(30, &went), example("dawai-answer-saved-beside"));

        let rack = Id::new(Kind::Rack, 1);
        for (name, wants) in [
            ("window-save_rack", OfRacks::Save(rack)),
            ("window-remove_rack", OfRacks::Remove(3)),
            ("window-bring_back_rack", OfRacks::BringBack(3)),
            ("window-rename_rack", OfRacks::Rename(7, "Growl low".into())),
            ("window-replace_rack", OfRacks::Replace { new: 7, old: 3 }),
        ] {
            let ask = example(name);
            let read = OfSongs::read(ask.as_object().unwrap());
            assert_eq!(read, Some(Ok(OfSongs::Racks(wants))), "{name}");
        }
        for wrong in [
            json!({"is": "save_rack", "ask": 1, "id": "t1"}),
            json!({"is": "rename_rack", "ask": 1, "saved": 3}),
            json!({"is": "replace_rack", "ask": 1, "saved": 3}),
        ] {
            let read = OfSongs::read(wrong.as_object().unwrap());
            assert!(matches!(read, Some(Err(_))), "{read:?}");
        }
    }
}

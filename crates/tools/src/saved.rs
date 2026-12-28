//! The racks that are saved for every song, as agents find them. Whoever has them hands over the list that's in memory, so
//! nothing here waits for a disk. An agent can only add one to the song: saving, renaming and removing are a person's, in a window.
//!
//! **A name can hold anything,** and so can those of the devices in a rack. They stand in quotes or go through [`from_outside`],
//! and are cut to a length.
use crate::about::{capital, few, from_outside, shortened};
use crate::find::folders::in_quotes;
use crate::places::plain;
use crate::{Imported, Refusal};
use serde_json::Value;
use song::saving::SavedRack;
use song::{Id, Kind, Nodes, RackSort, Step};
use stage::Item;
use std::fmt::Write;
use std::sync::Arc;

/// The most names in a refusal, and characters of a device's name.
const NAMES: usize = 10;
const DEVICE: usize = 40;

/// What's known of them.
#[derive(Clone, Debug, Default)]
pub enum SavedRacks {
    /// This dawai keeps none.
    #[default]
    Nowhere,
    /// Dawai has just started, and is reading them.
    Reading,
    /// Why they can't be read.
    Cant(String),
    Read(Vec<Saved>),
}

#[derive(Clone, Debug)]
pub struct Saved {
    /// Its own for good.
    pub number: u64,
    /// Empty if nobody can tell.
    pub name: String,
    pub rack: Result<Arc<SavedRack>, CantUse>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CantUse {
    /// It's from a newer dawai.
    Newer,
    Damaged,
}

/// The track whose sound a rack is to take the place of.
pub struct InPlaceOf {
    pub track: Id,
    /// What the edit has done by then. It's to be no louder than the sound that's there after these.
    pub before: Vec<Step>,
}

/// One that's ready to go into the song.
pub struct RackHere {
    pub rack: Arc<SavedRack>,
    /// Its recordings, in the song's folder.
    pub new: Vec<Imported>,
    /// By how many dB it goes down to be no louder than the sound whose place it takes. Nothing if that sound, or this, gave
    /// nothing to measure.
    pub lower: Option<f64>,
}

/// Brings one in. It waits for the disk, so never on the thread that has the song. It asks now and then whether it's still wanted.
pub type BringsRack = Box<dyn FnOnce(&dyn Fn() -> bool) -> Result<RackHere, Refusal> + Send>;

/// A rack's name in a sentence.
pub(crate) fn called(name: &str) -> String {
    match name.trim().is_empty() {
        true => "a rack without a name".into(),
        false => in_quotes(name),
    }
}

pub(crate) fn has_samples(rack: &SavedRack) -> bool {
    let mut all = rack.records().iter();
    all.any(|(id, _)| id.kind() == Kind::Sample)
}

impl Saved {
    pub(crate) fn usable(&self) -> Result<&Arc<SavedRack>, Refusal> {
        let name = called(&self.name);
        self.rack.as_ref().map_err(|why| match why {
            CantUse::Newer => Refusal::new(
                capital(&format!("{name} was saved by a newer dawai")),
                "Ask the person to update dawai, or use another",
            ),
            CantUse::Damaged => Refusal::new(
                format!("The file of {name} is damaged"),
                "Use another, or ask the person to save it again from a song that has it",
            ),
        })
    }

    /// `an effect, with Tone and Drive in it`.
    fn about(&self, nodes: &Nodes) -> String {
        let rack = match &self.rack {
            Ok(rack) => rack,
            Err(CantUse::Newer) => {
                return "saved by a newer dawai, so it can't be used here".into();
            }
            Err(CantUse::Damaged) => return "its file is damaged, so it can't be used".into(),
        };
        let (sort, holds) = rack.about(nodes);
        let sort = match sort {
            RackSort::Instrument => "an instrument",
            RackSort::Effect => "an effect",
            RackSort::Control => "only controls",
        };
        let holds = holds.into_iter();
        let holds = holds.map(|name| shortened(&from_outside(name), DEVICE));
        format!("{sort}, with {} in it", few(&holds.collect::<Vec<_>>()))
    }

    fn id(&self) -> String {
        Item::saved_rack(self.number, &self.name, "").id
    }
}

impl SavedRacks {
    fn all(&self) -> &[Saved] {
        match self {
            SavedRacks::Read(all) => all,
            _ => &[],
        }
    }

    /// What a step has in `saved` for this one: its name, or its number if the name doesn't say which it is.
    pub(crate) fn as_asked(&self, one: &Saved) -> String {
        let name = in_quotes(&one.name);
        // What's shown of a name can be less than there is.
        let is_whole = name == Value::from(one.name.as_str()).to_string();
        match self.needs_its_number(one) || !is_whole {
            true => one.number.to_string(),
            false => name,
        }
    }

    /// Whether others have this name too, or it has none.
    fn needs_its_number(&self, one: &Saved) -> bool {
        let same = |other: &&Saved| plain(&other.name) == plain(&one.name);
        one.name.trim().is_empty() || self.all().iter().filter(same).count() > 1
    }

    /// The one that a step means: by its number, or by its whole name, whatever is in that.
    pub(crate) fn find(&self, asked: &Value, nodes: &Nodes) -> Result<&Saved, Refusal> {
        let all = match self {
            SavedRacks::Read(all) => all,
            SavedRacks::Nowhere => {
                let fix = "Build it from nodes instead";
                return Err(Refusal::new("This dawai has no saved racks", fix));
            }
            SavedRacks::Reading => {
                let wrong = "The saved racks haven't been read yet";
                return Err(Refusal::new(wrong, "Try again in a moment"));
            }
            SavedRacks::Cant(why) => {
                let wrong = format!("The saved racks can't be read: {why}");
                return Err(Refusal::new(wrong, "Ask the person to look at the disk"));
            }
        };
        if let Value::Number(number) = asked {
            let found = all.iter().find(|one| number.as_u64() == Some(one.number));
            let wrong = format!("No saved rack has the number {number}");
            return found.ok_or_else(|| Refusal::new(wrong, self.names()));
        }
        let Some(name) = asked.as_str() else {
            let fix = "Use the name of a saved rack, or its number";
            return Err(Refusal::new("\"saved\" is neither text nor a number", fix));
        };
        let named = |is: &dyn Fn(&str) -> bool| -> Vec<&Saved> {
            all.iter().filter(|one| is(&one.name)).collect()
        };
        let mut found = named(&|its| its == name && !its.trim().is_empty());
        if found.len() != 1 {
            found = named(&|its| !its.trim().is_empty() && plain(its) == plain(name));
        }
        match found[..] {
            [one] => Ok(one),
            [] => {
                let wrong = format!("There's no saved rack called {}", in_quotes(name));
                Err(Refusal::new(wrong, self.names()))
            }
            _ => {
                let each = found.iter().take(NAMES);
                let each =
                    each.map(|one| format!("\"saved\": {} ({})", one.number, one.about(nodes)));
                let each: Vec<String> = each.collect();
                Err(Refusal::new(
                    format!("{} saved racks are called {}", found.len(), in_quotes(name)),
                    format!("Use a number: {}", each.join(" or ")),
                ))
            }
        }
    }

    /// For whoever asked for one that isn't there.
    fn names(&self) -> String {
        let mut names: Vec<String> = self.all().iter().map(|one| called(&one.name)).collect();
        match names.pop() {
            None => "There are none. Only the person can save one, with \"Save to browser\" on a rack in dawai's window"
                .into(),
            Some(_) if names.len() >= NAMES => {
                "`find` with \"kind\": \"sound\" lists them all".into()
            }
            Some(last) if names.is_empty() => format!("The only one is {last}"),
            Some(last) => format!("Saved are {} and {last}", names.join(", ")),
        }
    }

    /// For the one search.
    pub(crate) fn items(&self, nodes: &Nodes) -> Vec<Item> {
        let items = self.all().iter().map(|one| {
            let mut about = one.about(nodes);
            if self.needs_its_number(one) {
                let _ = write!(about, ". Its number is {}", one.number);
            }
            Item::saved_rack(one.number, &one.name, &about)
        });
        items.collect()
    }

    /// All there is to say of the one that this item is, with the steps that use it.
    pub(crate) fn in_full(&self, item: &Item, nodes: &Nodes) -> Option<String> {
        let one = self.all().iter().find(|one| one.id() == item.id)?;
        let mut text = format!("{}, a saved rack: {}\n", called(&one.name), item.about);
        let Ok(rack) = &one.rack else {
            return Some(text);
        };
        let saved = self.as_asked(one);
        let add = format!("{{\"add\": \"rack\", \"saved\": {saved}, \"to\": \"bass\"}}");
        text += &match rack.about(nodes).0 {
            RackSort::Instrument => format!(
                "  In place of what makes a track's sound, and no louder: {{\"swap\": \"bass\", \"saved\": {saved}}}\n  \
                 Beside that, or on a track without a sound: {add}\n"
            ),
            RackSort::Effect => format!(
                "  Last on a track: {add}\n  \
                 Or behind a device: {{\"add\": \"rack\", \"saved\": {saved}, \"after\": \"bass/filter\"}}\n"
            ),
            RackSort::Control => format!("  On a track: {add}\n"),
        };
        Some(text)
    }

    /// Why none are listed, if there may be some.
    pub(crate) fn not_there(&self) -> String {
        match self {
            SavedRacks::Reading => {
                "The saved racks haven't been read yet: ask again in a moment.\n".into()
            }
            SavedRacks::Cant(why) => {
                format!(
                    "The saved racks can't be read: {why}. Ask the person to look at the disk.\n"
                )
            }
            SavedRacks::Nowhere | SavedRacks::Read(_) => String::new(),
        }
    }
}

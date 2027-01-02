//! The person at this Mac, by an id that's the same in every song and that nobody else has.
use crate::Kept;
use crate::bring_in::reason;
use crate::folder::Folder;
use serde_json::{Value, json};
use song::Who;
use song::saving::{self, CantOpen, Opened};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

/// Their id and name, in dawai's own folder.
pub const PERSON: &str = "person.json";
/// In that file, once the person has changed their name.
const RENAMED: &str = "renamed";
/// As many random bytes as an agent's id has.
const RANDOM: usize = 8;
/// As long as a window lets it be, in characters.
const LONGEST: usize = 80;

#[derive(Clone, Debug)]
pub struct You {
    pub who: Who,
    /// What they're called in someone else's dawai. Here it's "You".
    pub name: String,
    /// Where that's kept, if it is. Whoever changes the name has this for as long as that takes.
    kept: Option<Arc<Mutex<Kept>>>,
}

/// Why the name stays as it was, for a person.
pub(crate) enum NotRenamed {
    /// It can't be a name.
    Wrong(String),
    Couldnt(String),
}

impl You {
    /// The one this folder is of. The first time there's none yet, and it's on disk before anything is done with it.
    ///
    /// If it's there and can't be read, no new one is made: then all that they did in their songs would be someone else's.
    pub fn kept(folder: &Folder) -> Result<You, String> {
        let kept = folder.keeps(PERSON);
        let unread = |why: String| {
            format!(
                "it can't read {}, which says which changes in your songs are yours: {why}. Put a good copy of that file back, such as from a backup. Or move it away and open dawai again: then what you did in your songs until now counts as someone else's",
                kept.path().display()
            )
        };
        if let Some(read) = kept.read().map_err(|e| unread(e.to_string()))? {
            let you = You::read(&read).map_err(|why| unread(why.into()))?;
            return Ok(you.kept_in(kept));
        }
        let couldnt = |e| format!("it couldn't make an id for you in {PERSON}: {e}");
        let you = You {
            who: Who::new(&format!("p{}", tools::random(RANDOM).map_err(couldnt)?)),
            name: system::account_name().unwrap_or_else(|| "Someone".into()),
            kept: None,
        };
        let written = json!({"id": you.who.id(), "name": you.name});
        kept.write(&format!("{written:#}\n")).map_err(couldnt)?;
        Ok(you.kept_in(kept))
    }

    fn kept_in(self, kept: Kept) -> You {
        You {
            kept: Some(Arc::new(Mutex::new(kept))),
            ..self
        }
    }

    /// Gives them another name, and no other id. Once it's on disk, `then` has it, to put it in the song that's open, and only after
    /// that another name can come. It waits for the disk, so it isn't for the song's thread.
    pub(crate) fn rename(&self, name: &str, then: impl FnOnce(String)) -> Result<(), NotRenamed> {
        let name = name.trim();
        if name.is_empty() {
            return Err(NotRenamed::Wrong("Type a name.".into()));
        }
        if name.chars().count() > LONGEST || name.contains(char::is_control) {
            return Err(NotRenamed::Wrong(format!(
                "A name is up to {LONGEST} characters, on one line."
            )));
        }
        let kept = self.kept.as_ref().ok_or_else(|| {
            NotRenamed::Couldnt("This dawai doesn't keep your name, so it can't change it.".into())
        })?;
        let kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
        // As it is on disk now: `self` can be from before another window changed it.
        let has_it = || {
            let read = kept.read().ok().flatten();
            read.is_some_and(|read| You::read(&read).is_ok_and(|you| you.name == name))
        };
        if !has_it() {
            let written = json!({"id": self.who.id(), "name": name, RENAMED: true});
            // If only the last step failed, they have the name all the same.
            if let Err(e) = kept.write(&format!("{written:#}\n"))
                && !has_it()
            {
                return Err(NotRenamed::Couldnt(format!(
                    "dawai couldn't save it: {}.",
                    reason(&e)
                )));
            }
        }
        then(name.into());
        Ok(())
    }

    /// For a song that nobody keeps: it's never open anywhere else.
    pub fn nobody() -> You {
        You {
            who: Who::new(Who::ANY_PERSON),
            name: "You".into(),
            kept: None,
        }
    }

    fn read(saved: &[u8]) -> Result<You, &'static str> {
        let saved: Value = serde_json::from_slice(saved).map_err(|_| "it isn't JSON")?;
        let id = saved["id"].as_str().unwrap_or_default();
        let random = id.strip_prefix('p').unwrap_or_default();
        if random.len() != 2 * RANDOM || !random.bytes().all(|one| one.is_ascii_hexdigit()) {
            return Err("it has no id of a person");
        }
        let name = saved["name"].as_str().filter(|name| !name.is_empty());
        Ok(You {
            who: Who::new(id),
            name: name.ok_or("it has no name")?.into(),
            kept: None,
        })
    }
}

/// Opens the song in this folder. `person`: where [`PERSON`] is kept. Once they've changed their name, nothing with the old one
/// stays in the folder.
pub(crate) fn open_song(folder: &Path, person: &Kept) -> Result<Opened, CantOpen> {
    let read = person.read().ok().flatten();
    let said: Option<Value> = read.and_then(|read| serde_json::from_slice(&read).ok());
    let nodes = translator::nodes();
    match said.is_some_and(|said| said[RENAMED] == true) {
        true => saving::open_renamed(folder, nodes),
        false => saving::open(folder, nodes),
    }
}

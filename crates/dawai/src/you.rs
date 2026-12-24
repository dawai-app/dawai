//! The person at this Mac, by an id that's the same in every song and that nobody else has.
use crate::folder::Folder;
use serde_json::{Value, json};
use song::Who;

/// Their id and name, in dawai's own folder.
pub const PERSON: &str = "person.json";
/// As many random bytes as an agent's id has.
const RANDOM: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct You {
    pub who: Who,
    /// What they're called in someone else's dawai. Here it's "You".
    pub name: String,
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
            return You::read(&read).map_err(|why| unread(why.into()));
        }
        let couldnt = |e| format!("it couldn't make an id for you in {PERSON}: {e}");
        let you = You {
            who: Who::new(&format!("p{}", tools::random(RANDOM).map_err(couldnt)?)),
            name: mac::account_name().unwrap_or_else(|| "Someone".into()),
        };
        let written = json!({"id": you.who.id(), "name": you.name});
        kept.write(&format!("{written:#}\n")).map_err(couldnt)?;
        Ok(you)
    }

    /// For a song that nobody keeps: it's never open anywhere else.
    pub fn nobody() -> You {
        You {
            who: Who::new(Who::ANY_PERSON),
            name: "You".into(),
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
        })
    }
}

//! Why no other song is open, in words for an agent and for a person.
use super::{Missing, missing_lines};
use crate::Refusal;

/// Something the disk didn't do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cant {
    /// Exactly why.
    pub why: String,
    /// What everybody is told, if there are better words.
    pub said: Option<String>,
    /// Which sort of thing it is, if that's known.
    pub because: Option<Because>,
}

/// What's in the way of a song, or of a folder for one. A window can offer something for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Because {
    NotThere,
    /// The Mac has only a part of it, and the rest is in iCloud.
    OnlyOnline,
    /// Another dawai has it open.
    InUse,
    /// It's from a newer dawai.
    Newer,
    Damaged,
    /// The Mac doesn't let dawai in, or it's no place for songs.
    NotAllowed,
    Failed,
}

impl Cant {
    /// The same words for everybody.
    pub fn because(because: Because, why: &str) -> Cant {
        Cant {
            why: why.into(),
            said: None,
            because: Some(because),
        }
    }
}

impl From<String> for Cant {
    fn from(why: String) -> Cant {
        Cant {
            why,
            said: None,
            because: None,
        }
    }
}

/// How many songs of one name an agent is told.
const NAMED: usize = 10;

/// Why no other song is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    /// It can't be called that.
    Name(Refusal),
    NoName,
    Taken(String),
    /// And the folders that it can be in all the same.
    NoSong(String, Vec<Missing>),
    /// Those that can be meant, each so that it's clear.
    Several(Vec<String>),
    IsOpen(String),
    /// The song that's open isn't on the disk, and why.
    NotSaved(String),
    Cant(Cant),
    /// The original was changed while it was copied.
    Changed,
    /// This one is made, but then it couldn't be put in place of the open one.
    OnlyMade {
        made: String,
        open: String,
        no: Box<No>,
    },
    /// Whoever asked may not, or it's too late. It's in their own words.
    Theirs(Refusal),
}

impl From<Refusal> for No {
    fn from(refusal: Refusal) -> No {
        No::Theirs(refusal)
    }
}

impl No {
    /// With what to do instead.
    pub fn for_agents(self) -> Refusal {
        match self {
            No::Name(refusal) | No::Theirs(refusal) => refusal,
            No::NoName => bad_name("`name` is empty"),
            No::Taken(name) => Refusal::new(
                format!("There's already a song called {name:?}"),
                "Give another name",
            ),
            No::NoSong(name, missing) => {
                let lines = missing_lines(&missing).join(". ");
                let fix = match lines.is_empty() {
                    true => "{\"do\": \"list\"} has the names of all songs".into(),
                    false => format!("{lines}. {{\"do\": \"list\"}} has the names of all others"),
                };
                Refusal::new(format!("There's no song called {name:?}"), fix)
            }
            No::Several(names) => {
                let all = names.iter().take(NAMED);
                let mut all: Vec<String> = all.map(|name| format!("{name:?}")).collect();
                if names.len() > NAMED {
                    all.push(format!("{} more", names.len() - NAMED));
                }
                let names = all;
                let wrong = format!("More than one song is called that: {}", listed(&names));
                Refusal::new(wrong, "Write the one you mean exactly as it is here")
            }
            No::IsOpen(name) => Refusal::new(
                format!("{name:?} is open already"),
                "Nothing has to be done",
            ),
            No::NotSaved(why) => Refusal::new(
                format!(
                    "This song can't be saved now, so it stays open: {}",
                    why.trim_end_matches('.')
                ),
                "Tell the person. Nothing is lost while it's open",
            ),
            // The person's words say what can be done about it.
            No::Cant(Cant { why, said, .. }) => Refusal::new(
                a_sentence(said.as_ref().unwrap_or(&why)).trim_end_matches('.'),
                "The song that was open still is, and nothing in it has changed",
            ),
            No::Changed => Refusal::new(
                "The original was changed meanwhile, and the copy doesn't have that",
                "The original stays open. For a copy that has that too, make another one under a new name",
            ),
            No::OnlyMade { made: name, no, .. } => {
                let no = no.for_agents();
                Refusal::new(
                    format!("{name:?} is made, but it isn't open. {}", no.wrong),
                    format!(
                        "{}. To open {name:?} all the same, use {{\"do\": \"open\", \"name\": {name:?}}}",
                        no.fix
                    ),
                )
            }
        }
    }

    /// In whole sentences, and only what's wrong: the window shows what they can do. The words are chief-designer-1's (#1003).
    pub fn for_a_person(&self) -> String {
        let wrong = match self {
            No::Name(refusal) | No::Theirs(refusal) => refusal.wrong.clone(),
            No::NoName => "Give it a name".into(),
            No::Taken(name) => format!("There's already a song called “{name}”"),
            No::NoSong(name, _) => format!("There's no song called “{name}” any more"),
            No::Several(names) => {
                let names: Vec<String> = names.iter().map(|name| format!("“{name}”")).collect();
                format!("More than one song is called that: {}", listed(&names))
            }
            No::IsOpen(name) => format!("“{name}” is open already"),
            No::NotSaved(why) => not_saved("This song", why),
            No::Cant(Cant { why, said, .. }) => a_sentence(said.as_ref().unwrap_or(why)),
            No::Changed => {
                "The original was changed meanwhile, and the copy doesn't have that".into()
            }
            No::OnlyMade { made, open, no } => {
                let why = match &**no {
                    // "This song" would be the new one.
                    No::NotSaved(why) => not_saved(&format!("“{open}”"), why),
                    no => no.for_a_person(),
                };
                format!("“{made}” is made, but it isn't open. {why}")
            }
        };
        format!("{}.", wrong.trim_end_matches('.'))
    }

    /// What's in the way, if it's the disk and that's known.
    pub fn because(&self) -> Option<Because> {
        match self {
            No::Cant(cant) => cant.because,
            _ => None,
        }
    }

    /// Whether another name would help.
    pub fn is_about_the_name(&self) -> bool {
        matches!(self, No::Name(_) | No::NoName | No::Taken(_))
    }
}

fn not_saved(song: &str, why: &str) -> String {
    let why = a_sentence(why);
    format!("{song} can't be saved now, so it stays open. {why}")
}

pub(super) fn bad_name(wrong: &str) -> Refusal {
    Refusal::new(wrong, "Give a plain name, such as \"Rain 2\"")
}

/// dawai is never "Dawai".
pub(crate) fn a_sentence(text: &str) -> String {
    match text.starts_with("dawai") {
        true => text.into(),
        false => capital(text),
    }
}

pub(crate) fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// `Fern`, `Fern and Moss`, or `Fern, Moss and Juno`.
pub(crate) fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

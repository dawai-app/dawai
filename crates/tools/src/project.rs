//! `project`: which songs there are, and opening, making or copying one.
//!
//! It goes to and fro. On the song's thread it only looks and swaps. Listing, reading and copying are done between, on the
//! agent's own thread, so the music and everyone's edits go on. The last turn looks again at everything that may have changed
//! meanwhile, and only then puts the other song in place of this one.
use crate::mcp::Turns;
use crate::{Call, Refusal};
use serde_json::Value;
use song::Who;
use std::any::Any;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

mod export;
mod stems;
#[cfg(test)]
mod tests;

/// The most characters in a song's name, and the most bytes. A Mac takes 255 bytes for a file, and this gets an ending.
pub(crate) const LONGEST: usize = 80;
pub(crate) const MOST_BYTES: usize = 200;

/// How many characters of songs `list` names, so that what comes after them fits in a reply too.
const MOST_LISTED: usize = 6_000;

/// How often it looks whether the song is saved.
const LOOKS: Duration = Duration::from_millis(20);

/// How long before the reply has to be there it stops copying, or waiting for the disk.
const ENDS: Duration = Duration::from_secs(5);

/// Without the end, two agents could go on opening their own song in turns.
const LOOK_FIRST: &str = "Call `look` first, to see the song that's open now. If what you were doing belongs in the other song, tell the person, and don't open that one by yourself";

/// The person, as [`others`] calls them.
const PERSON: &str = "the person";

/// The songs there are. It touches the disk, so never on the song's thread.
pub trait Songs: Send {
    /// By name. Every song that has been open since dawai started is in it too, wherever it is.
    fn all(&self) -> Result<Vec<Listed>, String>;
    /// `at`: from [`all`](Self::all).
    fn opens(&self, at: &Path) -> Result<Other, String>;
    /// An empty one. It's refused if there's anything with that name.
    fn makes(&self, name: &str) -> Result<Other, String>;
    /// A copy of the one that's open. Asks `goes_on` now and then, and leaves nothing behind if that says no.
    fn copies(&self, name: &str, goes_on: &dyn Fn() -> bool) -> Result<Other, String>;
}

/// A song in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub at: PathBuf,
    pub is_open: bool,
}

/// A song that's ready to be put in place of the one that's open. Dropping it closes it again.
pub struct Other {
    /// What was wrong with it, in sentences.
    pub notes: Vec<String>,
    /// The newest change it has of the song it's a copy of.
    pub made_after: Option<u64>,
    /// Whoever made it knows what it is.
    pub song: Box<dyn Any + Send>,
}

/// What an agent is told that worked on the song before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherSong {
    /// The name of whoever opened it.
    pub by: String,
    pub before: String,
    pub now: String,
}

/// Whether everything that was done is on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    All,
    NotYet,
    /// And why, for as long as it can't.
    Cant(String),
}

/// What's left to do once another song is open. It waits for the disk. Gives what went wrong, in sentences.
pub type Closing = Box<dyn FnOnce() -> Vec<String> + Send>;

impl OtherSong {
    fn is_open(&self) -> String {
        let OtherSong { by, before, now } = self;
        format!(
            "{by} has opened another song, {now:?}, for everyone. Your edits are all in {before:?}, and any cue you had waiting there won't happen"
        )
    }

    /// Before what `look` says of the new one.
    pub(crate) fn said_first(&self) -> String {
        format!("{}. What follows is {:?}.\n\n", self.is_open(), self.now)
    }

    /// In place of what was asked for, which was about the one before.
    pub(crate) fn instead(&self) -> Refusal {
        let wrong = format!("{}. So this wasn't done", self.is_open());
        Refusal::new(wrong, LOOK_FIRST)
    }
}

/// The same for an agent that has been told already, or that opened it itself in another call.
pub(crate) fn another() -> Refusal {
    Refusal::new(
        "Another song was opened meanwhile, so this wasn't done",
        LOOK_FIRST,
    )
}

/// Whether an agent may give a file or a folder this name, such as a new song. Everything that makes one asks here.
pub fn check_name(name: &str) -> Result<(), Refusal> {
    let no = |wrong: &str| Err(Refusal::new(wrong, "Give a plain name, such as \"Rain 2\""));
    if name.trim().is_empty() {
        return no("`name` is empty");
    }
    if name.contains(['/', '\\', ':']) {
        return no("A name can't have /, \\ or : in it");
    }
    if name.chars().any(char::is_control) {
        return no("A name is one line of plain text");
    }
    if name.starts_with(['.', ' ']) || name.ends_with(['.', ' ']) {
        return no("A name can't begin or end with a dot or a space");
    }
    if name.chars().count() > LONGEST || name.len() > MOST_BYTES {
        return no(&format!("A name has {LONGEST} characters at most"));
    }
    Ok(())
}

/// Which song is to be open.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Open,
    New,
    Copy,
}

pub(crate) fn project(turns: &Turns) -> Result<String, Refusal> {
    let which = match turns.fields["do"].as_str().unwrap_or_default() {
        "open" => Which::Open,
        "new" => Which::New,
        "copy" => Which::Copy,
        "export" => return export::export(turns, false),
        "stems" => return export::export(turns, true),
        "cancel" => return export::cancel(turns),
        _ => return list(turns),
    };
    let name = turns.fields.get("name").and_then(Value::as_str);
    let name = name.ok_or_else(|| match which {
        Which::Open => Refusal::new(
            "`open` needs `name`, the song to open",
            "{\"do\": \"list\"} has their names",
        ),
        _ => Refusal::new("It needs `name`, for the new song", "Give it a name"),
    })?;
    if which != Which::Open {
        check_name(name)?;
    }

    // First whether it may be done at all, so that nothing is made for nothing.
    let songs = turns.turn(move |call| {
        may_swap(call)?;
        songs(call, which == Which::Copy)
    })??;
    let all = songs.all().map_err(cant)?;
    let before = all.iter().find(|one| one.is_open);
    let before = before.map_or("", |one| &one.name);
    let mut at = PathBuf::new();
    if which == Which::Open {
        let one = named(&all, name)?;
        if one.is_open {
            let wrong = format!("{:?} is open already", one.name);
            return Err(Refusal::new(wrong, "Nothing has to be done"));
        }
        at.clone_from(&one.at);
    } else if all.iter().any(|one| is_same(&one.name, name)) {
        let wrong = format!("There's already a song called {name:?}");
        return Err(Refusal::new(wrong, "Give another name"));
    }
    until_saved(turns)?;

    let made = match which {
        Which::Open => songs.opens(&at),
        Which::New => songs.makes(name),
        Which::Copy => songs.copies(name, &|| has_time(turns).is_ok()),
    };
    let other = made.map_err(cant)?;
    let mut notes = other.notes.clone();
    let (others, closing) = swap(turns, other).map_err(|no| match which {
        Which::Open => no,
        // It isn't taken away again: a whole song never is.
        _ => Refusal::new(
            format!("{name:?} is made, but it isn't open. {}", no.wrong),
            format!(
                "{}. To open {name:?} all the same, use {{\"do\": \"open\", \"name\": {name:?}}}",
                no.fix
            ),
        ),
    })?;
    notes.extend(closing());

    let what = match which {
        Which::Open => format!("{name:?} is open now."),
        Which::New => format!("{name:?} is made, and it's open now. It's empty."),
        Which::Copy => format!(
            "{name:?} is a copy of {before:?}, and it's open now. Nothing from before can be undone in it. The original still has it all."
        ),
    };
    let mut said = format!(
        "{what} It isn't playing, and it's silent until the person presses Play. `look` shows it.\nBefore it, {before:?} was open. Everything in it is saved."
    );
    if others.iter().any(|one| one != PERSON) {
        said += "\nAgents that were here are told in their next reply.";
    }
    for note in notes {
        said += &format!("\n{note}");
    }
    Ok(said)
}

fn list(turns: &Turns) -> Result<String, Refusal> {
    let (songs, exports) = turns.turn(|call| {
        let songs = songs(call, false)?;
        Ok::<_, Refusal>((songs, export::lines(call)))
    })??;
    let mut said = in_lines(&songs.all().map_err(cant)?);
    for line in exports {
        said = said + "\n" + &line;
    }
    Ok(said)
}

fn in_lines(all: &[Listed]) -> String {
    let mut lines: Vec<String> = vec!["Songs:".into()];
    let mut room = MOST_LISTED;
    for one in all {
        // The open one is always there, however many there are.
        if one.is_open {
            lines.push(format!("{} (open)", one.name));
            continue;
        }
        // Once one doesn't fit none after it is named, so that what's left out is all at the end.
        room = room.saturating_sub(one.name.chars().count() + 1);
        if room > 0 {
            lines.push(one.name.clone());
        }
    }
    let more = all.len() + 1 - lines.len();
    if more > 0 {
        lines.push(format!(
            "And {more} more. `open` takes those by their names too."
        ));
    }
    lines.join("\n")
}

fn songs(call: &mut Call, copies: bool) -> Result<Box<dyn Songs>, Refusal> {
    call.dawai.songs(copies).map_err(cant)
}

fn cant(why: String) -> Refusal {
    let why = match why.starts_with("dawai") {
        true => why,
        false => capital(&why),
    };
    let fix = "The song that was open still is, and nothing in it has changed";
    Refusal::new(why.trim_end_matches('.'), fix)
}

/// The one with this name. Capitals only matter if that tells two apart.
fn named<'a>(all: &'a [Listed], name: &str) -> Result<&'a Listed, Refusal> {
    if let Some(one) = all.iter().find(|one| one.name == name) {
        return Ok(one);
    }
    let same: Vec<&Listed> = all.iter().filter(|one| is_same(&one.name, name)).collect();
    match same[..] {
        [one] => Ok(one),
        [] => Err(Refusal::new(
            format!("There's no song called {name:?}"),
            "{\"do\": \"list\"} has the names of all songs",
        )),
        _ => {
            let names: Vec<String> = same.iter().map(|one| format!("{:?}", one.name)).collect();
            let wrong = format!("More than one song is called that: {}", listed(&names));
            Err(Refusal::new(wrong, "Write its capitals as they are"))
        }
    }
}

fn is_same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `Fern`, `Fern and Moss`, or `Fern, Moss and Juno`.
fn listed(all: &[String]) -> String {
    match all {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// Who else is here: a person with the window open, or an agent that called lately or has something waiting.
fn others(call: &Call) -> Vec<String> {
    let mut others = vec![];
    if call.dawai.is_person_here() {
        others.push(PERSON.to_string());
    }
    let here = call.here.iter().filter(|name| *name != call.name);
    others.extend(here.cloned());
    let waiting = call.dawai.stage().waiting().into_iter();
    let mut waiting: Vec<Who> = waiting.map(|one| one.who).collect();
    // The person is named above, if they're here.
    let people = call.dawai.people();
    waiting
        .retain(|who| who != call.by && !people.iter().any(|one| one.is_person && one.who == *who));
    for who in waiting {
        let name = call.name_of(&who);
        if !others.contains(&name) {
            others.push(name);
        }
    }
    others
}

/// Whether this agent may have another song opened now. Gives who else is here.
fn may_swap(call: &Call) -> Result<Vec<String>, Refusal> {
    // Also with `anyway`, or the music would stop on whoever is listening.
    if call.dawai.playback().is_playing && call.dawai.is_wanted() {
        return Err(Refusal::new(
            "The person is listening to this song, and it would stop",
            "Ask them to press Pause first",
        ));
    }
    let others = others(call);
    let anyway = call.fields.get("anyway").and_then(Value::as_bool);
    if others.is_empty() || anyway == Some(true) {
        return Ok(others);
    }
    let (are, them) = match others.len() {
        1 => ("is", "them too"),
        _ => ("are", "all of them"),
    };
    let who = capital(&listed(&others));
    Err(Refusal::new(
        format!("{who} {are} here, and the other song would open for {them}"),
        "If the person asked you for this, add \"anyway\": true. Otherwise ask them first",
    ))
}

fn not_saved(why: &str) -> Refusal {
    let why = why.trim_end_matches('.');
    Refusal::new(
        format!("This song can't be saved now, so it stays open: {why}"),
        "Tell the person. Nothing is lost while it's open",
    )
}

fn has_time(turns: &Turns) -> Result<(), Refusal> {
    turns.goes_on()?;
    match Instant::now() + ENDS < turns.until {
        true => Ok(()),
        false => Err(not_saved("the disk is too slow")),
    }
}

/// Before anything is made. It's looked at again when the other song is ready.
fn until_saved(turns: &Turns) -> Result<(), Refusal> {
    loop {
        match turns.turn(|call| call.dawai.saved())? {
            Saved::All => return Ok(()),
            Saved::NotYet => has_time(turns)?,
            Saved::Cant(why) => return Err(not_saved(&why)),
        }
        sleep(LOOKS);
    }
}

/// What came of one turn.
enum Went {
    /// With who else was here.
    Swapped(Vec<String>, Closing),
    /// Something isn't on the disk yet. This is the other song again.
    NotYet(Other),
    /// The other song is closed again, which waits for the disk, so it goes back too.
    No(Refusal, Other),
}

/// Everything is looked at and done in one turn, so nobody can change anything between.
fn swap(turns: &Turns, mut other: Other) -> Result<(Vec<String>, Closing), Refusal> {
    loop {
        let went = turns.turn(move |call| {
            let others = match may_swap(call) {
                Ok(others) => others,
                Err(no) => return Went::No(no, other),
            };
            match call.dawai.saved() {
                Saved::All => {}
                Saved::NotYet => return Went::NotYet(other),
                Saved::Cant(why) => return Went::No(not_saved(&why), other),
            }
            let newest = call.dawai.stage().song().since(0).next_back();
            let newest = newest.map_or(0, |change| change.number);
            if other.made_after.is_some_and(|after| after != newest) {
                let no = Refusal::new(
                    "The original was changed meanwhile, and the copy doesn't have that",
                    "The original stays open. For a copy that has that too, make another one under a new name",
                );
                return Went::No(no, other);
            }
            let closing = call.dawai.opens(other, call.by, call.name);
            Went::Swapped(others, closing)
        })?;
        match went {
            Went::Swapped(others, closing) => return Ok((others, closing)),
            Went::NotYet(again) => other = again,
            Went::No(no, other) => {
                drop(other);
                return Err(no);
            }
        }
        has_time(turns)?;
        sleep(LOOKS);
    }
}

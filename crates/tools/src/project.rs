//! `project`: which songs there are, and opening, making or copying one. Also exporting it, and saving a rack of it.
//!
//! The rules are in `songs`, because they're the person's too. Here is when an agent may do it, and what it's told.
use crate::mcp::Turns;
use crate::songs::{Asks, No, Which, capital, list_songs, listed, open_another};
use crate::{Call, Listed, Refusal};
use serde_json::Value;
use song::Who;
use std::time::Instant;

mod export;
mod save_rack;
mod stems;
#[cfg(test)]
mod tests;
mod version;

pub use export::{NoExport, WantsExport, begin_export};
pub use save_rack::{RackSaved, SavesRack};

/// How many characters of songs `list` names, so that what comes after them fits in a reply too.
const MOST_LISTED: usize = 6_000;

/// Without the end, two agents could go on opening their own song in turns.
const LOOK_FIRST: &str = "Call `look` first, to see the song that's open now. If what you were doing belongs in the other song, tell the person, and don't open that one by yourself";

/// The person, as [`others`] calls them.
const PERSON: &str = "the person";

/// What an agent is told that worked on the song before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherSong {
    /// The name of whoever opened it.
    pub by: String,
    pub before: String,
    pub now: String,
}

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

impl Asks for Turns<'_> {
    fn turn<T: Send + 'static>(
        &self,
        run: impl FnOnce(&mut Call) -> T + Send + 'static,
    ) -> Result<T, Refusal> {
        self.turn(run)
    }

    fn goes_on(&self) -> Result<(), Refusal> {
        self.goes_on()
    }

    fn until(&self) -> Instant {
        self.until
    }

    fn may(call: &Call) -> Result<Vec<String>, Refusal> {
        may_swap(call)
    }
}

pub(crate) fn project(turns: &Turns) -> Result<String, Refusal> {
    let which = match turns.fields["do"].as_str().unwrap_or_default() {
        "open" => Which::Open,
        "new" => Which::New,
        "copy" => Which::Copy,
        "export" => return export::export(turns, false),
        "stems" => return export::export(turns, true),
        "cancel" => return export::cancel(turns),
        "save rack" => return save_rack::save_rack(turns),
        "version" => return version::version(turns),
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
    let went = open_another(turns, which, name).map_err(No::for_agents)?;

    let before = &went.before;
    let what = match which {
        Which::Open => format!("{name:?} is open now."),
        Which::New => format!("{name:?} is made, and it's open now. It's empty."),
        Which::Copy => format!(
            "{name:?} is a copy of {before:?}, and it's open now. Nothing from before can be undone in it. The original still has it all."
        ),
    };
    let mut said = format!(
        "{what} It isn't playing. `look` shows it.\nBefore it, {before:?} was open. Everything in it is saved."
    );
    if went.others.iter().any(|one| one != PERSON) {
        said += "\nAgents that were here are told in their next reply.";
    }
    for note in went.notes.iter().chain(&went.closing) {
        said += &format!("\n{note}");
    }
    Ok(said)
}

fn list(turns: &Turns) -> Result<String, Refusal> {
    let songs = list_songs(turns).map_err(No::for_agents)?;
    let exports = turns.turn(export::lines)?;
    let mut said = in_lines(&songs);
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
    if call.dawai.playback().is_playing {
        return Err(Refusal::new(
            "This song is playing, and it would stop",
            "Ask the person first. If they agree, stop it with `cue` and {\"stop\": true}, and then try again",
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

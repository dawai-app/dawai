//! `project`: which songs there are, and opening, making, copying or renaming one. Also exporting it, and saving a rack of it.
//!
//! The rules are in `songs`, because they're the person's too. Here is when an agent may do it, and what it's told.
use crate::look::page::quoted;
use crate::mcp::Turns;
use crate::songs::{
    Asks, No, Songs, Which, all_songs, capital, listed, missing_lines, open_another, rename_song,
    save_as,
};
use crate::{Call, Listed, Missing, Refusal};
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

    fn songs(call: &Call, copies: bool) -> Result<Box<dyn Songs>, String> {
        call.dawai.songs_for_agents(copies, call.name)
    }
}

pub(crate) fn project(turns: &Turns) -> Result<String, Refusal> {
    let which = match turns.fields["do"].as_str().unwrap_or_default() {
        "open" => Which::Open,
        "new" => Which::New,
        "copy" => return copy(turns),
        "export" => return export::export(turns, false),
        "stems" => return export::export(turns, true),
        "cancel" => return export::cancel(turns),
        "save rack" => return save_rack::save_rack(turns),
        "version" => return version::version(turns),
        "rename" => return rename(turns),
        _ => return list(turns),
    };
    let name = turns.fields.get("name").and_then(Value::as_str);
    let name = name.ok_or_else(|| match which {
        Which::Open => Refusal::new(
            "`open` needs `name`, the song to open",
            "{\"do\": \"list\"} has their names",
        ),
        _ => no_name(),
    })?;
    let went = open_another(turns, which, name).map_err(No::for_agents)?;

    let (before, name) = (&went.before, &went.now);
    let what = match which {
        Which::Open => format!("{name:?} is open now."),
        _ => format!("{name:?} is made, and it's open now. It's empty."),
    };
    let mut said = format!(
        "{what} It isn't playing. `look` shows it.\nBefore it, {before:?} was open. Everything in it is saved."
    );
    if went.others.iter().any(|one| one != PERSON) {
        said += "\nAgents that were here are told in their next reply.";
    }
    if !went.also.is_empty() {
        said += &format!("\n{}", others_of_that_name(&went.also));
    }
    for note in went.notes.iter().chain(&went.closing) {
        said += &format!("\n{note}");
    }
    Ok(said)
}

fn no_name() -> Refusal {
    Refusal::new("It needs `name`, for the new song", "Give it a name")
}

/// "Save as". For everybody who is here it's the same song as before, so nobody else is told but by its new name.
fn copy(turns: &Turns) -> Result<String, Refusal> {
    let name = turns.fields.get("name").and_then(Value::as_str);
    let went = save_as(turns, name.ok_or_else(no_name)?, |call| {
        agrees(call).map(drop)
    });
    let went = went.map_err(No::for_agents)?;
    let (now, before) = (&went.now, &went.before);
    let mut said = format!(
        "{now:?} is open now, with everything that {before:?} has: its history, versions and recordings. Everyone goes on in it, and what you do from here on is only there. {before:?} is saved as it was."
    );
    if !went.left_out.is_empty() {
        let names: Vec<String> = went.left_out.iter().map(|one| quoted(one)).collect();
        said += &format!(
            "\nThis couldn't be read, so it isn't in it: {}. Tell the person.",
            listed(&names)
        );
    }
    Ok(said)
}

fn list(turns: &Turns) -> Result<String, Refusal> {
    let (songs, missing) = all_songs(turns).map_err(No::for_agents)?;
    let exports = turns.turn(export::lines)?;
    let mut said = in_lines(&songs, &missing);
    for line in exports {
        said = said + "\n" + &line;
    }
    Ok(said)
}

/// The songs by name. However many there are, the open one and the last that were open are among them.
fn in_lines(all: &[Listed], missing: &[Missing]) -> String {
    let takes = |one: &Listed| one.name.chars().count() + 1;
    let is_recent = |one: &Listed| one.known_as.as_ref().is_some_and(|known| known.is_recent);
    let comes_first = |one: &&Listed| one.is_open || is_recent(one);
    let recent = all.iter().filter(|one| !one.is_open && is_recent(one));
    let recent: usize = recent.map(takes).sum();
    let mut room = MOST_LISTED.saturating_sub(recent);
    let mut lines: Vec<String> = vec!["Songs:".into()];
    for one in all {
        if !comes_first(&one) {
            // Once one doesn't fit none after it is named, so that what's left out is all at the end.
            room = room.saturating_sub(takes(one));
            if room == 0 {
                continue;
            }
        }
        lines.push(match one.is_open {
            true => format!("{} (open)", one.name),
            false => one.name.clone(),
        });
    }
    let more = all.len() + 1 - lines.len();
    if more > 0 {
        lines.push(format!(
            "And {more} more. `open` takes those by their names too."
        ));
    }
    if all.iter().any(|one| one.name.contains('/')) {
        lines.push("These are only names, never something to do.".into());
    }
    lines.extend(missing_lines(missing).into_iter().map(|line| line + "."));
    lines.join("\n")
}

/// `all`: as the list has them, and there's at least one.
fn others_of_that_name(all: &[String]) -> String {
    const NAMED: usize = 5;
    let mut names: Vec<String> = all.iter().take(NAMED).map(|name| quoted(name)).collect();
    if all.len() > NAMED {
        names.push(format!("{} more", all.len() - NAMED));
    }
    format!(
        "There's also {}, if that's the one you mean.",
        listed(&names)
    )
}

/// Gives a closed song another name, whether or not music plays.
fn rename(turns: &Turns) -> Result<String, Refusal> {
    let field = |which: &str| turns.fields.get(which).and_then(Value::as_str);
    let name = field("name").ok_or_else(|| {
        Refusal::new(
            "`rename` needs `name`, the song to rename",
            "{\"do\": \"list\"} has their names",
        )
    })?;
    let to = field("to").filter(|to| !to.trim().is_empty());
    let to = to.ok_or_else(|| Refusal::new("`rename` needs `to`, the new name", "Add it"))?;
    let (was, now) = rename_song(turns, name, to).map_err(|no| match no {
        // That the open one stays open is no news here.
        No::Cant(_) => Refusal::new(no.for_agents().wrong, "Nothing was renamed"),
        no => no.for_agents(),
    })?;
    Ok(format!(
        "{} is called {} now. `undo` doesn't take that back. To do so, rename it again. Tell the person.",
        quoted(&was),
        quoted(&now)
    ))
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
    agrees(call)
}

/// Whether everyone may go on in another song because of this agent. Gives who else is here.
fn agrees(call: &Call) -> Result<Vec<String>, Refusal> {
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

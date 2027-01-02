//! `version`: the song as it is now is kept in it, to go back to. `open_version` opens one.
//!
//! The song's thread only asks for it. The thread that saves makes it, and the agent's own thread waits to hear.
use crate::Refusal;
use crate::look::page::quoted;
use crate::mcp::Turns;
use serde_json::Value;
use song::saving::{CantUse, CantVersion, MadeVersion, version_name};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long before the reply has to be there it stops waiting for the disk.
const ENDS: Duration = Duration::from_secs(5);

pub(super) fn version(turns: &Turns) -> Result<String, Refusal> {
    let typed = turns.fields.get("name").and_then(Value::as_str);
    let name = version_name(typed.unwrap_or_default()).map_err(no_name)?;
    let given = name.clone();
    let told = turns.turn(move |call| call.dawai.makes_version_for(given, call.by, call.name))?;
    let told = told.ok_or_else(no_folder)?;
    let went = waits_for(turns, &told).ok_or_else(unanswered)?;
    let MadeVersion { version, same } = went.map_err(cant)?;
    if !same {
        return Ok(made(version, name.as_deref()));
    }
    // The one that has it keeps its name, which may be another than the one asked for.
    let all = turns.turn(|call| call.dawai.song_versions())?;
    let all = all.iter().flat_map(|all| &all.all);
    let has = all
        .filter(|one| one.number == version)
        .find_map(|one| one.about.as_ref()?.name.clone());
    Ok(unchanged(version, has.as_deref(), name.as_deref()))
}

/// What the thread that saves says, or nothing if it isn't there in time for the reply.
pub(super) fn waits_for<T>(
    turns: &Turns,
    told: &Receiver<Result<T, CantVersion>>,
) -> Option<Result<T, CantVersion>> {
    let left = turns.until.saturating_duration_since(Instant::now());
    match told.recv_timeout(left.saturating_sub(ENDS)) {
        Ok(went) => Some(went),
        Err(RecvTimeoutError::Timeout) => None,
        Err(RecvTimeoutError::Disconnected) => Some(Err(CantVersion::Couldnt(
            "the song isn't being saved".into(),
        ))),
    }
}

/// `version 3`, or `version 3, "Warm bass",` in the middle of a sentence.
pub(super) fn called(version: u64, name: Option<&str>) -> String {
    match name {
        Some(name) => format!("{version}, {},", quoted(name)),
        None => version.to_string(),
    }
}

fn made(version: u64, name: Option<&str>) -> String {
    format!(
        "Version {} is made: it has the song as it is now.",
        called(version, name)
    )
}

/// `has`: what that one is called. `asked`: the name that was passed.
fn unchanged(version: u64, has: Option<&str>, asked: Option<&str>) -> String {
    let mut said = format!(
        "Nothing has changed since version {}{} so no new one is made: that one has the song as it is now.",
        called(version, has),
        if has.is_some() { "" } else { "," }
    );
    if asked.is_some() && asked != has {
        said += " It isn't renamed.";
    }
    said
}

fn no_name(wrong: String) -> Refusal {
    Refusal::new(wrong, "Give a shorter one, or leave `name` out")
}

pub(super) fn no_folder() -> Refusal {
    Refusal::new(
        "This song isn't kept in a folder, so it can't have versions",
        "Tell the person",
    )
}

fn unanswered() -> Refusal {
    Refusal::new(
        "The disk isn't answering, so the version may or may not get made",
        "Call `look` later to see whether it's there",
    )
}

/// What to do when it may have been a moment's trouble.
pub(super) fn try_again() -> &'static str {
    "Try again in a moment, and if it goes on, tell the person"
}

fn cant(why: CantVersion) -> Refusal {
    let again = try_again();
    let (why, fix) = match why {
        CantVersion::DiskFull => (
            "the disk is full".into(),
            "Tell the person: they need to make room",
        ),
        CantVersion::Couldnt(why) => (why, again),
        // Making one doesn't ask for another that's there.
        CantVersion::NotThere => ("a version wasn't there".into(), again),
        CantVersion::Cant(CantUse::Damaged) => ("a version's file is damaged".into(), again),
        CantVersion::Cant(CantUse::Newer) => ("a version is from a newer dawai".into(), again),
    };
    Refusal::new(
        format!("The version couldn't be kept: {why}. The song is as it was"),
        fix,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reply_says_how_it_went() {
        let long = "é".repeat(81);
        let refused = |refusal: Refusal| refusal.to_string();
        for (said, says) in [
            (
                made(3, Some("Before the drop")),
                "Version 3, \"Before the drop\", is made: it has the song as it is now.",
            ),
            (
                made(3, None),
                "Version 3 is made: it has the song as it is now.",
            ),
            (
                unchanged(2, Some("Warm bass"), None),
                "Nothing has changed since version 2, \"Warm bass\", so no new one is made: that one has the song as it is now.",
            ),
            (
                unchanged(2, None, Some("Warm bass")),
                "Nothing has changed since version 2, so no new one is made: that one has the song as it is now. It isn't renamed.",
            ),
            (
                unchanged(2, Some("Warm bass"), Some("Warm bass")),
                "Nothing has changed since version 2, \"Warm bass\", so no new one is made: that one has the song as it is now.",
            ),
            (
                refused(no_name(version_name(&long).unwrap_err())),
                "A name has 80 characters at most. Give a shorter one, or leave `name` out.",
            ),
            (
                refused(cant(CantVersion::DiskFull)),
                "The version couldn't be kept: the disk is full. The song is as it was. Tell the person: they need to make room.",
            ),
            (
                refused(cant(CantVersion::Couldnt("the disk said no".into()))),
                "The version couldn't be kept: the disk said no. The song is as it was. Try again in a moment, and if it goes on, tell the person.",
            ),
            (
                refused(unanswered()),
                "The disk isn't answering, so the version may or may not get made. Call `look` later to see whether it's there.",
            ),
        ] {
            assert_eq!(said, says);
        }
    }
}

//! `open version`: the song becomes what's in one of its versions, older or newer, heard from the next bar on. Without a name it
//! says which there are. It's what a person does with "Open", and nothing is lost by it either: what's in no version yet is made
//! one first, so both ways back are there.
//!
//! The thread that saves reads the version and makes the other. Meanwhile the song goes on, and so do the others: if one of them
//! changes something in between, that's made a version too.
use super::version::{called, no_folder, try_again, waits_for};
use crate::about::plain_spaces;
use crate::heard;
use crate::look::landings;
use crate::look::page::quoted;
use crate::mcp::Turns;
use crate::songs::listed;
use crate::{Call, Refusal};
use serde_json::Value;
use song::saving::{CantUse, CantVersion, MadeVersion, ReadVersion, Version, Versions};
use stage::{Asked, Opening, Refused};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(test)]
mod tests;

/// How often the work until then is made a version before it gives up, because others go on changing the song.
const TIMES: usize = 5;

/// How many a list has at most, and in how many characters, so that it fits in a reply.
const MOST: usize = 100;
const MOST_CHARACTERS: usize = 7_000;

/// How long it waits for news of the versions, such as which one the song is on since a moment ago.
const SOON: Duration = Duration::from_secs(1);

const LISTS: &str = "{\"do\": \"open version\"} without `name` lists them";

pub(super) fn open_version(turns: &Turns) -> Result<String, Refusal> {
    let typed = turns.fields.get("name").and_then(Value::as_str);
    let typed = typed.unwrap_or_default().trim();
    if typed.is_empty() {
        let all = versions(turns)?;
        return turns.turn(move |call| {
            let each: Vec<One> = all.all.iter().map(|one| One::of(call, one)).collect();
            let on = all.on.map(|on| (on.version, on.changed));
            list(&each, on, now())
        });
    }
    let number = match is_a_number(typed) {
        true => typed.parse().map_err(|_| no_such(typed))?,
        false => {
            let all = versions(turns)?;
            let names = all.all.iter().filter_map(|one| {
                let name = one.about.as_ref()?.name.as_deref()?;
                Some((one.number, name))
            });
            of_that_name(names, typed)?
        }
    };
    let told = turns.turn(move |call| call.dawai.reads_version(number))?;
    let told = told.ok_or_else(no_folder)?;
    let version = match waits_for(turns, &told) {
        Some(went) => went.map_err(|why| cant_read(number, why))?,
        None => return Err(unanswered()),
    };
    let version = Arc::new(version);
    for _ in 0..TIMES {
        turns.goes_on()?;
        let making = turns.turn(|call| {
            let told = call.dawai.makes_version_for(None, call.by, call.name)?;
            Some((newest(call), told))
        })?;
        let (upto, told) = making.ok_or_else(no_folder)?;
        let made = match waits_for(turns, &told) {
            Some(went) => went.map_err(cant_keep)?,
            None => return Err(unanswered()),
        };
        turns.goes_on()?;
        let (version, until) = (version.clone(), turns.until);
        let went = turns.turn(move |call| {
            // By the time the song gets to this, whoever asked can have been told that nothing came of it.
            if Instant::now() >= until {
                return Some(Err(unanswered()));
            }
            landings::around(call, |call| opens(call, &version, made, upto))
        })?;
        if let Some(went) = went {
            return went;
        }
    }
    Err(Refusal::new(
        "No version was opened: others were changing the song all the time",
        "Try again once they're done",
    ))
}

/// Nothing if the song has changed since the change `upto`: then what's new may be in no version.
fn opens(
    call: &mut Call,
    version: &ReadVersion,
    made: MadeVersion,
    upto: u64,
) -> Option<Result<String, Refusal>> {
    let ask = match heard::ask(call, None) {
        Ok(ask) => ask,
        Err(no) => return Some(Err(no)),
    };
    let went = call
        .dawai
        .opens_version_for(version, made, upto, ask, call.name)?;
    let (number, name) = (version.number, version.name.as_deref());
    Some(match went {
        Ok(Some(opening)) => Ok(opened(call, opening, number, name, made.version)),
        Ok(None) => Ok(same_already(number, name)),
        Err(Refused::Stage { wrong, fix }) => Err(Refusal { wrong, fix }),
        Err(Refused::Song(no)) => Err(Refusal::new(plain_spaces(&no.wrong), plain_spaces(&no.fix))),
        Err(no @ Refused::PersonsLoop { .. }) => Err(crate::edit::only_a_loop(&no)),
    })
}

/// `before`: the version that has the song as it was until then.
fn opened(call: &Call, opening: Opening, version: u64, name: Option<&str>, before: u64) -> String {
    let change = call.dawai.stage().song().change(opening.number);
    let is_own = change.is_some_and(|change| change.by.who == *call.by);
    let own = opening.own.len();
    let asked = Asked {
        number: opening.number,
        landed: None,
        waiting: opening.waiting,
    };
    let first = heard::landing(&*call.dawai, &asked);
    let (when, which) = (first.trim_end_matches('.'), called(version, name));
    let mut said = match &asked.waiting {
        None => format!(
            "{when}: it's as in version {}.",
            which.trim_end_matches(',')
        ),
        Some(waiting) if waiting.lands.is_some() => {
            format!("{when}: the song is as in version {which} then.")
        }
        Some(_) => {
            format!("{first} Once it lands, the song is as in version {which} and not before.")
        }
    };
    // What was taken out before is dawai's own change, which is no agent's to undo.
    let back = match is_own {
        true => "open that, or `undo`, to go back",
        false => "open that to go back",
    };
    said += &format!(" What was there before is version {before}: {back}.");
    if own > 0 {
        let are = if own == 1 { "is" } else { "are" };
        said += &format!(
            " {own} of your edits that still waited {are} in version {before} and not in the song."
        );
    }
    said + " Call `look` before you go on."
}

fn same_already(version: u64, name: Option<&str>) -> String {
    let which = called(version, name);
    format!(
        "The song is the same as version {} already, so nothing was opened.",
        which.trim_end_matches(',')
    )
}

/// They come from the disk, a moment after the song has changed.
fn versions(turns: &Turns) -> Result<Arc<Versions>, Refusal> {
    let until = Instant::now() + SOON;
    loop {
        let (all, is_behind) = turns.turn(|call| {
            let dawai = &call.dawai;
            (dawai.song_versions(), dawai.versions_are_behind())
        })?;
        let is_late = Instant::now() >= until;
        match all {
            Some(all) if is_late || !is_behind => return Ok(all),
            None if !is_behind => return Err(no_folder()),
            None if is_late => return Err(unanswered()),
            _ => sleep(Duration::from_millis(10)),
        }
        turns.goes_on()?;
    }
}

/// So a version called "2024" is only found by its own number.
fn is_a_number(typed: &str) -> bool {
    typed.bytes().all(|one| one.is_ascii_digit())
}

/// `names`: of each version that has one.
fn of_that_name<'a>(
    names: impl Iterator<Item = (u64, &'a str)>,
    typed: &str,
) -> Result<u64, Refusal> {
    let small = typed.to_lowercase();
    let found = names.filter(|(_, name)| name.to_lowercase() == small);
    let found: Vec<u64> = found.map(|(number, _)| number).collect();
    match found[..] {
        [one] => Ok(one),
        [] => Err(no_such(&quoted(typed))),
        _ => {
            let numbers: Vec<String> = found.iter().map(u64::to_string).collect();
            Err(Refusal::new(
                format!(
                    "Versions {} are all called {}",
                    listed(&numbers),
                    quoted(typed)
                ),
                format!(
                    "Pass the number of the one you mean. {LISTS}, with who made each and when"
                ),
            ))
        }
    }
}

fn no_such(typed: &str) -> Refusal {
    Refusal::new(format!("This song has no version {typed}"), LISTS)
}

/// One in the list.
struct One {
    number: u64,
    name: Option<String>,
    /// When it was made, in milliseconds since the start of 1970. Nothing if that can't be read.
    date: Option<i64>,
    who: Option<String>,
    cant: Option<CantUse>,
}

impl One {
    /// An agent is called what it was when it made this.
    fn of(call: &Call, one: &Version) -> One {
        let about = one.about.as_ref();
        let who = about.and_then(|about| match about.who == *call.by {
            true => Some("you".into()),
            false => about.called.clone().or_else(|| {
                let people = call.dawai.people().into_iter();
                let mut its = people.filter(|one| one.who == about.who);
                its.next().map(|one| one.name)
            }),
        });
        One {
            number: one.number,
            name: about.and_then(|about| about.name.clone()),
            date: about.map(|about| about.date),
            who,
            cant: one.cant,
        }
    }
}

/// `all`: newest first. `on`: the one the song is on, and whether it has changed since.
fn list(all: &[One], on: Option<(u64, bool)>, now: i64) -> String {
    if all.is_empty() {
        return "This song has no versions yet. {\"do\": \"version\"} makes one.".into();
    }
    let mut lines = vec!["Versions of this song, newest first:".to_string()];
    let mut room = MOST_CHARACTERS;
    for one in all.iter().take(MOST) {
        let mut line = one.number.to_string();
        if let Some(name) = &one.name {
            line += &format!(" {}", quoted(name));
        }
        if let Some(date) = one.date {
            line += &format!(", {}", ago(now - date));
        }
        if let Some(who) = &one.who {
            line += &format!(", by {who}");
        }
        line += match one.cant {
            Some(CantUse::Damaged) => " (damaged, can't be opened)",
            Some(CantUse::Newer) => " (from a newer dawai, can't be opened)",
            None => "",
        };
        line += match on.filter(|(version, _)| *version == one.number) {
            Some((_, true)) => " (the song is on it, changed since)",
            Some((_, false)) => " (the song is on it, unchanged)",
            None => "",
        };
        let takes = line.chars().count() + 1;
        if takes > room {
            break;
        }
        room -= takes;
        lines.push(line);
    }
    let older = &all[lines.len() - 1..];
    if !older.is_empty() {
        lines.push(format!(
            "And {} older. Those open by their number too.",
            older.len()
        ));
    }
    if let Some((on, _)) = on.filter(|(on, _)| older.iter().any(|one| one.number == *on)) {
        lines.push(format!("The song is on {on}, one of those."));
    }
    lines.join("\n")
}

/// In words, from milliseconds.
fn ago(gone: i64) -> String {
    let minutes = gone / 60_000;
    let (many, of) = match minutes {
        ..=0 => return "just now".into(),
        1..60 => (minutes, "minute"),
        60..1_440 => (minutes / 60, "hour"),
        _ => (minutes / 1_440, "day"),
    };
    let s = if many == 1 { "" } else { "s" };
    format!("{many} {of}{s} ago")
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

fn newest(call: &Call) -> u64 {
    let newest = call.dawai.stage().song().since(0).next_back();
    newest.map_or(0, |change| change.number)
}

fn unanswered() -> Refusal {
    Refusal::new(
        "The disk isn't answering, so no version was opened",
        "Try again in a moment, and if it goes on, tell the person",
    )
}

/// Nothing has happened by then.
fn cant_read(version: u64, why: CantVersion) -> Refusal {
    let another = format!("Open another one: {LISTS}");
    let (why, fix) = match why {
        CantVersion::NotThere => return no_such(&version.to_string()),
        CantVersion::Cant(CantUse::Damaged) => ("its file is damaged".into(), another),
        CantVersion::Cant(CantUse::Newer) => ("it's from a newer dawai".into(), another),
        CantVersion::DiskFull => ("the disk is full".into(), try_again().into()),
        CantVersion::Couldnt(why) => (why, try_again().into()),
    };
    Refusal::new(
        format!("Version {version} can't be opened: {why}. The song is as it was"),
        fix,
    )
}

/// What's in no version yet would be harder to get back.
fn cant_keep(why: CantVersion) -> Refusal {
    let (why, fix) = match why {
        CantVersion::DiskFull => (
            "the disk is full".into(),
            "Tell the person: they need to make room",
        ),
        CantVersion::Couldnt(why) => (why, try_again()),
        CantVersion::NotThere | CantVersion::Cant(_) => {
            ("another version couldn't be read".into(), try_again())
        }
    };
    Refusal::new(
        format!(
            "No version was opened, because the song as it is now couldn't be kept in one first: {why}. The song is as it was"
        ),
        fix,
    )
}

//! `undo`: takes back an agent's own edits. The song decides what can be undone. This puts it in words an agent can act
//! on, because "undo #418 first" is no use to one if #418 is somebody else's.
use crate::about::{dawais_title, in_names_edit_takes, plain_spaces, title_of};
use crate::look::landings;
use crate::names::Names;
use crate::{Call, Refusal, edit, heard};
use serde_json::Value;
use song::{Cause, Change, Song, Who, Why};
use stage::Refused;

#[cfg(test)]
mod tests;

pub fn undo(call: &mut Call) -> Result<String, Refusal> {
    landings::around(call, takes_back)
}

fn takes_back(call: &mut Call) -> Result<String, Refusal> {
    if let Some(name) = call.fields.get("try").and_then(Value::as_str) {
        return edit::private::takes_back(call, name).map(|says| plain_spaces(&says));
    }
    let song = call.dawai.stage().song();
    let number = match call.fields.get("change").and_then(Value::as_i64) {
        Some(number) => own(call, number)?,
        None => song.next_undo(call.by).0.ok_or_else(|| {
            Refusal::new(
                "You have no edits to undo in this song",
                "`undo` only takes back your own",
            )
        })?,
    };
    let ask = heard::ask(call, None)?;
    // On which sample the edit itself would have landed, if it hasn't yet. The song can stop before that.
    let waiting = call.dawai.stage().waiting().into_iter();
    let would_land =
        waiting
            .filter(|one| one.number == number)
            .find_map(|one| match one.ends_first {
                Some(_) => Some(i64::MAX),
                None => Some(one.lands?.sample),
            });
    let asked = match call.dawai.undo(number, ask) {
        Ok(asked) => asked,
        Err(Refused::Song(refusal)) => {
            let why = why_not(call, number, &refusal);
            has_shown(call, &refusal);
            return Err(why);
        }
        Err(Refused::Stage { wrong, fix }) => return Err(Refusal { wrong, fix }),
        Err(no @ Refused::PersonsLoop { .. }) => return Err(edit::only_a_loop(&no)),
    };
    let first = heard::first_line(call.dawai, &asked);
    // If the undo lands later than the edit, it's heard in between.
    let undone = asked.waiting.as_ref().map(|waiting| waiting.lands);
    let in_time = would_land.is_some_and(|edit| match undone {
        None => true,
        Some(undo) => undo.is_some_and(|undo| undo.sample <= edit),
    });
    let never = (heard::WHILE_PLAYING && in_time)
        .then(|| format!("#{number} was still waiting, so it's never heard."));
    let lines = what_it_did(call, asked.number, Vec::from_iter(never));
    Ok(edit::short(first, &lines))
}

/// What a reply says of a change that was made from what's stored, and not from what the agent just wrote: an undo, or a try
/// that's applied. `then` goes right after its title.
pub(crate) fn what_it_did(call: &Call, number: u64, then: Vec<String>) -> Vec<String> {
    let mut lines = vec![];
    let song = call.dawai.stage().song();
    if let Some(change) = song.change(number) {
        lines.push(plain_spaces(&title_of(song, change)));
        lines.extend(then);
        let ends = edit::after_undoing(call, &change.facts);
        let did = match ends {
            // Where everything goes is shown whole, so what became of each cable says nothing more.
            Some(_) => song::what_an_undo_changed_but_cables(song.records(), &change.facts),
            None => change.lines.clone(),
        };
        let did = in_names_edit_takes(&Names::new(song.records()), change, did);
        let ends = ends.into_iter().flatten();
        lines.extend(did.into_iter().chain(ends).map(|line| plain_spaces(&line)));
    }
    let silent = heard::silent(call, number).into_iter();
    lines.extend(silent.map(|line| plain_spaces(&line)));
    lines
}

/// A change this agent asks for by its number, if it's an edit of its own.
fn own(call: &Call, number: i64) -> Result<u64, Refusal> {
    let song = call.dawai.stage().song();
    let change = u64::try_from(number)
        .ok()
        .and_then(|number| song.change(number));
    let Some(change) = change else {
        return Err(Refusal::new(
            format!("#{number} isn't an edit in this song"),
            "Without `change`, `undo` takes back your last one",
        ));
    };
    if change.by.who != *call.by {
        return Err(Refusal::new(
            format!(
                "#{number} is {}, and `undo` only takes back your own edits",
                whose(call, &change.by.who)
            ),
            "To change how it is now, use `edit`",
        ));
    }
    Ok(change.number)
}

fn already_undone(call: &Call, number: u64, undo: &Change) -> Refusal {
    let by = undo.number;
    if undo.by.who == *call.by {
        return Refusal::new(
            format!("#{number} is already undone"),
            format!("To bring it back, undo #{by}: {{\"change\": {by}}}"),
        );
    }
    let name = call.name_of(&undo.by.who);
    Refusal::new(
        format!("#{number} is already undone, by {name} in #{by}"),
        format!("If it should come back, ask {name}, or make the edit again"),
    )
}

/// The song's reason, from what's behind it.
pub(crate) fn why_not(call: &Call, number: u64, refusal: &song::Refusal) -> Refusal {
    let song = call.dawai.stage().song();
    if refusal.why == Why::AlreadyUndone
        && let Some(undo) = song.undone_by(number).and_then(|by| song.change(by))
    {
        return already_undone(call, number, undo);
    }
    if refusal.causes.is_empty() {
        return Refusal::new(plain_spaces(&refusal.wrong), plain_spaces(&refusal.fix));
    }
    let mut lines: Vec<String> = vec![];
    for cause in &refusal.causes {
        let line = because(call, song, cause);
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    let more = refusal.causes_in_all as usize - refusal.causes.len();
    if more > 0 {
        lines.push(format!("  and {more} more"));
    }
    // The newest goes first, as each may stand on the one before.
    let is_own = |cause: &Cause| cause.who.as_ref() == Some(call.by);
    let newest = refusal.causes.iter().filter_map(|cause| cause.change).max();
    let instead = "To change how it is now, use `edit`";
    let fix = match newest {
        // Whose the rest are isn't known.
        _ if more > 0 => format!("That's more than can be listed here. {instead}"),
        Some(newest) if refusal.causes.iter().all(is_own) => {
            format!("Undo #{newest} first: {{\"change\": {newest}}}")
        }
        _ => format!("Not all of that is yours to undo. {instead}"),
    };
    Refusal::new(
        format!(
            "Nothing was undone, because of what's been done since #{number}:\n{}",
            lines.join("\n")
        ),
        fix,
    )
}

/// What a refusal lists counts as seen: the agent now knows who changed what. Nothing else does.
pub(crate) fn has_shown(call: &mut Call, refusal: &song::Refusal) {
    // One that hasn't looked since dawai was started has to do that before it can edit anyway.
    let Some(mut seen) = call.dawai.take_seen(call.by) else {
        return;
    };
    let song = call.dawai.stage().song();
    for cause in &refusal.causes {
        if let (Some(id), Some(number)) = (cause.id, cause.change) {
            seen.has_named(song, id, cause.field.as_deref(), number);
        }
    }
    call.dawai.keep_seen(call.by, seen);
}

fn because(call: &Call, song: &Song, cause: &Cause) -> String {
    match cause.change.and_then(|number| song.change(number)) {
        Some(change) => {
            let name = call.name_of(&change.by.who);
            // In dawai's own words, and not the agent's: they say what is in the way.
            format!(
                "  #{} {name}: {}",
                change.number,
                plain_spaces(&dawais_title(song, change))
            )
        }
        // From before the history.
        None => {
            let name = cause.name.as_deref().unwrap_or("something");
            let id = cause.id.map(|id| format!(" ({id})"));
            format!("  {}{}", plain_spaces(name), id.unwrap_or_default())
        }
    }
}

pub(crate) fn whose(call: &Call, who: &Who) -> String {
    format!("{}'s", call.name_of(who))
}

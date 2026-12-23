//! `undo`: takes back an agent's own edits. The song decides what can be undone. This puts it in words an agent can act
//! on, because "undo #418 first" is no use to one if #418 is somebody else's.
use crate::about::title_of;
use crate::{Call, Refusal, Shown, heard};
use serde_json::Value;
use song::{Cause, Change, Song, Who, Why};
use stage::Refused;

#[cfg(test)]
mod tests;

pub fn undo(call: &mut Call) -> Result<String, Refusal> {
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
    let asked = match call.dawai.undo(number, ask) {
        Ok(asked) => asked,
        Err(Refused::Song(refusal)) => {
            let why = why_not(call, number, &refusal);
            has_shown(call, &refusal);
            return Err(why);
        }
        Err(Refused::Stage { wrong, fix }) => return Err(Refusal { wrong, fix }),
    };
    let mut lines = vec![heard::first_line(call.dawai, &asked)];
    let made = call.dawai.stage().song().change(asked.number);
    if let Some(change) = made {
        lines.push(plain(&title_of(change)));
        lines.extend(change.lines.iter().map(|line| plain(line)));
    }
    Ok(lines.join("\n"))
}

/// A change this agent asks for by its number, if it's an edit of its own that still counts.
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
    match song.undone_by(change.number).and_then(|by| song.change(by)) {
        None => Ok(change.number),
        Some(undo) => Err(already_undone(call, change.number, undo)),
    }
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
fn why_not(call: &Call, number: u64, refusal: &song::Refusal) -> Refusal {
    let song = call.dawai.stage().song();
    if refusal.why == Why::AlreadyUndone
        && let Some(undo) = song.undone_by(number).and_then(|by| song.change(by))
    {
        return already_undone(call, number, undo);
    }
    if refusal.causes.is_empty() {
        return Refusal::new(refusal.wrong.clone(), refusal.fix.clone());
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

/// What a refusal lists counts as seen: the agent now knows who changed what.
fn has_shown(call: &mut Call, refusal: &song::Refusal) {
    // An agent that never looked has everything to see still.
    let Some(mut seen) = call.dawai.take_seen(call.by) else {
        return;
    };
    let mut shown = Shown::default();
    for cause in &refusal.causes {
        match (cause.id, &cause.field) {
            (Some(id), Some(field)) => shown.fields.push((id, field.clone())),
            (Some(id), None) => shown.records.push(id),
            (None, _) => {}
        }
    }
    seen.has_shown(call.dawai.stage().song(), shown);
    call.dawai.keep_seen(call.by, seen);
}

fn because(call: &Call, song: &Song, cause: &Cause) -> String {
    match cause.change.and_then(|number| song.change(number)) {
        Some(change) => {
            let name = call.name_of(&change.by.who);
            format!("  #{} {name}: {}", change.number, plain(&title_of(change)))
        }
        // From before the history.
        None => {
            let name = cause.name.as_deref().unwrap_or("something");
            let id = cause.id.map(|id| format!(" ({id})"));
            format!("  {name}{}", id.unwrap_or_default())
        }
    }
}

fn whose(call: &Call, who: &Who) -> String {
    format!("{}'s", call.name_of(who))
}

/// The song keeps a value and its unit on one line with a special space. An agent gets an ordinary one, as it writes them.
fn plain(text: &str) -> String {
    text.replace(['\u{a0}', '\u{202f}'], " ")
}

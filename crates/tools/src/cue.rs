//! `cue`: plays the song, stops it and goes to another place in it, and takes back what's still waiting. One call is one
//! thing in the queue, with one number, so all of it happens at one moment, or none of it does.
use crate::about::{plain_spaces, title_of};
use crate::places::Bars;
use crate::undo::{has_shown, whose, why_not};
use crate::{Call, Refusal, heard};
use serde_json::Value;
use stage::{Act, Refused};

#[cfg(test)]
mod tests;

const TAKES: &str = "So far `cue` takes {\"play\": true}, {\"play\": \"17|1\"}, {\"stop\": true} and {\"cancel\": 415}";

/// What an agent can't do about it itself, so it has to be told not to keep trying.
const SILENT: &str = "It plays with the sound off, and only the person can turn that on: by pressing \"Hear it\" in dawai's window. Ask them to, and don't try again before they have.";
const STAYS_SILENT: &str =
    "After that, only the person can start it with sound, by pressing Play in dawai's window.";

/// What plan/tools.md has for later.
const NOT_YET: [&str; 10] = [
    "launch",
    "back",
    "automation_on",
    "ramp",
    "start",
    "solo",
    "unsolo",
    "stop_agents",
    "restart",
    "loop",
];

enum Action {
    Does(Act),
    Cancels(i64),
}

pub fn cue(call: &mut Call) -> Result<String, Refusal> {
    let none = vec![];
    let all = call.fields.get("do").and_then(Value::as_array);
    let all = all.unwrap_or(&none);
    if all.is_empty() {
        return Err(Refusal::new("`do` is empty", TAKES));
    }
    let bars = Bars::of_song(call.dawai.stage().song().records());
    let mut acts = vec![];
    for one in all {
        match read(one, &bars)? {
            Action::Does(act) => acts.push(act),
            Action::Cancels(number) if all.len() == 1 && !call.fields.contains_key("when") => {
                return cancel(call, number);
            }
            Action::Cancels(_) => {
                return Err(Refusal::new(
                    "`cancel` happens at once, so it can't be together with `when` or anything else",
                    "Call `cue` with only that, and then again for the rest",
                ));
            }
        }
    }
    let ask = heard::ask(call, None)?;
    let was_playing = call.dawai.playback().is_playing;
    let (will_play, turns) = goes(&acts, was_playing);
    if !turns {
        return Ok(match was_playing {
            true if call.dawai.is_wanted() => "It plays already, so nothing was done.".into(),
            true => format!("It plays already, so nothing was done. {SILENT}"),
            false => "Nothing is playing, so there was nothing to stop.".into(),
        });
    }
    let titles: Vec<String> = acts.iter().map(|act| title(act, &bars)).collect();
    let asked = call.dawai.cue(&titles.join(", then "), acts, ask);
    let asked = asked.map_err(|why| in_words(call, None, why))?;
    let mut said = match &asked.waiting {
        Some(_) => {
            let lands = heard::landing(call.dawai, &asked);
            let lands = lands.trim_end_matches('.');
            format!("{lands}: {}.", titles.join(", then "))
        }
        None => {
            let at = bars.place(call.dawai.stage().now().song);
            let is = if will_play { "plays" } else { "has stopped" };
            let from = if will_play { "from" } else { "at" };
            format!("#{} is done. It {is} {from} {at}.", asked.number)
        }
    };
    if !was_playing && call.fields.contains_key("when") {
        said += " Nothing was playing, so it didn't wait.";
    }
    // After a stop that holds even if they're hearing it now.
    if !will_play || !call.dawai.is_wanted() {
        let silent = if will_play { SILENT } else { STAYS_SILENT };
        said += &format!(" {silent}");
    }
    Ok(said)
}

/// Whether the song plays once all of this is done, and whether any of it makes a difference.
fn goes(acts: &[Act], was_playing: bool) -> (bool, bool) {
    let (mut plays, mut turns) = (was_playing, false);
    for act in acts {
        let will = matches!(act, Act::Play { .. });
        turns |= will != plays || matches!(act, Act::Play { from: Some(_) });
        plays = will;
    }
    (plays, turns)
}

fn title(act: &Act, bars: &Bars) -> String {
    match act {
        Act::Play { from: Some(at) } => format!("play from {}", bars.place(*at)),
        Act::Play { from: None } => "play".into(),
        Act::Stop => "stop the music".into(),
    }
}

fn read(one: &Value, bars: &Bars) -> Result<Action, Refusal> {
    let none = serde_json::Map::new();
    let one = one.as_object().unwrap_or(&none);
    if let Some(name) = NOT_YET.iter().find(|name| one.contains_key(**name)) {
        return Err(Refusal::new(format!("`{name}` isn't there yet"), TAKES));
    }
    if one.contains_key("when") {
        return Err(Refusal::new(
            "`when` goes beside `do`, not in it: all of one call happens at one moment",
            "Use {\"do\": [{\"stop\": true}], \"when\": \"4 bars\"}",
        ));
    }
    let mut each = one.iter();
    let (Some((name, value)), None) = (each.next(), each.next()) else {
        return Err(Refusal::new("Each part of `do` is one action", TAKES));
    };
    match (name.as_str(), value) {
        ("play", Value::Bool(true)) => Ok(Action::Does(Act::Play { from: None })),
        ("play", Value::String(place)) => {
            let from = Some(bars.read_place(place)?);
            Ok(Action::Does(Act::Play { from }))
        }
        ("stop", Value::Bool(true)) => Ok(Action::Does(Act::Stop)),
        ("stop", Value::String(_)) => Err(Refusal::new(
            "`stop` can only stop the whole song so far",
            "To stop it, write {\"stop\": true}. To silence a track, use `edit`: {\"set\": {\"bass.mute\": \"on\"}}",
        )),
        ("cancel", number) if number.is_i64() => {
            Ok(Action::Cancels(number.as_i64().unwrap_or_default()))
        }
        ("play", _) => Err(Refusal::new(
            "`play` takes true or a place",
            "Use {\"play\": true} or {\"play\": \"17|1\"}",
        )),
        ("stop" | "cancel", _) => Err(Refusal::new(format!("`{name}` can't be that"), TAKES)),
        _ => {
            let name: String = name.chars().take(40).collect();
            Err(Refusal::new(format!("`cue` has no {name:?}"), TAKES))
        }
    }
}

/// Only an agent's own, and only what hasn't landed yet.
fn cancel(call: &mut Call, number: i64) -> Result<String, Refusal> {
    let stage = call.dawai.stage();
    let waiting = stage.waiting().into_iter();
    let one = waiting
        .filter(|one| i64::try_from(one.number) == Ok(number))
        .next();
    let Some(one) = one else {
        let change = u64::try_from(number).ok();
        let is_edit = change.is_some_and(|number| stage.song().change(number).is_some());
        return Err(match is_edit {
            true => Refusal::new(
                format!("#{number} isn't waiting any more"),
                format!("If it's yours, `undo` takes it back: {{\"change\": {number}}}"),
            ),
            false => Refusal::new(
                format!("#{number} isn't waiting"),
                "`look` with \"at\": [\"waiting\"] lists what is",
            ),
        });
    };
    if one.who != *call.by {
        return Err(Refusal::new(
            format!(
                "#{number} is {}, and `cancel` only takes back your own",
                whose(call, &one.who)
            ),
            "Leave it, or ask them",
        ));
    }
    let change = stage.song().change(one.number);
    let title = change.map_or(one.title, |change| title_of(stage.song(), change));
    let by = heard::ask(call, None)?.by;
    let cancelled = call.dawai.cancel(one.number, by);
    let cancelled = cancelled.map_err(|why| in_words(call, Some(one.number), why))?;
    let mut said = format!(
        "#{number} is cancelled, so it never happens: {}.",
        plain_spaces(&title)
    );
    if let Some(undo) = cancelled.undo {
        said += &format!(" To bring it back, `undo` #{undo}: {{\"change\": {undo}}}.");
    }
    Ok(said)
}

/// `number`: the edit that couldn't be cancelled.
fn in_words(call: &mut Call, number: Option<u64>, why: Refused) -> Refusal {
    match why {
        Refused::Song(refusal) => {
            let words = why_not(call, number.unwrap_or_default(), &refusal);
            has_shown(call, &refusal);
            words
        }
        Refused::Stage { wrong, fix } => Refusal { wrong, fix },
    }
}

/// What an agent is told before anything else, if a person went first.
pub fn taken_out(call: &mut Call) -> String {
    let numbers = call.dawai.taken_out(call.by);
    let numbers: Vec<String> = numbers.iter().map(|number| format!("#{number}")).collect();
    let Some((last, others)) = numbers.split_last() else {
        return String::new();
    };
    let (which, it, ask) = match others {
        [] => (last.clone(), "it", "you still want it, ask them"),
        _ => (
            format!("{} and {last}", others.join(", ")),
            "they",
            "you still want them, ask the person",
        ),
    };
    format!(
        "{which} won't happen: while {it} waited, the person pressed Play or Pause, or went to another place in the song. If {ask} first.\n\n"
    )
}

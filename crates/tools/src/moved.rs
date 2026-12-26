//! Bars that others put into the song or took out. Then every bar number an agent knows from there on is wrong, so it's told
//! before anything else it reads. A call that goes by bar numbers, and was sent before it was told, is refused once.
use crate::about::counted;
use crate::{Call, Refusal, heard};
use serde_json::{Map, Value};
use song::MovedBars;
use stage::When;

/// The most places a reply says one by one.
const MOST: usize = 5;
const AGAIN: &str =
    "Send it again with the numbers you mean. The same again goes by the numbers as they are now";

/// What there is to tell this agent.
pub(crate) struct Untold {
    says: String,
    /// The first and the last change that are in it.
    first: u64,
    last: u64,
}

fn untold(call: &mut Call) -> Option<Untold> {
    let seen = call.dawai.take_seen(call.by)?;
    let song = call.dawai.stage().song();
    let changes = seen.moved_since(song, call.by);
    let changes: Vec<_> = changes
        .map(|change| {
            (
                change.number,
                change.by.who.clone(),
                change.moved_bars.clone(),
            )
        })
        .collect();
    call.dawai.keep_seen(call.by, seen);
    let (first, last) = (changes.first()?.0, changes.last()?.0);
    let mut says = "Bar numbers have changed.".to_string();
    let mut places = 0;
    for (number, who, moved) in changes {
        for (n, one) in moved.iter().enumerate() {
            places += 1;
            if places > MOST {
                continue;
            }
            let whose = match n {
                0 => format!("{}'s #{number}", call.name_of(&who)),
                _ => "Then it".into(),
            };
            says += &format!(" {whose} {}", in_words(one));
        }
    }
    if places > MOST {
        let more = places - MOST;
        says +=
            &format!(" And {more} more like that: look at the song before you go by bar numbers.");
    }
    let tries = call.dawai.take_tries(call.by);
    if tries.in_short().is_some() {
        says += " Your private tries still go by the old places.";
    }
    call.dawai.keep_tries(call.by, tries);
    Some(Untold { says, first, last })
}

/// `put in 4 bars at bar 17: what was at bar 17 is at bar 21 now, and everything after it is 4 bars later too.`
fn in_words(moved: &MovedBars) -> String {
    let (bar, many) = (moved.bar, moved.bars.unsigned_abs() as usize);
    let end = bar + many as i64;
    let bars = counted(many, "bar");
    match moved.bars > 0 {
        true => format!(
            "put in {bars} at bar {bar}: what was at bar {bar} is at bar {end} now, and everything after it is {bars} \
             later too."
        ),
        false => {
            let which = match many {
                1 => format!("bar {bar}"),
                _ => format!("bars {bar}-{}", end - 1),
            };
            format!(
                "took out {which}: what was at bar {end} is at bar {bar} now, and everything after it is {bars} earlier \
                 too."
            )
        }
    }
}

fn has_told(call: &mut Call, number: u64) {
    if let Some(mut seen) = call.dawai.take_seen(call.by) {
        seen.has_told_moved(number);
        call.dawai.keep_seen(call.by, seen);
    }
}

/// What a reply begins with, if there's something to tell. It counts as told.
pub(crate) fn line(call: &mut Call) -> String {
    let Some(untold) = untold(call) else {
        return String::new();
    };
    has_told(call, untold.last);
    untold.says + "\n\n"
}

/// Refuses a call of this tool that goes by bar numbers, if its agent hasn't been told that they changed. That tells it, so
/// the same call goes through the next time.
pub(crate) fn hold(tool: &str, call: &mut Call) -> Result<(), Refusal> {
    let Some(untold) = untold(call) else {
        return Ok(());
    };
    if !goes_by_bars(tool, call, untold.first) {
        return Ok(());
    }
    has_told(call, untold.last);
    Err(Refusal::new(untold.says.trim_end_matches('.'), AGAIN))
}

/// `first` is the oldest change the agent hasn't been told of.
fn goes_by_bars(tool: &str, call: &mut Call, first: u64) -> bool {
    let fields: &Map<String, Value> = call.fields;
    let when = fields.get("when").and_then(Value::as_str);
    let at_a_bar = matches!(heard::moment(when), Ok(Some(When::AtBar(_))));
    match tool {
        "edit" => {
            if let Some(name) = fields.get("apply").and_then(Value::as_str) {
                let tries = call.dawai.take_tries(call.by);
                let is_older = tries.is_older(name, first);
                call.dawai.keep_tries(call.by, tries);
                return at_a_bar || is_older;
            }
            let steps = fields.get("steps").and_then(Value::as_array);
            let mut steps = steps.into_iter().flatten();
            at_a_bar || steps.any(|step| is_a_curve(step) || names_a_place(step))
        }
        "cue" => {
            let does = fields.get("do").and_then(Value::as_array);
            let does: Vec<&Value> = does.into_iter().flatten().collect();
            let goes_there = |one: &&Value| {
                let loops = one.get("loop").and_then(Value::as_str);
                one.get("play").is_some_and(Value::is_string)
                    || loops.is_some_and(|bars| bars.contains(|c: char| c.is_ascii_digit()))
            };
            // A stop is never held up.
            let only_stops = does.iter().all(|one| one.get("stop").is_some());
            does.iter().any(goes_there) || at_a_bar && !only_stops
        }
        "hear" => fields.get("bars").is_some_and(|bars| !bars.is_null()),
        _ => false,
    }
}

/// A curve's points are written with their places.
fn is_a_curve(step: &Value) -> bool {
    step.get("curve").is_some() && step.get("are").is_some()
}

/// Whether there's a place, some bars or a name such as `bass@17` anywhere in it. Refusing once too often costs one call.
fn names_a_place(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains('@'),
        Value::Array(all) => all.iter().any(names_a_place),
        Value::Object(all) => all.iter().any(|(name, value)| {
            let is_place = name == "at" || name == "bars" || name.ends_with(".at");
            is_place && !value.is_null() || name.contains('@') || names_a_place(value)
        }),
        _ => false,
    }
}

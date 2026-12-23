//! `edit`: changes the song. All its steps happen, or none do.
//!
//! - `step` reads what an agent wrote into an [`Act`], with the song as the steps before it leave it.
//! - `values` is one value of anything that has one, read and written.
//! - `notes` is the notes of a clip as text, and what has to change for them to be like that.
//! - `act` makes plain steps of an act, and says afterwards what it did.
//! - `unseen` refuses what would undo someone's work without the agent knowing.
use crate::look::Room;
use crate::look::values::Reading;
use crate::{Call, Refusal, heard};
use serde_json::Value as Json;
use song::{Id, Records, Step};
use stage::Refused;
use std::collections::HashSet;

mod act;
mod notes;
mod step;
#[cfg(test)]
mod tests;
mod unseen;
mod values;

/// More than this and a reply can't have a line for each.
const MOST_STEPS: usize = 50;
/// The most lines of notes in one edit, and the most values. Everybody's changes wait while one is worked out.
const MOST_NOTES: usize = 5_000;
const MOST_VALUES: usize = 500;
/// The most characters of what was wrong in a step, and of what to do about it. Both can quote what was sent.
const LONGEST_WRONG: usize = 500;
const LONGEST_FIX: usize = 3_000;
/// The most characters for the lines of a reply.
const LONGEST: usize = 7_800;

pub fn edit(call: &mut Call) -> Result<String, Refusal> {
    work(call).map_err(|no| Refusal {
        fix: format!("{}. Nothing was changed", no.fix),
        ..no
    })
}

fn work(call: &mut Call) -> Result<String, Refusal> {
    let steps = call.fields.get("steps").and_then(Json::as_array).cloned();
    let steps = steps.unwrap_or_default();
    if steps.is_empty() {
        let fix = "Pass at least one, such as {\"set\": {\"bass.level\": \"-6 dB\"}}";
        return Err(Refusal::new("`steps` is empty", fix));
    }
    if steps.len() > MOST_STEPS {
        let wrong = format!("That's {} steps in one edit", steps.len());
        return Err(Refusal::new(wrong, format!("Send {MOST_STEPS} at most")));
    }
    let ask = heard::ask(call, call.fields.get("say").and_then(Json::as_str))?;
    not_too_much(&steps)?;
    let in_step = |n: usize, no: Refusal| {
        let no = in_short(no);
        match steps.len() {
            1 => no,
            _ => Refusal {
                wrong: format!("Step {}: {}", n + 1, no.wrong),
                ..no
            },
        }
    };

    // The song as the steps so far leave it, once there are any.
    let mut draft: Option<Records> = None;
    let mut acts = vec![];
    let mut all: Vec<Step> = vec![];
    let mut whose: Vec<(Id, usize)> = vec![];
    for (n, step) in steps.iter().enumerate() {
        let act = with_reading(call, draft.as_ref(), |reading| step::step(reading, step));
        let act = act.map_err(|no| in_step(n, no))?;
        let (act, made) = act.steps(&mut |kind| call.dawai.new_id(kind));
        whose.extend(made.iter().map(|step| (about(step), n)));
        if n + 1 < steps.len() {
            let before = draft.take();
            let before = before.unwrap_or_else(|| call.dawai.stage().song().records().clone());
            let after = before.with(made.clone());
            let after = after.map_err(|no| in_step(n, from_song(&no)))?;
            can_be_counted(&after).map_err(|no| in_step(n, no))?;
            draft = Some(after);
        }
        all.extend(made);
        acts.push(act);
    }

    unseen::check(call, &all)?;
    let asked = call.dawai.edit(all, ask).map_err(|no| match no {
        Refused::Song(no) => {
            let n = whose.iter().find(|(id, _)| Some(*id) == no.id);
            let said = with_reading(call, draft.as_ref(), |reading| act::why(reading, &no));
            match n {
                Some((_, n)) => in_step(*n, said),
                None => in_short(said),
            }
        }
        Refused::Stage { wrong, fix } => Refusal { wrong, fix },
    })?;
    let first = match &asked {
        Some(asked) => heard::first_line(call.dawai, asked),
        None => "It was all like that already, so nothing was changed.".into(),
    };
    let lines = with_reading(call, None, |reading| {
        let mut told = HashSet::new();
        let lines = acts.iter().flat_map(|act| act.lines(reading, &mut told));
        lines.collect::<Vec<String>>()
    });
    Ok(plain_spaces(&short(first, &lines)))
}

/// Counted before anything is read, so that even a very large edit is refused at once.
fn not_too_much(steps: &[Json]) -> Result<(), Refusal> {
    let fields = || steps.iter().filter_map(Json::as_object).flatten();
    // In a new clip `notes` are its notes, and otherwise it's the name of the clip.
    let texts = steps.iter().filter_map(Json::as_object).flat_map(|step| {
        let notes = step.get("notes").filter(|_| step.contains_key("add"));
        let others = ["are", "also", "without"].map(|name| step.get(name));
        others.into_iter().flatten().chain(notes)
    });
    let notes: usize = texts
        .filter_map(Json::as_str)
        .map(|text| text.lines().count())
        .sum();
    if notes > MOST_NOTES {
        let wrong = format!("That's {notes} lines of notes in one edit");
        let fix = format!("Send {MOST_NOTES} at most, and the rest in another edit");
        return Err(Refusal::new(wrong, fix));
    }
    let values: usize = fields()
        .filter_map(|(_, value)| Some(value.as_object()?.len()))
        .sum();
    if values > MOST_VALUES {
        let wrong = format!("That's {values} values in one edit");
        let fix = format!("Send {MOST_VALUES} at most, and the rest in another edit");
        return Err(Refusal::new(wrong, fix));
    }
    Ok(())
}

/// The next step counts bars in the song as this one leaves it. The song's own rules only look once all steps are done.
fn can_be_counted(draft: &Records) -> Result<(), Refusal> {
    stage::try_time_map(draft).map(|_| ()).map_err(|_| {
        let wrong = "After this the song can't be counted in bars";
        let fix = "Keep a tempo and a signature at 1|1, and never two of either in one place";
        Refusal::new(wrong, fix)
    })
}

fn in_short(no: Refusal) -> Refusal {
    Refusal {
        wrong: without_middle(&no.wrong, LONGEST_WRONG),
        fix: without_middle(&no.fix, LONGEST_FIX),
    }
}

/// The start of a text and its end, because what's wrong can come after a long quote.
fn without_middle(text: &str, most: usize) -> String {
    let length = text.chars().count();
    if length <= most {
        return text.into();
    }
    let half = most / 2;
    let start = text.chars().take(half);
    let end = text.chars().skip(length - half);
    start.chain(['…']).chain(end).collect()
}

/// Everything about the song that a step can ask, for a moment: ids can only be given out in between.
fn with_reading<T>(call: &Call, draft: Option<&Records>, work: impl FnOnce(&Reading) -> T) -> T {
    let playback = call.dawai.playback();
    let room = Room {
        stage: call.dawai.stage(),
        is_playing: playback.is_playing,
        at: playback.at,
        while_playing: heard::WHILE_PLAYING,
        here: call.here,
        name_of: &|who| call.name_of(who),
    };
    let song = draft.unwrap_or(room.stage.song().records());
    work(&Reading::of(&room, song))
}

/// What a plain step is about.
fn about(step: &Step) -> Id {
    match step {
        Step::Make { id, .. } | Step::Set { id, .. } | Step::Remove(id) => *id,
    }
}

/// The song's own reason, where there's nothing better to say.
fn from_song(no: &song::Refusal) -> Refusal {
    Refusal::new(plain_spaces(&no.wrong), plain_spaces(&no.fix))
}

fn plain_spaces(text: &str) -> String {
    text.replace(['\u{a0}', '\u{202f}'], " ")
}

/// As many lines as fit.
fn short(mut text: String, lines: &[String]) -> String {
    let mut length = text.chars().count();
    for (n, line) in lines.iter().enumerate() {
        length += line.chars().count() + 1;
        if length > LONGEST {
            let left = lines.len() - n;
            text.push_str(&format!("\nand {left} more, which `look` shows"));
            break;
        }
        text.push('\n');
        text.push_str(line);
    }
    text
}

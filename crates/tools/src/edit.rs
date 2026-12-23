//! `edit`: changes the song. All its steps happen, or none do.
//!
//! They're put together in the song's own draft, where each step finds the song as the steps before it leave it. What
//! comes out is one ordinary change.
//!
//! - `step` reads what an agent wrote and does it to the draft.
//! - `add`, `connect`, `send` and `remove` are the steps on tracks, nodes and what joins them. `ends` is what they connect.
//! - `values` is one value of anything that has one, read and written. `lists` is a whole list.
//! - `notes` is the notes of a clip as text, and what has to change for them to be like that.
//! - `act` is what's read of a step, and what the reply says about it.
//! - `now` is what the reply says of the whole edit: the tracks as they are now, and what's worth knowing.
//! - `unseen` refuses what would undo someone's work without the agent knowing.
use crate::look::Room;
use crate::look::values::Reading;
use crate::{Call, Refusal, heard};
use act::Act;
use serde_json::Value as Json;
use song::{Id, Outcome, Song, SongDraft, Step};
use stage::Refused;

mod act;
mod add;
mod connect;
mod ends;
mod lists;
mod notes;
mod now;
mod remove;
mod send;
mod step;
#[cfg(test)]
mod tests;
mod unseen;
mod values;

/// More than this and a reply can't have a line for each.
const MOST_STEPS: usize = 50;
/// The most characters for the lines of a reply.
const LONGEST: usize = 7_800;

pub fn edit(call: &mut Call) -> Result<String, Refusal> {
    work(call).map_err(|no| Refusal {
        fix: format!("{}. Nothing was changed", no.fix),
        ..no
    })
}

/// An edit that's put together, before it's done.
struct Whole {
    acts: Vec<Act>,
    steps: Vec<Step>,
    /// Which of the agent's steps each of those is part of.
    of: Vec<usize>,
    outcome: Outcome,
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

    let whole = in_song(call, |song| put_together(song, &steps))?;
    unseen::check(call, &whole.steps)?;
    let before = with_reading(call, |reading| now::Before::new(reading, &whole.steps));
    let asked = call.dawai.edit(whole.steps.clone(), ask);
    let asked = asked.map_err(|no| match no {
        Refused::Stage { wrong, fix } => Refusal { wrong, fix },
        Refused::Song(no) => {
            let mut all = whole.steps.iter().zip(&whole.of);
            let step = all.find(|(step, _)| Some(about(step)) == no.id);
            // Its names are those of the song as it would have been.
            let said = in_song(call, |song| {
                let mut draft = song.draft();
                for step in &whole.steps {
                    if draft.step(step.clone()).is_err() {
                        break;
                    }
                }
                act::why(&Reading::of(draft.records()), &no)
            });
            match step {
                Some((_, n)) => in_step(*n, steps.len(), said),
                None => said,
            }
        }
    })?;
    let first = match &asked {
        Some(asked) => heard::first_line(call.dawai, asked),
        None => "It was all like that already, so nothing was changed.".into(),
    };
    let lines = with_reading(call, |reading| {
        let mut lines: Vec<String> = whole
            .acts
            .iter()
            .flat_map(|act| act.lines(reading))
            .collect();
        lines.extend(now::lines(reading, &before, &whole.steps, &whole.outcome));
        lines
    });
    Ok(plain_spaces(&short(first, &lines)))
}

fn in_step(n: usize, all: usize, no: Refusal) -> Refusal {
    match all {
        1 => no,
        _ => Refusal {
            wrong: format!("Step {}: {}", n + 1, no.wrong),
            ..no
        },
    }
}

/// Every step after the other. The song is as it was afterwards.
fn put_together(song: &mut Song, steps: &[Json]) -> Result<Whole, Refusal> {
    let mut draft = song.draft();
    let (mut acts, mut of) = (vec![], vec![]);
    let mut tracks: Vec<(Id, usize)> = vec![];
    for (n, step) in steps.iter().enumerate() {
        let done = step::step(&mut draft, step);
        acts.extend(done.map_err(|no| in_step(n, steps.len(), no))?);
        for made in &draft.steps()[of.len()..] {
            if let Step::Make { id, .. } = made
                && id.kind() == song::Kind::Track
            {
                tracks.push((*id, n));
            }
        }
        of.resize(draft.steps().len(), n);
    }
    // Whoever makes a track wants to hear it, and only the whole edit shows whether they will.
    {
        let reading = Reading::of(draft.records());
        let there = tracks
            .iter()
            .filter(|(id, _)| reading.song.get(*id).is_some());
        let mut silent = there.filter(|(id, _)| !reading.has_sound(*id));
        if let Some((track, n)) = silent.next() {
            let name = reading.names.name(*track);
            let to = crate::places::plain(&name);
            let fix = format!(
                "In the same edit, add a source, such as {{\"add\": \"node\", \"is\": \"notes\", \"to\": \"{to}\", \
                 \"inside\": [{{\"is\": \"saw\"}}]}}, or connect another track to it"
            );
            let no = Refusal::new(format!("Nothing would come out of {name}"), fix);
            return Err(in_step(*n, steps.len(), no));
        }
    }
    let (steps, outcome) = draft.done();
    Ok(Whole {
        acts,
        steps,
        of,
        outcome,
    })
}

/// Work on the song itself, for as long as it leaves it as it was.
fn in_song<T>(call: &mut Call, work: impl FnOnce(&mut Song) -> T) -> T {
    let (mut work, mut done) = (Some(work), None);
    call.dawai.draft(&mut |song| {
        if let Some(work) = work.take() {
            done = Some(work(song));
        }
    });
    done.expect("a draft is made at once")
}

/// One action of the song's own. If it's refused, the draft is as it was, and the names are there for saying why.
fn from_draft<T>(
    draft: &mut SongDraft,
    act: impl FnOnce(&mut SongDraft) -> Result<T, song::Refusal>,
) -> Result<T, Refusal> {
    act(draft).map_err(|no| act::why(&Reading::of(draft.records()), &no))
}

/// Everything about the song as it is, for a moment.
fn with_reading<T>(call: &Call, work: impl FnOnce(&Reading) -> T) -> T {
    let playback = call.dawai.playback();
    let room = Room {
        stage: call.dawai.stage(),
        is_playing: playback.is_playing,
        at: playback.at,
        while_playing: heard::WHILE_PLAYING,
        here: call.here,
        name_of: &|who| call.name_of(who),
    };
    work(&Reading::new(&room))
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

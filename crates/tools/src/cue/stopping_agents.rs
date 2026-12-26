//! `stop_agents`: everything that agents have waiting or running ends, for when a person has asked for that.
use super::in_words;
use crate::about::shown_name;
use crate::names::Names;
use crate::performed::{away, together};
use crate::{Call, Refusal, heard};
use stage::{OnTrack, Stage, StoppedAgents, Told, TrackPlays, Yours, bars_in_words};

/// It's no lock, so whoever asks for it has to stop asking for more themselves.
const NO_LOCK: &str = "What agents ask for from now on counts as always, so if the person asked you to stop, don't ask for more until they want you to go on.";

pub fn stop_agents(call: &mut Call) -> Result<String, Refusal> {
    let by = heard::ask(call, None)?.by;
    let stopped = call.dawai.stop_agents(by);
    let stopped = stopped.map_err(|why| in_words(call, None, why))?;
    Ok(says(call.dawai.stage(), &stopped))
}

fn some(count: usize, what: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {what}{s}")
}

fn says(stage: &Stage, stopped: &StoppedAgents) -> String {
    let (players, ramps) = (stopped.players.len(), stopped.ramps);
    let ended = [(players, "player"), (ramps, "ramp")].into_iter();
    let ended = ended.filter(|(count, _)| *count > 0);
    let ended: Vec<String> = ended.map(|(count, what)| some(count, what)).collect();
    let cancelled = stopped.cancelled.len();
    let mut did = vec![];
    if !ended.is_empty() {
        did.push(format!("stopped {}", ended.join(" and ")));
    }
    if cancelled > 0 {
        did.push(format!("cancelled {}", some(cancelled, "change")));
    }
    let comma = if ended.len() > 1 { ", and " } else { " and " };
    let mut said = vec![];
    if !did.is_empty() {
        let mut did = did.join(comma);
        did[..1].make_ascii_uppercase();
        said.push(did + ".");
    }
    if let (Some(undo), true) = (stopped.undo, cancelled > 0) {
        said.push(format!("In the song that's one change, #{undo}."));
    }
    if stopped.song {
        let too = if said.is_empty() { "" } else { " too" };
        said.push(format!(
            "Stopped the song{too}. It was playing with the sound off."
        ));
    }
    if said.is_empty() && stopped.stays.is_empty() {
        said.push("Agents had nothing running.".into());
    }
    // Whoever said "stop" may have meant the music.
    if stage.is_playing() {
        said.push("The song plays on.".into());
    }
    let looping = stage.looping().filter(|looping| looping.is_on);
    let looping = looping.map(|on| bars_in_words(stage.time_map(), (on.from, on.to)));
    let plays = |line: TrackPlays| matches!(line.plays, OnTrack::Clip { .. }) && !line.is_gone;
    let has_clips = away(stage).into_iter().any(plays);
    match looping {
        Some(bars) if stage.is_playing() && has_clips => {
            let keep = if bars.starts_with("bars") {
                "keep"
            } else {
                "keeps"
            };
            said.push(format!("Clips keep playing, and {bars} {keep} looping."));
        }
        Some(bars) => {
            let loops = if bars.starts_with("bars") {
                "loop"
            } else {
                "loops"
            };
            let bars = bars.replacen('b', "B", 1);
            said.push(format!("{bars} still {loops}."));
        }
        None if stage.is_playing() && has_clips => said.push("Clips keep playing.".into()),
        None => {}
    }
    let stays = &stopped.stays;
    if !stays.is_empty() {
        let (stay, them) = match stays.len() {
            1 => ("stays", "it"),
            _ => ("stay", "them"),
        };
        said.push(format!(
            "{} {stay}, because a later edit or cue builds on {them}: {}.",
            some(stays.len(), "change"),
            // All of them, however many: only here does it say which are still to come.
            each_number(stays).join(", ")
        ));
    }
    said.push(NO_LOCK.into());
    said.join(" ")
}

fn each_number(all: &[u64]) -> Vec<String> {
    all.iter().map(|number| format!("#{number}")).collect()
}

fn numbers(all: &[u64]) -> String {
    together(&each_number(all))
}

/// What another agent is told of it, before anything else.
pub fn told(call: &Call, what: &Told) -> Option<String> {
    let Told::AgentsStopped { by, yours } = what else {
        return None;
    };
    let Yours {
        cancelled,
        stays,
        ramps,
        players,
    } = yours;
    let names = Names::and_heard(call.dawai.stage());
    let mut all = vec![];
    if !cancelled.is_empty() {
        all.push(format!("{} won't happen", numbers(cancelled)));
    }
    if !players.is_empty() {
        let called = |player: &song::Id| shown_name(names.records_with(*player), *player);
        let called: Vec<String> = players.iter().map(called).collect();
        let was = if called.len() == 1 { "was" } else { "were" };
        all.push(format!("{} {was} stopped", together(&called)));
    }
    if *ramps > 0 {
        all.push(format!("{} ended where it was", some(*ramps, "ramp")));
    }
    if !stays.is_empty() {
        all.push(format!(
            "{} still lands, because a later edit or cue builds on it",
            numbers(stays)
        ));
    }
    Some(format!(
        "{} stopped all agents. Of yours: {}. Don't ask for it again until the person wants you to go on.",
        call.name_of(by),
        all.join("; ")
    ))
}

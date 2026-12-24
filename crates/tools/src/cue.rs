//! `cue`: plays the song, stops it, goes to another place in it, launches clips, and takes back what's still waiting. One call is one
//! thing in the queue, with one number, so all of it happens at one moment, or none of it does.
use crate::about::{few, plain_spaces, shown_name, title_of};
use crate::names::Names;
use crate::places::Bars;
use crate::undo::{has_shown, whose, why_not};
use crate::{Call, Refusal, heard};
use serde_json::Value;
use song::{Id, Kind, Records};
use stage::{Act, OnTrack, Refused, Stage};

#[cfg(test)]
mod tests;

const TAKES: &str = "So far `cue` takes {\"play\": true}, {\"play\": \"17|1\"}, {\"stop\": true}, {\"launch\": \"bass/Answer\"}, {\"launch\": \"Row 1\"}, {\"stop\": \"bass\"}, {\"back\": \"bass\"}, {\"back\": true} and {\"cancel\": 415}";

/// What an agent can't do about it itself, so it has to be told not to keep trying.
const SILENT: &str = "It plays with the sound off, and only the person can turn that on: by pressing \"Hear it\" in dawai's window. Ask them to, and don't try again before they have.";
const STAYS_SILENT: &str =
    "After that, only the person can start it with sound, by pressing Play in dawai's window.";

const WAITS_FOR_PLAY: &str = "Nothing is playing, and a launch waits for that. To start the song with it, use {\"play\": true} in the same `do`.";

/// What plan/tools.md has for later.
const NOT_YET: [&str; 8] = [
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
    Does(Does),
    Cancels(i64),
}

/// One action, which can be several things for the stage: a row is a launch for each clip in it.
struct Does {
    acts: Vec<Act>,
    title: String,
    /// What else there is to say about it, as a sentence.
    also: Option<String>,
}

pub fn cue(call: &mut Call) -> Result<String, Refusal> {
    let none = vec![];
    let all = call.fields.get("do").and_then(Value::as_array);
    let all = all.unwrap_or(&none);
    if all.is_empty() {
        return Err(Refusal::new("`do` is empty", TAKES));
    }
    let records = call.dawai.stage().song().records();
    let bars = Bars::of_song(records);
    let names = Names::new(records);
    let mut does = vec![];
    for one in all {
        match read(one, records, &names, &bars)? {
            Action::Does(one) => does.push(one),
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
    let titles: Vec<&str> = does.iter().map(|one| one.title.as_str()).collect();
    let titles = titles.join(", then ");
    let also: String = does
        .iter()
        .filter_map(|one| one.also.as_ref())
        .fold(String::new(), |said, also| said + " " + also);
    let acts: Vec<Act> = does.into_iter().flat_map(|one| one.acts).collect();
    let ask = heard::ask(call, None)?;
    let was_playing = call.dawai.playback().is_playing;
    let (will_play, turns) = goes(&acts, was_playing);
    let of_tracks = |act: &Act| !matches!(act, Act::Play { .. } | Act::Stop);
    let of_tracks = acts.iter().any(of_tracks);
    if of_tracks && !turns && changes_nothing(call.dawai.stage(), &acts) {
        return Ok(format!(
            "It's like that already, so nothing was done: {titles}."
        ));
    }
    if !of_tracks && !turns {
        return Ok(match was_playing {
            true if call.dawai.is_wanted() => "It plays already, so nothing was done.".into(),
            true => format!("It plays already, so nothing was done. {SILENT}"),
            false => "Nothing is playing, so there was nothing to stop.".into(),
        });
    }
    let waits_for_play = !was_playing && !will_play && {
        let mut acts = acts.iter();
        acts.any(|act| matches!(act, Act::Launch { .. }))
    };
    let asked = call.dawai.cue(&titles, acts, ask);
    let asked = asked.map_err(|why| in_words(call, None, why))?;
    let mut said = match &asked.waiting {
        Some(_) => {
            let lands = heard::landing(call.dawai, &asked);
            let lands = lands.trim_end_matches('.');
            match waits_for_play && asked.waiting.is_some() {
                true => format!(
                    "#{} waits for Play: {titles}. {WAITS_FOR_PLAY}",
                    asked.number
                ),
                false => format!("{lands}: {titles}."),
            }
        }
        None if !turns => format!("#{} is done: {titles}.", asked.number),
        None => {
            let at = bars.place(call.dawai.stage().now().song);
            let is = if will_play { "plays" } else { "has stopped" };
            let from = if will_play { "from" } else { "at" };
            format!("#{} is done. It {is} {from} {at}.", asked.number)
        }
    };
    said += &also;
    if asked.waiting.is_none() && !was_playing && call.fields.contains_key("when") {
        said += " Nothing was playing, so it didn't wait.";
    }
    if !call.dawai.is_wanted() && (will_play || turns) {
        let silent = if will_play { SILENT } else { STAYS_SILENT };
        said += &format!(" {silent}");
    }
    Ok(said)
}

/// Whether the song plays once all of this is done, and whether any of it makes a difference.
fn goes(acts: &[Act], was_playing: bool) -> (bool, bool) {
    let (mut plays, mut turns) = (was_playing, false);
    let all = acts.iter();
    for act in all.filter(|act| matches!(act, Act::Play { .. } | Act::Stop)) {
        let will = matches!(act, Act::Play { .. });
        turns |= will != plays || matches!(act, Act::Play { from: Some(_) });
        plays = will;
    }
    (plays, turns)
}

fn does(acts: Vec<Act>, title: String) -> Result<Action, Refusal> {
    let also = None;
    Ok(Action::Does(Does { acts, title, also }))
}

/// Whether every track it's about is like that already, and nothing that waits is going to change that.
fn changes_nothing(stage: &Stage, acts: &[Act]) -> bool {
    let tracks = stage.tracks();
    let waiting = stage.waiting();
    let is = |track: Option<Id>, like: fn(&OnTrack) -> bool| {
        let mut all = tracks.iter();
        all.all(|line| track.is_some_and(|track| track != line.track) || like(&line.plays))
    };
    !waiting.iter().any(|line| line.is_cue)
        && acts.iter().all(|act| match act {
            Act::Silence { track } => is(Some(*track), |on| matches!(on, OnTrack::Nothing { .. })),
            Act::Back { track } => is(*track, |on| *on == OnTrack::Timeline),
            _ => false,
        })
}

/// The track of this name. `only`: why nothing else will do.
fn the_track(name: &str, names: &Names, only: &str) -> Result<Id, Refusal> {
    let thing = names.find(name)?;
    match thing.part {
        None if thing.id.kind() == Kind::Track && thing.id != Id::MAIN => Ok(thing.id),
        _ => Err(Refusal::new(only, names.the_tracks())),
    }
}

/// A clip in the grid, or all of a row.
fn launch(name: &str, records: &Records, names: &Names) -> Result<Action, Refusal> {
    let thing = names.find(name)?;
    let row_of = |clip: Id| records.get(clip).and_then(|clip| clip.get("row")?.id());
    let is_whole = thing.part.is_none();
    match thing.id.kind() {
        Kind::Clip if is_whole && row_of(thing.id).is_some() => {
            let clip = thing.id;
            let title = format!("launch {}", names.name(clip));
            does(vec![Act::Launch { clip }], title)
        }
        Kind::Clip if is_whole => Err(Refusal::new(
            format!(
                "{} is on the timeline, and only a clip in the grid can be launched",
                names.name(thing.id)
            ),
            "To hear it, use {\"play\": \"17|1\"} with the place where it starts",
        )),
        Kind::Row if is_whole => {
            let clips = records.of(Kind::Clip).map(|(id, _)| id);
            let clips: Vec<Id> = clips
                .filter(|clip| row_of(*clip) == Some(thing.id))
                .collect();
            let row = shown_name(records, thing.id);
            if clips.is_empty() {
                let fix = format!(
                    "Put one in it with `edit`, or use {{\"stop\": \"bass\"}} to silence a track"
                );
                return Err(Refusal::new(format!("{row} has no clips"), fix));
            }
            let all: Vec<String> = clips.iter().map(|clip| names.name(*clip)).collect();
            let tracks = records.of(Kind::Track).filter(|(id, _)| *id != Id::MAIN);
            let others = tracks.count() > clips.len();
            Ok(Action::Does(Does {
                acts: clips.into_iter().map(|clip| Act::Launch { clip }).collect(),
                title: format!("launch {row}: {}", few(&all)),
                also: others.then(|| "Tracks with no clip in it carry on.".into()),
            }))
        }
        _ => Err(Refusal::new(
            "Only a clip in the grid or a row can be launched",
            TAKES,
        )),
    }
}

fn read(one: &Value, records: &Records, names: &Names, bars: &Bars) -> Result<Action, Refusal> {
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
        ("play", Value::Bool(true)) => does(vec![Act::Play { from: None }], "play".into()),
        ("play", Value::String(place)) => {
            let at = bars.read_place(place)?;
            let title = format!("play from {}", bars.place(at));
            does(vec![Act::Play { from: Some(at) }], title)
        }
        ("stop", Value::Bool(true)) => does(vec![Act::Stop], "stop the music".into()),
        ("launch", Value::String(name)) => launch(name, records, names),
        ("back", Value::Bool(true)) => {
            let title = "give every track back to the song".into();
            does(vec![Act::Back { track: None }], title)
        }
        ("back", Value::String(name)) => {
            let track = the_track(
                name,
                names,
                "`back` only gives a track back to the song so far",
            )?;
            let title = format!("give {} back to the song", names.name(track));
            does(vec![Act::Back { track: Some(track) }], title)
        }
        ("launch" | "back", _) => {
            let takes = match name.as_str() {
                "launch" => "`launch` takes the name of a clip in the grid, or of a row",
                _ => "`back` takes the name of a track, or true for all of them",
            };
            Err(Refusal::new(takes, TAKES))
        }
        ("stop", Value::String(name)) => {
            let track = the_track(
                name,
                names,
                "`stop` only stops a track or the whole song so far",
            )?;
            does(
                vec![Act::Silence { track }],
                format!("stop {}", names.name(track)),
            )
        }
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

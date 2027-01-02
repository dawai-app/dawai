//! `cue`: plays the song, stops it, goes to another place in it, launches clips, moves settings slowly, gives back what was moved,
//! and takes back what's still waiting. One call is one thing in the queue, with one number, so all of it happens at one moment,
//! or none of it does. `launching` has what's only about tracks and the grid, `looping` what's about the bars that go round, and
//! `settings` what's about settings, `tempo` what's about the tempo, and `players` what's about players.
use crate::about::{plain_spaces, title_of};
use crate::hear::Halfway;
use crate::look::landings;
use crate::names::Names;
use crate::performed::together;
use crate::places::Bars;
use crate::undo::{has_shown, whose, why_not};
use crate::{Call, Failed, Later, Refusal, heard, volume};
use serde_json::Value;
use song::Id;
use stage::{Act, Refused, Stage, Told, When};
use time::Ticks;

mod became;
mod in_step;
mod launching;
pub(crate) use launching::nothing_in;
mod looping;
mod opening;
mod players;
mod restarting;
pub(crate) use restarting::how as how_to_restart;
mod settings;
pub use settings::settings_called;
pub(crate) use settings::{setting_called, settings_in};
pub(crate) mod solo;
mod stopping_agents;
mod tempo;
#[cfg(test)]
mod tests;

const TAKES: &str = "So far `cue` takes {\"play\": true}, {\"play\": \"17|1\"}, {\"loop\": \"bars 17-20\"}, {\"launch\": \"bass/Answer\"}, {\"stop\": true}, {\"stop\": \"bass\"}, {\"start\": \"gaps\"}, {\"back\": \"bass\"}, {\"solo\": \"bass\"}, {\"unsolo\": \"bass\"}, {\"ramp\": \"energy\", \"to\": \"90 %\", \"over\": \"16 bars\"}, {\"automation_on\": \"bass/filter.cutoff\"}, {\"cancel\": 415}, {\"stop_agents\": true} and {\"restart\": \"bass/phaser\"}";

/// For a stop while nothing plays. Nobody looks whether anything rings, so it always says what ends that.
const NOTHING_PLAYS: &str = "Nothing is playing, so there was nothing to stop. If something still rings, turn down or switch off what makes it.";

/// For a play that starts the music. The reply to one always says whether it's heard.
const HEARD: &str = "The person hears it.";
const WAITS_FOR_PLAY: &str =
    "Nothing is playing, so it waits for that. {\"play\": true} starts the song.";
const WAITS_AND_IS_HEARD: &str = "Nothing is playing, so it waits for that. {\"play\": true} starts the song, and the person hears it at once.";

enum Action {
    Does(Does),
    Cancels(i64),
    StopsAgents,
}

/// One action, which can be several things for the stage: a row is a launch for each clip in it.
struct Does {
    acts: Vec<Act>,
    title: String,
    row: Option<Id>,
}

pub fn cue(call: &mut Call) -> Result<String, Refusal> {
    let mut waits = None;
    let said = landings::around(call, |call| says(call, &mut waits))?;
    Ok(match waits {
        Some(waits) => format!("{said} {}", waits.now()),
        None => said,
    })
}

/// The same, and a `play` waits a little for a sound device that's still being opened. It doesn't have the song meanwhile.
pub(crate) fn in_turns(call: &mut Call) -> Result<Halfway, Refusal> {
    let Some(opens) = opening::before(call) else {
        return in_time(call).map(Halfway::Answer);
    };
    Ok(Halfway::Again(Box::new(move |goes_on| {
        opening::waits(&opens, opening::MOST, goes_on)?;
        Ok(Box::new(|call: &mut Call| {
            // Somebody may have moved the bars since.
            crate::moved::hold("cue", call)?;
            in_time(call)
        }))
    })))
}

/// It waits for how a restart goes that lands at once. By then it doesn't have the song any more.
fn in_time(call: &mut Call) -> Result<Later, Refusal> {
    let mut waits = None;
    let said = landings::around(call, |call| says(call, &mut waits))?;
    let said = news(call) + &said;
    Ok(Box::new(move |goes_on| match waits {
        Some(waits) => Ok(format!("{said} {}", waits.ends(goes_on)?)),
        None => Ok(said),
    }))
}

/// `waits` is for what isn't known yet.
fn says(call: &mut Call, waits: &mut Option<restarting::Waits>) -> Result<String, Refusal> {
    let none = vec![];
    let all = call.fields.get("do").and_then(Value::as_array);
    let all = all.unwrap_or(&none);
    if all.is_empty() {
        return Err(Refusal::new("`do` is empty", TAKES));
    }
    let failed = call.dawai.failed();
    let stage = call.dawai.stage();
    let records = stage.song().records();
    let bars = Bars::of_song(records);
    let names = Names::new(records);
    let mut does = vec![];
    for one in all {
        let action = read(one, stage, &names, &bars, &failed);
        match action.or_else(|no| still_heard(one, stage, &bars, &failed).ok_or(no))? {
            Action::Does(one) => does.push(one),
            action @ (Action::Cancels(_) | Action::StopsAgents) => {
                let word = match action {
                    Action::Cancels(_) => "cancel",
                    _ => "stop_agents",
                };
                if all.len() > 1 || call.fields.contains_key("when") {
                    return Err(Refusal::new(
                        format!(
                            "`{word}` happens at once, so it can't be together with `when` or anything else"
                        ),
                        "Call `cue` with only that, and then again for the rest",
                    ));
                }
                return match action {
                    Action::Cancels(number) => cancel(call, number),
                    _ => stopping_agents::stop_agents(call),
                };
            }
        }
    }
    carries_out(call, does, &failed, None, waits)
}

/// The launch that an edit asks for, of clips it has just added. It's one cue with the edit's own `when`, and `with` is the
/// edit's number. What's said is what `cue` says of it, or why it wasn't launched: the edit stays either way.
pub(crate) fn launch_added(call: &mut Call, clips: &[Id], with: u64) -> String {
    let names = Names::new(call.dawai.stage().song().records());
    let called: Vec<String> = clips.iter().map(|clip| names.name(*clip)).collect();
    let does = Does {
        acts: clips
            .iter()
            .map(|clip| Act::Launch { clip: *clip })
            .collect(),
        title: format!("launch {}", together(&called)),
        row: None,
    };
    let failed = call.dawai.failed();
    // Only a restart is waited for, and this is none.
    let said = carries_out(call, vec![does], &failed, Some(with), &mut None);
    said.unwrap_or_else(|no| format!("It wasn't launched: {no}"))
}

/// `with` is the change that this was asked for together with, so nobody has to hear that the two land together.
fn carries_out(
    call: &mut Call,
    does: Vec<Does>,
    failed: &[Failed],
    with: Option<u64>,
    waits: &mut Option<restarting::Waits>,
) -> Result<String, Refusal> {
    let records = call.dawai.stage().song().records();
    let bars = Bars::of_song(records);
    let restarts = restarting::Before::new(&does, failed, &Names::and_heard(call.dawai.stage()));
    let titles: Vec<&str> = does.iter().map(|one| one.title.as_str()).collect();
    let titles = titles.join(", then ");
    let rows: Vec<Id> = does.iter().filter_map(|one| one.row).collect();
    let mut acts: Vec<Act> = does.into_iter().flat_map(|one| one.acts).collect();
    let ask = heard::ask(call, None)?;
    let was_playing = call.dawai.playback().is_playing;
    let tries_with_play = !was_playing && !restarts.is_none();
    if tries_with_play {
        // Everything that failed begins anew with the next Play, whoever asks for it.
        acts.retain(|act| !matches!(act, Act::Restart { .. }));
        if acts.is_empty() {
            let then = restarts.with_play();
            return Ok(format!("Nothing is playing, so nothing was done. {then}"));
        }
    }
    let (will_play, turns) = goes(&acts, was_playing);
    let performs = |act: &Act| !matches!(act, Act::Play { .. } | Act::Stop | Act::Loop(_));
    let performs = acts.iter().any(performs);
    let mut before = launching::Before::new(call, &acts, &rows);
    if let Some(with) = with {
        before.asked_together_with(with);
    }
    let moved = settings::Before::new(call, &acts)?;
    let tempo = tempo::Before::new(call, &acts)?;
    let the_loop = looping::Before::new(call, &acts);
    let soloed = solo::Before::new(call);
    let waits_for_play = !was_playing && !will_play && {
        let mut acts = acts.iter();
        acts.any(|act| {
            matches!(
                act,
                Act::Launch { .. }
                    | Act::Ramp { .. }
                    | Act::RampTempo { .. }
                    | Act::StartPlayer { .. }
            )
        })
    };
    let at_once = ask.when == Some(When::Now) || !was_playing && !waits_for_play;
    let ran = players::Before::new(call.dawai.stage(), &acts, at_once);
    let stage = call.dawai.stage();
    let same = the_loop.like_that(stage);
    // What it does about the loop is one of its acts.
    let same_moved = moved.unchanged() + tempo.unchanged();
    let others = acts.len() - usize::from(same.is_some()) - same_moved - ran.unchanged();
    if !turns && (performs || same.is_some()) && before.leaves(others) {
        let names = Names::and_heard(stage);
        let tracks = before.like_that(&names, "is", "plays");
        let mut all = moved.like_that();
        all.extend(tempo.like_that());
        all.extend(
            [tracks]
                .into_iter()
                .chain(ran.like_that(&names))
                .chain(same),
        );
        all.retain(|one| !one.is_empty());
        let left = moved.says_whats_left(&names).into_iter();
        let left = left.chain(tempo.says_whats_left());
        let mut left: String = left.map(|left| format!(" {left}")).collect();
        for one in players::still_starts(call, &acts, None) {
            left += &format!(" {one}");
        }
        return Ok(format!(
            "{}, so nothing was done.{left}",
            all.join(", and ")
        ));
    }
    if !performs && !the_loop.does_something() && !turns {
        return Ok(match was_playing {
            true => "It plays already, so nothing was done.".into(),
            false => NOTHING_PLAYS.into(),
        });
    }
    let asked = call.dawai.cue(&titles, acts.clone(), ask);
    let asked = asked.map_err(|why| {
        let why = looping::with_more_bars(why, &acts, call.dawai.stage());
        in_words(call, None, why)
    })?;
    let not_heard = not_heard(call);
    let for_play = match not_heard {
        None => WAITS_AND_IS_HEARD,
        Some(_) => WAITS_FOR_PLAY,
    };
    // With `now` its first loop is made at once, but it still plays only when the song does.
    let starts_with_play = waits_for_play
        && asked.waiting.is_none()
        && acts
            .iter()
            .any(|act| matches!(act, Act::StartPlayer { .. }));
    let mut said = match &asked.waiting {
        Some(_) => {
            let lands = heard::landing(call.dawai, &asked);
            let lands = lands.trim_end_matches('.');
            match waits_for_play {
                true => {
                    format!("#{} is waiting: {titles}. {for_play}", asked.number)
                }
                false => format!("{lands}: {titles}."),
            }
        }
        None if starts_with_play => format!("#{} is done: {titles}. {for_play}", asked.number),
        None if !turns => format!("#{} is done: {titles}.", asked.number),
        None => {
            // Where it began, by the cue itself: through a sound device the stage has run on by now.
            let turn = asked.landed.as_ref().and_then(|landed| landed.turn);
            let began = turn.filter(|turn| turn.is_playing).map(|turn| turn.at);
            let at = bars.place(began.unwrap_or_else(|| call.dawai.stage().now().song));
            // Not what was asked: whoever goes past the song's end stops it there.
            let plays = call.dawai.stage().is_playing();
            let is = if plays { "plays" } else { "has stopped" };
            let from = if plays { "from" } else { "at" };
            let round = match plays {
                true => the_loop.from_the_start(call.dawai.stage()),
                false => String::new(),
            };
            format!("#{} is done. It {is} {from} {at}{round}.", asked.number)
        }
    };
    let mut settings = moved.says(&Names::and_heard(call.dawai.stage()));
    settings.extend(settings::arrives(call, &acts, &asked));
    settings.extend(settings::had_no_ramp(call, &moved, &acts, &asked));
    settings.extend(tempo.says(call, &acts, &asked));
    let tracks = before.says(call, &acts, &asked);
    let players = ran.says(call, &acts, &asked);
    let step = in_step::says(call, &acts, &asked);
    let all = step.into_iter().chain(tracks).chain(settings);
    for one in all.chain(players) {
        said += &format!(" {one}");
    }
    for one in the_loop.says(call, &acts, &asked) {
        said += &format!(" {one}");
    }
    for one in soloed.says(call, &acts, &asked) {
        said += &format!(" {one}");
    }
    if tries_with_play {
        said += &format!(" {}", restarts.with_play());
    } else if !restarts.is_none() {
        match asked.waiting {
            Some(_) => said += " Your next reply after that says whether it runs.",
            None => *waits = Some(restarts.waits(call, asked.number)),
        }
    }
    if asked.waiting.is_none()
        && !starts_with_play
        && !was_playing
        && call.fields.contains_key("when")
    {
        said += " Nothing was playing, so it didn't wait.";
    }
    if will_play && !was_playing {
        said += &match not_heard {
            None => format!(" {HEARD}"),
            Some(why) => format!(" It plays, but no sound comes out. {why}"),
        };
    }
    Ok(said)
}

/// Why the person hears nothing of what plays. An agent can do nothing about any of it.
fn not_heard(call: &Call) -> Option<String> {
    call.dawai.no_sound().or_else(|| {
        let volume = call.dawai.volume()?;
        match volume.db {
            _ if volume.has_no_sound => Some("This dawai has no sound.".into()),
            None => Some("Volume is off, and only the person can turn it up.".into()),
            Some(_) => None,
        }
    })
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
    let row = None;
    Ok(Action::Does(Does { acts, title, row }))
}

/// The same for something that's gone from the song already but still heard, because its removal waits. Only for what stops it,
/// quiets it, lets it be heard alone or gives it back.
fn still_heard(one: &Value, stage: &Stage, bars: &Bars, failed: &[Failed]) -> Option<Action> {
    let (word, _) = one.as_object()?.iter().next()?;
    let words = ["stop", "back", "solo", "unsolo", "automation_on", "restart"];
    if !words.contains(&word.as_str()) || stage.waiting().is_empty() {
        return None;
    }
    let action = read(one, stage, &Names::new(stage.sound()), bars, failed).ok()?;
    let is_gone = |id: Id| stage.song().records().get(id).is_none();
    let is_only_heard = |act: &Act| match act {
        Act::EndPlayer { player: id }
        | Act::Silence { track: id }
        | Act::Solo { track: id }
        | Act::Back { track: Some(id) }
        | Act::Unsolo { track: Some(id) }
        | Act::AutomationOn { track: Some(id) }
        | Act::Restart { node: id }
        | Act::GiveBack { node: id, .. }
        | Act::EndRamp { node: id, .. } => is_gone(*id),
        _ => false,
    };
    match &action {
        Action::Does(does) if does.acts.iter().all(is_only_heard) => Some(action),
        _ => None,
    }
}

/// `names` are those of the song as it will be, or of what sounds.
fn read(
    one: &Value,
    stage: &Stage,
    names: &Names,
    bars: &Bars,
    failed: &[Failed],
) -> Result<Action, Refusal> {
    let records = names.records;
    let none = serde_json::Map::new();
    let one = one.as_object().unwrap_or(&none);
    if one.contains_key("when") {
        return Err(Refusal::new(
            "`when` goes beside `do`, not in it: all of one call happens at one moment",
            "Use {\"do\": [{\"stop\": true}], \"when\": \"4 bars\"}",
        ));
    }
    let is_the_tempo = |name: &str| crate::tempo::is_called(name, names);
    if one
        .get("ramp")
        .and_then(Value::as_str)
        .is_some_and(is_the_tempo)
    {
        return tempo::ramp(one, bars);
    }
    if one.contains_key("ramp") {
        return settings::ramp(one, records, names, bars);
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
        ("loop", what) => looping::read(what, stage),
        ("restart", Value::String(name)) => restarting::restart(name, failed, records, names),
        ("launch", Value::String(name)) => launching::launch(name, records, names),
        ("solo", Value::String(name)) => solo::solo(name, records, names),
        ("unsolo", Value::String(name)) => solo::unsolo(name, records, names),
        ("unsolo", Value::Bool(true)) => solo::unsolo_all(),
        ("solo" | "unsolo", _) => Err(solo::takes(name)),
        ("back", Value::Bool(true)) => {
            let title = "give every track back to Song".into();
            does(vec![Act::Back { track: None }], title)
        }
        ("automation_on", Value::Bool(true)) => Ok(settings::all_automation_on()),
        ("automation_on", Value::String(name)) if is_the_tempo(name) => Err(tempo::no_automation()),
        ("back", Value::String(name)) if is_the_tempo(name) => Ok(tempo::back()),
        ("stop", Value::String(name)) if is_the_tempo(name) => Ok(tempo::stop()),
        ("automation_on", Value::String(name)) => settings::automation_on(name, records, names),
        ("back", Value::String(name)) => {
            if let Some(which) = settings::setting_called(name, names)? {
                return settings::back(which, records, names);
            }
            let track = launching::track_for("back", name, records, names)?;
            let title = format!("give {} back to Song", names.name(track));
            does(vec![Act::Back { track: Some(track) }], title)
        }
        ("start", Value::String(name)) => players::start(name, records, names),
        ("start", _) => Err(Refusal::new(
            "`start` takes the name of a player",
            "Use {\"start\": \"gaps\"}",
        )),
        ("launch" | "back" | "automation_on", _) => {
            let (takes, such) = match name.as_str() {
                "launch" => (
                    "`launch` takes the name of a clip or a row",
                    r#"{"launch": "bass/Answer"}"#,
                ),
                "back" => (
                    "`back` takes a track, a setting or true",
                    r#"{"back": "bass"}"#,
                ),
                _ => (
                    "`automation_on` takes a setting, a track or true",
                    r#"{"automation_on": "bass/filter.cutoff"}"#,
                ),
            };
            Err(Refusal::new(takes, format!("Use {such}")))
        }
        ("stop", Value::String(name)) => {
            if let Some(which) = settings::setting_called(name, names)? {
                return Ok(settings::stop(which, names));
            }
            if let Some(player) = players::stop(name, names)? {
                return Ok(player);
            }
            let track = launching::track_for("stop", name, records, names)?;
            does(
                vec![Act::Silence { track }],
                format!("stop {}", names.name(track)),
            )
        }
        ("cancel", number) if number.is_i64() => {
            Ok(Action::Cancels(number.as_i64().unwrap_or_default()))
        }
        ("stop_agents", Value::Bool(true)) => Ok(Action::StopsAgents),
        ("stop_agents", _) => Err(Refusal::new(
            "`stop_agents` takes true",
            "Use {\"do\": [{\"stop_agents\": true}]}",
        )),
        ("play", _) => Err(Refusal::new(
            "`play` takes true or a place",
            "Use {\"play\": true} or {\"play\": \"17|1\"}",
        )),
        ("stop" | "cancel" | "restart", _) => {
            Err(Refusal::new(format!("`{name}` can't be that"), TAKES))
        }
        _ if volume::is_meant(name) => Err(volume::cant()),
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
        Refused::PersonsLoop { number, by } => looping::persons_first(call, number, &by),
    }
}

/// What an agent is told before anything else: what became of its cues and edits because of what someone else did.
pub fn news(call: &mut Call) -> String {
    let all = call.dawai.told(call.by);
    let mut says = vec![];
    let tried = call.dawai.tried(call.by);
    let ended = call.dawai.came_to_its_end(call.by);
    let lost = call.dawai.lost_tries(call.by);
    let stage = call.dawai.stage();
    says.extend(ended.map(|at| came_to_its_end(stage, at)));
    says.extend(crate::edit::private::lost(&lost));
    says.extend(tried.iter().flat_map(|one| restarting::told(stage, one)));
    let those = |why: Told| -> Vec<u64> {
        let its = all.iter().filter(|(_, what)| *what == why);
        its.map(|(number, _)| *number).collect()
    };
    says.extend(wont_happen(
        &those(Told::PersonFirst),
        "the person pressed Play or Stop, or went to another place in the song",
        [
            "If you still want it, ask them first",
            "If you still want them, ask the person first",
        ],
    ));
    says.extend(wont_happen(
        &those(Told::SongEnded),
        "the song came to its end",
        [
            "If you still want it, ask for it again",
            "If you still want them, ask for them again",
        ],
    ));
    says.extend(became::told(call, &all));
    says.extend(all.iter().filter_map(|(number, what)| {
        let told = looping::told(call, *number, what);
        let told = told.or_else(|| settings::told(call, *number, what));
        let told = told.or_else(|| tempo::told(call, *number, what));
        let told = told.or_else(|| stopping_agents::told(call, what));
        told.or_else(|| crate::players::told(call.dawai.stage(), what, &|who| call.name_of(who)))
    }));
    let says = says.into_iter().map(|one| one + "\n\n");
    says.collect()
}

fn came_to_its_end(stage: &Stage, at: Ticks) -> String {
    let bars = Bars::of_song(stage.sound());
    let place = bars.place(at);
    // Nearly always it's a bar line, and then the number of the bar is enough.
    let place = place.strip_suffix("|1").unwrap_or(&place);
    match stage.now().song == at {
        true => format!("The song came to its end and stands at {place}."),
        // Somebody has gone elsewhere since.
        false => format!("The song came to its end at {place}, and stopped."),
    }
}

/// These were to start, stop or move the song, and this happened first. `then`: what to do about one, or about more.
fn wont_happen(numbers: &[u64], why: &str, then: [&str; 2]) -> Option<String> {
    let numbers: Vec<String> = numbers.iter().map(|number| format!("#{number}")).collect();
    let (last, others) = numbers.split_last()?;
    let (which, it, then) = match others {
        [] => (last.clone(), "it", then[0]),
        _ => (format!("{} and {last}", others.join(", ")), "they", then[1]),
    };
    Some(format!(
        "{which} won't happen: while {it} waited, {why}. {then}."
    ))
}

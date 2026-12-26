//! What a player gives, before anybody hears it: its first loops. On a clip they're played as a clip of the grid is, and on the song or
//! on a setting in the bars that were asked for, with everything else.
//!
//! Its code is run away from the song. Then the song is needed once more, to have the sound rendered. Everything is about the song
//! as it was at first, so it doesn't matter what has changed since.
use super::{Halfway, Played, Round, asked, automated_by_the_timeline, busy, heard_with};
use super::{elsewhere, newest, some_bars, waiting, waits};
use crate::about::{few, shown_name, time_in};
use crate::cue::settings_in;
use crate::edit::code_refused;
use crate::names::Names;
use crate::places::plain;
use crate::players::{clip_of, on_called};
use crate::slow::cant_begin;
use crate::{Call, Refusal};
use serde_json::json;
use song::{Id, Records};
use stage::{
    FirstLoops, Gave, PlayerIs, SetsTried, Stage, Stopped, changed_in_words, is_too_short,
    sets_tried,
};
use std::collections::BTreeMap;
use std::sync::mpsc::channel;
use std::time::Instant;
use time::Ticks;

/// The most running players that a reply names.
const MOST_NAMED: usize = 3;

pub(super) fn hear(
    call: &mut Call,
    song: Played,
    (player, bars): (Id, Option<asked::Bars>),
    called: Instant,
) -> Result<Halfway, Refusal> {
    let records = &song.records;
    let names = Names::new(records);
    let stage = call.dawai.stage();
    let name = shown_name(records, player);
    let on = on_called(records, &names, player);
    let loops = match &bars {
        Some(bars) => stage.first_loops_in(records, player, (bars.from, bars.to)),
        None => stage.first_loops(records, player),
    };
    let Some(loops) = loops else {
        // It's on a clip, or it would have been refused before.
        let wrong = format!("The loop of {on} is shorter than a sixteenth of a beat");
        let fix = format!("Make it longer, because {name} gives nothing for one that short");
        return Err(Refusal::new(wrong, fix));
    };
    let first = match &bars {
        Some(bars) => line_with_all(stage, (&name, &on), &loops, bars.bars),
        None => first_line(stage, &names, &name, &on, &loops),
    };
    let first = first + &song.tried;
    let beside = bars
        .as_ref()
        .map_or_else(String::new, |bars| beside(stage, &names, bars));
    let in_song = stage.song().records();
    let is_tried = in_song.value(player, "code") != records.value(player, "code");
    // A new one gets its chances with its id, and that's another each time.
    let has_chances = loops.asks.iter().any(|ask| ask.code.contains("random"));
    let chances = match in_song.get(player).is_none() && has_chances {
        true => format!("\nrandom() gives other numbers once {name} is in the song."),
        false => String::new(),
    };
    let (tell, told) = channel();
    let tells = Box::new(move |went| {
        let _ = tell.send(went); // whoever asked can be gone
    });
    let asked = call.dawai.tries_players(loops.asks.clone(), tells);
    asked.map_err(cant_begin)?;
    Ok(Halfway::Again(Box::new(move |goes_on| {
        let went = waits(&told, called, goes_on, busy)?;
        let gave = all_right(&song.records, player, &name, went, is_tried)?;
        let first = first + &about(&song.records, &loops, &gave) + &chances + &beside;
        Ok(Box::new(move |call: &mut Call| {
            let round = round(&song.records, player, (first, &name), &loops, &gave);
            let asked = bars.unwrap_or_else(|| {
                let names = Names::new(&song.records);
                let bar = |at| names.bars().bar(at);
                asked::Bars {
                    from: loops.from,
                    to: loops.to,
                    bars: (bar(loops.from), bar(Ticks(loops.to.0 - 1))),
                    tracks: heard_with(&song.records, loops.on_clip.map(|(_, track)| track)),
                    aim: None,
                }
            });
            some_bars(call.dawai, song, asked, Some(round), called)
        }))
    })))
}

/// `loop 1` or `loops 1-4`.
fn which(loops: &FirstLoops) -> String {
    match loops.asks.len() {
        1 => "loop 1".to_string(),
        n => format!("loops 1-{n}"),
    }
}

/// `restless, loops 1-2 on the song, bars 17-24, after #12. Everything else plays as written.`
fn line_with_all(
    stage: &Stage,
    (name, on): (&str, &str),
    loops: &FirstLoops,
    (first, last): (i64, i64),
) -> String {
    let bars = match first == last {
        true => format!("bar {first}"),
        false => format!("bars {first}-{last}"),
    };
    let after = newest(stage.song()).map_or(String::new(), |newest| format!(", after {newest}"));
    let which = which(loops);
    let line = format!("{name}, {which} on {on}, {bars}{after}. Everything else plays as written.");
    line + &waiting(stage)
}

/// What's launched now, and the players that run on clips in these bars: none of that is in it. What this one gives comes in the
/// place of what's written there, so they aren't said to have that.
fn beside(stage: &Stage, names: &Names, bars: &asked::Bars) -> String {
    let records = names.records;
    let is_there = |clip| is_between(records, clip, (bars.from, bars.to));
    elsewhere(stage, "`bars` and `what`") + &running_on(stage, names, is_there, "it isn't in this")
}

/// `gaps, loops 1-4 on Drums/Four, from silence: 4 bars, after #12. Only this track plays.`
fn first_line(stage: &Stage, names: &Names, name: &str, on: &str, loops: &FirstLoops) -> String {
    let bars = names.bars();
    let which = which(loops);
    let is_line = |at: Ticks| bars.start_of(bars.bar(at)) == Some(at);
    let long = match is_line(loops.from) && is_line(loops.to) {
        true => match bars.bar(loops.to) - bars.bar(loops.from) {
            1 => "1 bar".into(),
            n => format!("{n} bars"),
        },
        false => match bars.beats(Ticks(loops.to.0 - loops.from.0)) {
            one if one == "1" => "1 beat".into(),
            more => format!("{more} beats"),
        },
    };
    let from = match loops.from {
        Ticks(0) => String::new(),
        at => format!(" from {}", bars.place(at)),
    };
    let after = newest(stage.song()).map_or(String::new(), |newest| format!(", after {newest}"));
    let first = format!("{name}, {which} on {on}, from silence: {long}{from}{after}. ");
    first + "Only this track plays." + &waiting(stage)
}

/// What each loop gave. It's refused if one went wrong, also for what a running player would be stopped for.
fn all_right(
    records: &Records,
    player: Id,
    name: &str,
    went: Vec<Result<Gave, Stopped>>,
    is_tried: bool,
) -> Result<Vec<(Gave, SetsTried)>, Refusal> {
    let names = Names::new(records);
    let each = (1..).zip(went).map(|(n, went)| {
        let right = went.and_then(|gave| {
            let sets = sets_tried(records, player, &gave, &|_, all| settings_in(&names, all))?;
            Ok((gave, sets))
        });
        right.map_err(|why| {
            let no = code_refused(name, n, &why);
            let fix = match why {
                Stopped::Failed { .. } if is_tried => "Correct it in `steps`",
                Stopped::Failed { .. } => "Correct it with `set`",
                Stopped::OutOfTime { .. } => {
                    "Look for something in it that never ends. If there's nothing, the Mac may be busy: ask once more"
                }
                Stopped::Late(_) => "Ask again",
                Stopped::TooManyNotes(_) | Stopped::LetGo => return no,
            };
            Refusal::new(no.wrong, fix)
        })
    });
    each.collect()
}

/// What else is in the sound, and what isn't as the player gave it, a line for each.
fn about(records: &Records, loops: &FirstLoops, all: &[(Gave, SetsTried)]) -> String {
    let names = Names::new(records);
    let mut says = String::new();
    // For one on a setting the first line has said it.
    let its_own = |gave: &Gave| gave.value.is_some();
    let mut moved: Vec<String> = vec![];
    for (_, sets) in all.iter().filter(|(gave, _)| !its_own(gave)) {
        for (node, setting, _) in &sets.sets {
            let name = names.setting(*node, setting);
            if !moved.contains(&name) {
                moved.push(name);
            }
        }
    }
    if !moved.is_empty() {
        says += &format!("\nIt moves {} too, and that's in this.", few(&moved));
    }
    let gave = || all.iter().map(|(gave, _)| gave);
    let without = gave().enumerate();
    let without = without.filter(|(_, gave)| loops.on_clip.is_some() && gave.notes.is_none());
    let without: Vec<String> = without.map(|(at, _)| (at + 1).to_string()).collect();
    if !without.is_empty() {
        let s = if without.len() == 1 { "" } else { "s" };
        let which = few(&without);
        says += &format!("\nIt gives no list of notes in loop{s} {which}: what's written plays.");
    }
    let mut changed = BTreeMap::new();
    for (change, notes) in gave().flat_map(|gave| &gave.changed) {
        *changed.entry(*change).or_insert(0) += *notes;
    }
    for (change, notes) in changed {
        says += &format!("\n{}.", changed_in_words(change, notes));
    }
    says
}

fn round(
    records: &Records,
    player: Id,
    (first, name): (String, &str),
    loops: &FirstLoops,
    gave: &[(Gave, SetsTried)],
) -> Round {
    let performed = loops.performed(records, gave);
    let silent = match loops.on_clip {
        Some(_) => format!("silent. {name} gives no notes in these loops"),
        None => format!("silent. {name} gives it no notes in these bars"),
    };
    let none = performed.players.iter().filter(|(_, by)| {
        let mut given = by.given.iter();
        given.all(|given| given.notes.is_empty())
    });
    let no_notes = none.map(|(track, _)| (*track, silent.clone())).collect();
    let too_long = loops.on_clip.map(|_| {
        let on = plain(&on_called(records, &Names::new(records), player));
        let shorter = json!([{"set": {format!("{on}.loop"): "1 bar"}}]);
        Refusal::new(
            format!("The first loops of {name} would take too long to play"),
            format!("Try it with a shorter loop: \"steps\": {shorter}"),
        )
    });
    let is_in_grid = |(clip, _)| records.value(clip, "row").is_some();
    let is_in_grid = loops.on_clip.is_some_and(is_in_grid);
    Round {
        first,
        by_itself: loops.on_clip.is_some(),
        too_long,
        is_in_grid,
        launched: vec![],
        no_notes,
        given: Some(performed),
        only_these: false,
        now: None,
        automated: is_in_grid.then_some(automated_by_the_timeline),
    }
}

/// A line for each running player on a clip that plays, because what's written is measured there.
pub(super) fn not_in_it(stage: &Stage, names: &Names, plays: impl Fn(Id) -> bool) -> String {
    running_on(stage, names, plays, "this has the written notes")
}

fn running_on(stage: &Stage, names: &Names, plays: impl Fn(Id) -> bool, but: &str) -> String {
    let records = names.records;
    let running = stage.players().into_iter().filter_map(|(player, is)| {
        let clip = clip_of(records, player).filter(|clip| records.get(*clip).is_some())?;
        let runs = matches!(is, PlayerIs::Running { .. }) && !is_too_short(records, clip);
        (runs && plays(clip)).then_some(player)
    });
    let running: Vec<Id> = running.collect();
    let mut says = String::new();
    for &player in running.iter().take(MOST_NAMED) {
        let name = shown_name(records, player);
        let on = on_called(records, names, player);
        says += &format!(
            "\n{name} is running on {on}, and {but}. To measure what it gives: \"what\": [{}].",
            json!(name)
        );
    }
    match running.len().saturating_sub(MOST_NAMED) {
        0 => {}
        1 => says += "\nAnd 1 more is running.",
        more => says += &format!("\nAnd {more} more are running."),
    }
    says
}

/// Whether a clip of the timeline plays between these places.
pub(super) fn is_between(records: &Records, clip: Id, (from, to): (Ticks, Ticks)) -> bool {
    let time = |field| time_in(records, clip, field);
    let there = time("at").zip(time("for"));
    there.is_some_and(|(at, long)| at < to && at.0 + long.0 > from.0)
}

//! What a player gives, before anybody hears it: the first loops on its clip, played as a clip of the grid is.
//!
//! Its code is run away from the song. Then the song is needed once more, to have the sound rendered. Everything is about the song
//! as it was at first, so it doesn't matter what has changed since.
use super::{Halfway, Played, Round, asked, automated_by_the_timeline, busy, heard_with};
use super::{newest, some_bars, waiting, waits};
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
    FirstLoops, Gave, PlayerIs, Stage, Stopped, changed_in_words, is_too_short, sets_tried,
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
    player: Id,
    called: Instant,
) -> Result<Halfway, Refusal> {
    let records = &song.records;
    let names = Names::new(records);
    let stage = call.dawai.stage();
    let name = shown_name(records, player);
    let on = on_called(records, &names, player);
    let Some(loops) = stage.first_loops(records, player) else {
        // It's on a clip, or it would have been refused before.
        let wrong = format!("The loop of {on} is shorter than a sixteenth of a beat");
        let fix = format!("Make it longer, because {name} gives nothing for one that short");
        return Err(Refusal::new(wrong, fix));
    };
    let first = first_line(stage, &names, &name, &on, &loops) + &song.tried;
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
        let first = first + &about(&name, &gave) + &chances;
        Ok(Box::new(move |call: &mut Call| {
            let round = round(&song.records, player, (first, &name), &loops, &gave);
            let bars = {
                let names = Names::new(&song.records);
                let bar = |at| names.bars().bar(at);
                (bar(loops.from), bar(Ticks(loops.to.0 - 1)))
            };
            let asked = asked::Bars {
                from: loops.from,
                to: loops.to,
                bars,
                tracks: heard_with(&song.records, [loops.track]),
                aim: None,
            };
            some_bars(call.dawai, song, asked, Some(round), called)
        }))
    })))
}

/// `gaps, loops 1-4 on Drums/Four, from silence: 4 bars, after #12. Only this track plays.`
fn first_line(stage: &Stage, names: &Names, name: &str, on: &str, loops: &FirstLoops) -> String {
    let bars = names.bars();
    let which = match loops.asks.len() {
        1 => "loop 1".to_string(),
        n => format!("loops 1-{n}"),
    };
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
) -> Result<Vec<Gave>, Refusal> {
    let names = Names::new(records);
    let each = (1..).zip(went).map(|(n, went)| {
        let right = went.and_then(|gave| {
            sets_tried(records, player, &gave, &|_, all| settings_in(&names, all))?;
            Ok(gave)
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

/// What isn't in the sound, or isn't as the player gave it, a line for each.
fn about(name: &str, gave: &[Gave]) -> String {
    let mut says = String::new();
    if gave.iter().any(|gave| !gave.set.is_empty()) {
        says += &format!("\n{name} also moves settings, and that isn't in this.");
    }
    let without = gave.iter().enumerate();
    let without = without.filter(|(_, gave)| gave.notes.is_none());
    let without: Vec<String> = without.map(|(at, _)| (at + 1).to_string()).collect();
    if !without.is_empty() {
        let s = if without.len() == 1 { "" } else { "s" };
        let which = few(&without);
        says += &format!("\nIt gives no list of notes in loop{s} {which}: what's written plays.");
    }
    let mut changed = BTreeMap::new();
    for (change, notes) in gave.iter().flat_map(|gave| &gave.changed) {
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
    gave: &[Gave],
) -> Round {
    let on = plain(&on_called(records, &Names::new(records), player));
    let is_in_grid = records.value(loops.clip, "row").is_some();
    let given = loops.notes(records, gave);
    let shorter = json!([{"set": {format!("{on}.loop"): "1 bar"}}]);
    let silent = || format!("silent. {name} gives no notes in these loops");
    Round {
        first,
        too_long: Refusal::new(
            format!("The first loops of {name} would take too long to play"),
            format!("Try it with a shorter loop: \"steps\": {shorter}"),
        ),
        launched: is_in_grid.then_some(loops.clip).into_iter().collect(),
        no_notes: given.notes.is_empty().then(|| (loops.track, silent())),
        given: Some((loops.track, given)),
        automated: is_in_grid.then_some(automated_by_the_timeline),
    }
}

/// A line for each running player on a clip that plays, because what's written is measured there.
pub(super) fn not_in_it(stage: &Stage, names: &Names, plays: impl Fn(Id) -> bool) -> String {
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
            "\n{name} is running on {on}, and this has the written notes. To measure what it gives: \"what\": [{}].",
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

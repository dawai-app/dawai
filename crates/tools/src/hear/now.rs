//! What's playing now, for its next four bars, with everything that's performed. The stage says what that is, and the render plays
//! it on where nobody hears it.
use super::{Played, Round, newest, some_bars, waiting};
use crate::about::{few, in_order, shown_name};
use crate::hear::Listed;
use crate::hear::asked::{Bars, written};
use crate::names::Names;
use crate::performed::{away, together};
use crate::{Dawai, Later, Refusal};
use song::{Id, Kind, Records};
use stage::{OnTrack, PlayingNow, Stage, TempoBy};
use std::sync::Arc;
use std::time::Instant;
use time::Ticks;

/// `tracks`: the ones that were named. Without any it's all that's heard, so only what's soloed if anything is.
pub(super) fn hear(
    dawai: &mut dyn Dawai,
    song: Played,
    (tracks, listed): (Vec<Id>, Listed),
    called: Instant,
) -> Result<Later, Refusal> {
    let stage = dawai.stage();
    let records = &song.records;
    let names = Names::new(records);
    let playing = Arc::new(stage.playing_now(records));
    let mut first = first_line(stage, &names, &playing, &tracks, &song);
    let mut all = in_order(records, Kind::Track);
    all.retain(|id| *id != Id::MAIN);
    let only = match tracks.is_empty() {
        true => &playing.soloed,
        false => &tracks,
    };
    let only_these = !only.is_empty();
    if only_these {
        all.retain(|id| only.contains(id));
    }
    // One that was named beside `main` and isn't measured, because others are soloed, would have no line.
    if let Listed::Named(named) = &listed {
        let left = named.iter().filter(|id| !all.contains(id));
        let left: Vec<String> = left.map(|&id| names.name(id)).collect();
        if !left.is_empty() {
            let has = if left.len() == 1 { "has" } else { "have" };
            let left = together(&left);
            first += &format!("\n{left} {has} no line: only what's soloed is measured.");
        }
    }
    let bar = names.bars().bar(playing.place(playing.from));
    let too_long = Refusal::new(
        "The next four bars would take too long to play",
        format!(r#"Measure some of the song instead, such as "bars": "{bar}""#),
    );
    let asked = Bars {
        from: playing.from,
        to: playing.to,
        bars: (bar, bar + 3),
        tracks: all,
        listed,
        aim: None,
    };
    let round = Round {
        first,
        by_itself: true,
        only_these,
        is_named: !tracks.is_empty(),
        too_long: Some(too_long),
        is_in_grid: false,
        launched: vec![],
        given: None,
        no_notes: no_notes(stage, records, &playing),
        automated: None,
        now: Some(playing),
    };
    some_bars(dawai, song, asked, Some(round), called)
}

/// The tracks that have no notes for another reason than what's written, and what to say of each.
fn no_notes(stage: &Stage, records: &Records, playing: &PlayingNow) -> Vec<(Id, String)> {
    let away = away(stage).into_iter().filter_map(|line| {
        let why = match line.plays {
            OnTrack::Nothing { .. } => "silent. It was stopped",
            _ if line.is_gone => "silent. The clip it played was removed",
            _ => return None,
        };
        Some((line.track, why.to_string()))
    });
    let given = stage.given().into_iter().filter_map(|given| {
        let by = playing.performed.players.get(&given.track)?;
        let is_silent = by.given.iter().all(|given| given.notes.is_empty());
        let name = shown_name(records, given.player);
        is_silent.then(|| (given.track, format!("silent. {name} gives it no notes now")))
    });
    away.chain(given).collect()
}

/// `What's playing now, for its next four bars: 21-24, after #41. Launched: Bass/Idea. Soloed: Bass.`, and a line for each thing
/// that an agent could take for something else.
fn first_line(
    stage: &Stage,
    names: &Names,
    playing: &PlayingNow,
    tracks: &[Id],
    song: &Played,
) -> String {
    let records = &song.records;
    let bars = names.bars();
    let is_playing = stage.is_playing();
    let mut first = match is_playing {
        true => "What's playing now, for its next four bars: ".to_string(),
        false => "What Play would give now: ".to_string(),
    };
    first += &match (&playing.passes(playing.from, playing.to)[..], playing.round) {
        ([(from, ..), _, ..], Some((start, end))) => {
            let round = written(bars.bar(start), bars.bar(Ticks(end.0 - 1)));
            let four = if is_playing { "" } else { "four bars " };
            format!(
                "{four}from bar {} on, with {round} going round",
                bars.bar(*from)
            )
        }
        _ => {
            let at = |at: i64| bars.bar(playing.place(Ticks(at)));
            let these = written(at(playing.from.0), at(playing.to.0 - 1));
            if is_playing {
                these
            } else {
                format!("bars {these}")
            }
        }
    };
    if !tracks.is_empty() {
        let named = tracks.iter().map(|&track| song.name(names, stage, track));
        first += &format!(", of {}", few(&named.collect::<Vec<_>>()));
    }
    first += &newest(stage.song()).map_or(String::new(), |newest| format!(", after {newest}"));
    first += ".";
    let (mut launched, mut stopped) = (vec![], vec![]);
    for line in away(stage) {
        match line.plays {
            OnTrack::Clip { clip, .. } if !line.is_gone && records.get(clip).is_some() => {
                launched.push(names.name(clip));
            }
            _ if records.get(line.track).is_some() => stopped.push(names.name(line.track)),
            _ => {}
        }
    }
    let soloed: Vec<String> = playing.soloed.iter().map(|&id| names.name(id)).collect();
    let (moved, ramps) = playing.moved();
    let settings = |all: Vec<(Id, &str)>| -> Vec<String> {
        let all = all.into_iter();
        all.map(|(node, setting)| names.setting(node, setting))
            .collect()
    };
    for (what, which) in [
        ("Launched", launched),
        ("Stopped", stopped),
        ("Soloed", soloed.clone()),
        ("Moved live", settings(moved)),
        ("On a ramp", settings(ramps)),
    ] {
        if !which.is_empty() {
            first += &format!(" {what}: {}.", together(&which));
        }
    }
    first += &waiting(stage);
    let cues = stage.waiting().into_iter().filter(|one| one.is_cue);
    let mut cues: Vec<u64> = cues.map(|one| one.number).collect();
    cues.sort_unstable();
    let cues: Vec<String> = cues.iter().map(|number| format!("#{number}")).collect();
    first += &match &cues[..] {
        [] => String::new(),
        [one] => format!(" {one} hasn't landed yet, and isn't in it."),
        some => format!(" {} haven't landed yet, and aren't in it.", few(some)),
    };
    first += &song.tried;

    // Without any named it's just what's heard.
    let mut unheard = stage.unheard_by_solo();
    unheard.retain(|id| tracks.contains(id));
    let unheard: Vec<String> = unheard.iter().map(|&id| names.name(id)).collect();
    if !unheard.is_empty() && !soloed.is_empty() {
        let is = if soloed.len() == 1 { "is" } else { "are" };
        let it = if unheard.len() == 1 {
            "It's"
        } else {
            "They're"
        };
        first += &format!(
            "\nNobody hears {} now, because {} {is} soloed. {it} measured all the same.",
            together(&unheard),
            together(&soloed)
        );
    }
    let players = playing
        .repeated
        .iter()
        .filter(|id| records.get(**id).is_some());
    let players: Vec<String> = players.map(|&id| shown_name(records, id)).collect();
    first += &match &players[..] {
        [] => String::new(),
        [one] => format!("\n{one} is running: the loop it plays now is repeated."),
        some => format!(
            "\n{} are running: the loops they play now are repeated.",
            together(some)
        ),
    };
    if let Some(taken) = stage.tempo_taken() {
        let now = stage.now().running;
        first += &match taken.by {
            TempoBy::Ramp { to, .. } if to.0 > now => {
                "\nA ramp is moving the tempo, and that's in it.".to_string()
            }
            _ => {
                let bpm = (stage.tempo() * 10.0).round() / 10.0;
                format!("\nThe tempo is moved to {bpm} bpm, and that's in it.")
            }
        };
    }
    first
}

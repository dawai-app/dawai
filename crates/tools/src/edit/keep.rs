//! `keep`: the last bars, as they were heard, become clips on the timeline. `stage` works out what that is.
use super::step::{maybe, only};
use crate::Call;
use crate::Refusal;
use crate::about::few;
use crate::look::values::Reading;
use crate::names::Names;
use crate::places::{Bars, plain};
use crate::tempo;
use serde_json::Value as Json;
use song::{Id, Records};
use stage::{CantKeep, GoesRound, Keep, MOST_WRITTEN, ToKeep, Top, WhichBars};
use std::collections::BTreeSet;
use time::Ticks;

const HOW: &str =
    "Use {\"keep\": \"last 8 bars\"}, or {\"keep\": \"bars 17-24\", \"at\": \"33|1\"}";

/// A keep, and how many bars were asked for if there were fewer.
pub struct Asked {
    pub keep: Keep,
    fewer_than: Option<usize>,
    /// It was said where they go.
    has_place: bool,
    /// Someone had the tempo in those bars.
    tempo_moved: bool,
}

/// It's worked out from what was heard, and that isn't in a song that's being put together.
pub fn by_itself() -> Refusal {
    let wrong = "`keep` has to be the only step, and it can't be tried first in `hear`";
    Refusal::new(
        wrong,
        "Send it in an edit of its own, and what else you want in the next",
    )
}

/// What the only step asks to keep, if that's what it is.
pub fn read(call: &Call, steps: &[Json]) -> Result<Option<Asked>, Refusal> {
    let is_keep = |step: &Json| step.get("keep").is_some();
    if !steps.iter().any(is_keep) {
        return Ok(None);
    }
    let [Json::Object(fields)] = steps else {
        return Err(by_itself());
    };
    only(fields, "keep", &["keep", "at"])?;
    let when = call.fields.get("when").and_then(Json::as_str);
    if when.is_some_and(|when| plain(when) != "now") {
        return Err(Refusal::new(
            "`keep` can't be given a moment",
            "Leave `when` out",
        ));
    }
    let stage = call.dawai.stage();
    let bars = Bars::of_song(stage.song().records());
    let text = maybe(fields, "keep")?.unwrap_or_default();
    let at = maybe(fields, "at")?;
    let wish = ToKeep {
        bars: which(&bars, text)?,
        moment: stage.now().running,
        at: at.map(|at| bars.read_place(at)).transpose()?,
    };
    let keep = stage.would_keep(&wish);
    let keep = keep.map_err(|cant| why_not(cant, text, at, stage.song().records()))?;
    let fewer_than = match wish.bars {
        WhichBars::Last(count) | WhichBars::Newest(count) => {
            Some(count).filter(|count| *count > keep.bars)
        }
        WhichBars::OfTheSong { .. } => None,
    };
    Ok(Some(Asked {
        tempo_moved: tempo::was_moved(stage, keep.heard),
        keep,
        fewer_than,
        has_place: wish.at.is_some(),
    }))
}

/// `last 8 bars`, `8 bars` or `last bar`, and `bars 17-24` or `bar 17` of the song.
fn which(bars: &Bars, text: &str) -> Result<WhichBars, Refusal> {
    let words = plain(text);
    let no = || Refusal::new(format!("\"{}\" doesn't say which bars", text.trim()), HOW);
    let of_the_song = words.strip_prefix("bars").or(words.strip_prefix("bar"));
    if let Some(stretch) = of_the_song {
        let (from, until) = bars.read_stretch(stretch)?;
        return Ok(WhichBars::OfTheSong { from, until });
    }
    let last = words.strip_prefix("last").unwrap_or(&words);
    let count = last.strip_suffix("bars").or(last.strip_suffix("bar"));
    let count = count.ok_or_else(no)?.trim();
    let count = match count {
        "" => Some(1),
        count => count.parse().ok().filter(|count| *count > 0),
    };
    count.map(WhichBars::Last).ok_or_else(no)
}

fn so_many(bars: usize) -> String {
    match bars {
        1 => "1 bar".into(),
        bars => format!("{bars} bars"),
    }
}

/// For one that waits. Nothing else can make it wait.
pub const NOT_YET: &str = "The kept bars aren't heard in that place yet. A change to what's there still waits, so they come together \
                           with it.";

/// So many bars of the song from this one on, as they're asked for.
fn these(first: usize, bars: usize) -> String {
    match bars {
        1 => format!("bar {first}"),
        bars => format!("bars {first}-{}", first + bars - 1),
    }
}

/// The settings that aren't kept, by name.
fn settings(names: &Names, left_out: &[(Option<Id>, Id, String)]) -> String {
    let all = left_out.iter().map(|(track, node, setting)| {
        // A node that's gone by now has no name any more.
        match (names.records.get(*node), track) {
            (None, Some(track)) => format!(
                "{setting} of a node that's gone from {}",
                names.name(*track)
            ),
            _ => names.setting(*node, setting),
        }
    });
    few(&all.collect::<Vec<_>>())
}

fn why_not(cant: CantKeep, text: &str, at: Option<&str>, song: &Records) -> Refusal {
    let asked = plain(text);
    match cant {
        CantKeep::NothingYet => Refusal::new(
            "Not one whole bar has been heard yet",
            "Send {\"play\": true} with `cue`, and try again after a bar or more",
        ),
        CantKeep::TooLongAgo { most: 0 } => Refusal::new(
            "That's too long ago. It reaches back ten minutes of playing",
            "Play those bars again, and keep them right after",
        ),
        CantKeep::TooLongAgo { most } => Refusal::new(
            "That's too long ago. It reaches back ten minutes of playing",
            format!("Keep {} at most", so_many(most)),
        ),
        CantKeep::NotHeard => Refusal::new(
            format!("\"{asked}\" wasn't all heard in one go in the last ten minutes"),
            "Play them from start to end, or keep the last bars: {\"keep\": \"last 8 bars\"}",
        ),
        CantKeep::NeedsAPlace { .. } => Refusal::new(
            "The song jumped or went round in those bars, or its bars have changed since, so there's no one place where \
             they were heard",
            format!("Say where they go: {{\"keep\": \"{asked}\", \"at\": \"33|1\"}}"),
        ),
        CantKeep::NotOnABar => Refusal::new(
            "They'd begin or end in the middle of a bar there",
            "Choose the start of a bar, where as many bars have the same signature",
        ),
        CantKeep::TooMuch { bars: 0 } => Refusal::new(
            format!(
                "Those bars have more in them than one keep can write, which is {MOST_WRITTEN} notes, clips and points, and with fewer \
                 bars it doesn't fit either"
            ),
            "Tell the person that this can't be kept yet",
        ),
        CantKeep::TooMuch { bars } => Refusal::new(
            format!(
                "Those bars have more in them than one keep can write, which is {MOST_WRITTEN} notes, clips and points"
            ),
            format!(
                "Keep {} at a time, by their bars in the song: {{\"keep\": \"{}\"}}, then {{\"keep\": \"{}\"}}. If they go to \
                 another place, each needs an \"at\" of its own",
                so_many(bars),
                these(17, bars),
                these(17 + bars, bars)
            ),
        ),
        // Only the window changes a keep.
        CantKeep::CantChange | CantKeep::InTheWay(_) => Refusal::new(
            "That keep can't be changed any more",
            "Undo it, and keep the bars again",
        ),
        CantKeep::NothingNew { left_out, .. } if !left_out.is_empty() => Refusal::new(
            format!(
                "The notes of those bars are in the song already, and what moved {} can't be kept",
                settings(&Reading::of(song).names, &left_out)
            ),
            "Write it with a `curve` step, in the clip that's there",
        ),
        CantKeep::NothingNew { .. } if at.is_some() => Refusal::new(
            format!(
                "What those bars played is just what's at {} already, so there's nothing to keep",
                plain(at.unwrap_or_default())
            ),
            "Launch, stop or change something first, let it play, and keep those bars",
        ),
        CantKeep::NothingNew { .. } => Refusal::new(
            "Those bars played just what's in the song already, so there's nothing to keep",
            "Launch, stop or change something first, or add `at` to copy them to another place",
        ),
    }
}

/// These bars of the song, as they're asked for.
fn by_bars(song: &Reading, (from, until): (Ticks, Ticks)) -> String {
    let bars = song.names.bars();
    let [first, last] = [from, Ticks(until.0 - 1)].map(|at| {
        let place = bars.place(at);
        place.split('|').next().unwrap_or_default().to_string()
    });
    match first == last {
        true => format!("bar {first}"),
        false => format!("bars {first}-{last}"),
    }
}

/// Which bars are newer than those that were kept, and how to get them, if there are words for that.
fn whats_left_out(before: &Reading, top: &Top, asked: &Asked) -> String {
    let round = match top.of {
        GoesRound::Clip(clip) => format!("{} goes round", before.names.name(clip)),
        GoesRound::Bars { from, until } => {
            let bars = by_bars(before, (from, until));
            let go = if bars.starts_with("bars") {
                "go"
            } else {
                "goes"
            };
            format!("{bars} {go} round")
        }
    };
    let out = match top.newer {
        1 => "the newest bar isn't in it".into(),
        newer => format!("the newest {newer} bars aren't in it"),
    };
    let how = top.newest.map(|newest| {
        let place = if asked.has_place {
            " with the same `at`"
        } else {
            ""
        };
        let bars = by_bars(before, newest);
        let newest = match asked.keep.bars {
            1 => "bar".into(),
            many => format!("{many} bars"),
        };
        format!(" For the newest {newest} instead, undo this and keep \"{bars}\"{place}.")
    });
    format!(
        "They begin where {round}, so {out}.{}",
        how.unwrap_or_default()
    )
}

/// The settings that it wrote automation for. Which of them stay where they were left, so that this isn't heard yet, is said of
/// every edit: see `performed::moved`.
fn moved(names: &Names, keep: &Keep) -> Option<String> {
    let all = keep.moved.keys();
    let all: Vec<String> = all.map(|(node, id)| names.setting(*node, id)).collect();
    (!all.is_empty()).then(|| format!("It wrote automation for {}.", few(&all)))
}

/// What will be at another point of its movement there than when these bars were heard.
fn sways(names: &Names, keep: &Keep, place: &str) -> Option<String> {
    let named = |ids: BTreeSet<Id>| {
        let all: Vec<String> = ids.into_iter().map(|id| names.name(id)).collect();
        (few(&all), all.len())
    };
    let (tracks, _) = named(keep.sways.iter().map(|(track, _)| *track).collect());
    let (nodes, many) = named(keep.sways.iter().map(|(_, node)| *node).collect());
    let what = match many {
        0 => return None,
        1 => format!("{nodes} follows the song's time and is"),
        _ => format!("{nodes} follow the song's time and are"),
    };
    Some(format!(
        "{tracks} can sound different in {place} from what was heard: {what} at another point there."
    ))
}

/// What the reply says of it. The names are those from before.
pub fn says(before: &Reading, asked: &Asked) -> Vec<String> {
    let Asked {
        keep, fewer_than, ..
    } = asked;
    let place = by_bars(before, (keep.at, keep.until));
    let tracks: Vec<String> = keep.tracks().map(|id| before.names.name(id)).collect();
    let kept = so_many(keep.bars);
    let mut lines = vec![match tracks.is_empty() {
        true => format!(
            "Kept {kept} of what was heard, as automation in {place}. The clips there stay as they are."
        ),
        false => format!(
            "Kept {kept} of what was heard, as {place} of {}.",
            few(&tracks)
        ),
    }];
    if let Some(top) = keep.top.filter(|top| top.newer > 0) {
        lines.push(whats_left_out(before, &top, asked));
    }
    if let Some(asked) = fewer_than {
        lines.push(format!(
            "You asked for {asked}, but only {} had been heard to the end.",
            so_many(keep.bars)
        ));
    }
    let names = |is_whole: bool| {
        let clips = keep.replaces.iter();
        let clips = clips.filter(|one| one.is_whole == is_whole);
        let names: Vec<String> = clips.map(|one| before.names.name(one.clip)).collect();
        names
    };
    let (gone, cut) = (names(true), names(false));
    if !gone.is_empty() {
        lines.push(format!("It took the place of {}.", few(&gone)));
    }
    if !cut.is_empty() {
        lines.push(format!("It cut a part out of {}.", few(&cut)));
    }
    let gone = keep.replaces.iter().filter(|one| one.is_whole);
    let players = gone.flat_map(|one| &one.players);
    let players: Vec<String> = players.map(|one| before.names.name(one.player)).collect();
    if !players.is_empty() {
        lines.push(format!(
            "Players that went with those clips: {}. An undo brings them back, but stopped.",
            few(&players)
        ));
    }
    if !keep.left_out.is_empty() {
        lines.push(format!(
            "What moved {} isn't kept.",
            settings(&before.names, &keep.left_out)
        ));
    }
    lines.extend(moved(&before.names, keep));
    lines.extend(sways(&before.names, keep, &place));
    if asked.tempo_moved {
        lines.push("The tempo was moved then, and that isn't kept.".into());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last bars with an `at` would put them where the earlier ones belong.
    #[test]
    fn nothing_new_only_offers_at_when_there_was_none() {
        let song = song::Song::new(std::sync::Arc::new(song::Nodes::default()));
        let says = |at| {
            let nothing = CantKeep::NothingNew {
                most: 8,
                left_out: vec![],
            };
            why_not(nothing, "last 8 bars", at, song.records()).to_string()
        };
        assert!(says(None).contains("add `at`"), "{}", says(None));
        let had = says(Some("33|1"));
        assert!(had.contains("just what's at 33|1 already"), "{had}");
        assert!(!had.contains("`at`"), "{had}");
    }

    #[test]
    fn too_much_says_how_to_ask_for_the_earlier_bars_too() {
        let song = song::Song::new(std::sync::Arc::new(song::Nodes::default()));
        let says = |bars| {
            why_not(
                CantKeep::TooMuch { bars },
                "last 8 bars",
                None,
                song.records(),
            )
            .to_string()
        };
        let two = "Keep 2 bars at a time, by their bars in the song: {\"keep\": \"bars 17-18\"}, then {\"keep\": \"bars 19-20\"}. \
                   If they go to another place, each needs an \"at\" of its own";
        assert!(says(2).contains(two), "{}", says(2));
        assert!(
            says(1).contains("{\"keep\": \"bar 17\"}, then {\"keep\": \"bar 18\"}"),
            "{}",
            says(1)
        );
    }
}

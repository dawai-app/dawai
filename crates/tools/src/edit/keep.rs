//! `keep`: the last bars, as they were heard, become clips on the timeline. `stage` works out what that is.
use super::step::{maybe, only};
use crate::Call;
use crate::Refusal;
use crate::about::few;
use crate::look::values::Reading;
use crate::names::Names;
use crate::places::{Bars, plain};
use serde_json::Value as Json;
use song::{Id, Records};
use stage::{CantKeep, Keep, MOST_WRITTEN, ToKeep, WhichBars};
use time::Ticks;

const HOW: &str =
    "Use {\"keep\": \"last 8 bars\"}, or {\"keep\": \"bars 17-24\", \"at\": \"33|1\"}";

/// A keep, and how many bars were asked for if there were fewer.
pub struct Asked {
    pub keep: Keep,
    fewer_than: Option<usize>,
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
    let at = maybe(fields, "at")?.map(|at| bars.read_place(at));
    let wish = ToKeep {
        bars: which(&bars, text)?,
        moment: stage.now().running,
        at: at.transpose()?,
    };
    let keep = stage.would_keep(&wish);
    let keep = keep.map_err(|cant| why_not(cant, text, stage.song().records()))?;
    let fewer_than = match wish.bars {
        WhichBars::Last(count) => Some(count).filter(|count| *count > keep.bars),
        WhichBars::OfTheSong { .. } => None,
    };
    Ok(Some(Asked { keep, fewer_than }))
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
pub const NOT_YET: &str = "The kept bars aren't heard in that place yet. They cut a clip that a waiting change is on, so they come \
                           together with it.";

/// So many bars of the song from this one on, as they're asked for.
fn these(first: usize, bars: usize) -> String {
    match bars {
        1 => format!("bar {first}"),
        bars => format!("bars {first}-{}", first + bars - 1),
    }
}

/// The settings whose automation isn't kept, by name.
fn settings(names: &Names, left_out: &[(Id, Id, String)]) -> String {
    let all = left_out.iter().map(|(track, node, setting)| {
        // A node that's gone by now has no name any more.
        match names.records.get(*node).is_some() {
            true => format!("{}.{setting}", names.name(*node)),
            false => format!(
                "{setting} of a node that's gone from {}",
                names.name(*track)
            ),
        }
    });
    few(&all.collect::<Vec<_>>())
}

fn why_not(cant: CantKeep, text: &str, song: &Records) -> Refusal {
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
                "The notes of those bars are in the song already, and the automation their clips had can't be kept, for {}",
                settings(&Reading::of(song).names, &left_out)
            ),
            "Write it with a `curve` step, in the clip that's there",
        ),
        CantKeep::NothingNew { .. } => Refusal::new(
            "Those bars played just what's in the song already, so there's nothing to keep",
            "Launch, stop or change something first, or add `at` to copy them to another place",
        ),
    }
}

/// What the reply says of it. The names are those from before.
pub fn says(before: &Reading, Asked { keep, fewer_than }: &Asked) -> Vec<String> {
    let bars = before.names.bars();
    let last = bars.place(Ticks(keep.until.0 - 1));
    let last = last.split('|').next().unwrap_or_default();
    let first = bars.place(keep.at);
    let first = first.split('|').next().unwrap_or_default();
    let place = match first == last {
        true => format!("bar {first}"),
        false => format!("bars {first}-{last}"),
    };
    let tracks: Vec<String> = keep.tracks().map(|id| before.names.name(id)).collect();
    let mut lines = vec![format!(
        "Kept {} of what was heard, as {place} of {}.",
        so_many(keep.bars),
        few(&tracks)
    )];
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
    let players: Vec<String> = players.map(|id| before.names.name(*id)).collect();
    if !players.is_empty() {
        lines.push(format!(
            "Players that went with those clips: {}. An undo brings them back, but stopped.",
            few(&players)
        ));
    }
    if !keep.left_out.is_empty() {
        lines.push(format!(
            "The automation those clips had isn't kept, for {}.",
            settings(&before.names, &keep.left_out)
        ));
    }
    lines.push("Settings that were moved while it played aren't kept yet.".into());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last bars with an `at` would put them where the earlier ones belong.
    #[test]
    fn too_much_says_how_to_ask_for_the_earlier_bars_too() {
        let song = song::Song::new(std::sync::Arc::new(song::Nodes::default()));
        let says =
            |bars| why_not(CantKeep::TooMuch { bars }, "last 8 bars", song.records()).to_string();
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

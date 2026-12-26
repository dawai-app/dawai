//! Whether what's launched will stay shifted against what else goes round. Only to say so: nothing is refused.
use crate::Call;
use crate::about::{shown_name, time_in};
use crate::names::Names;
use crate::places::Bars;
use song::{Id, Records};
use stage::{Act, Asked, OnTrack, Place, Stage};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use time::Ticks;

/// What the tracks will play once all that's waiting up to this moment has landed, as far as it's known now: each launched
/// clip, and the running tick it began on.
fn launched_by(stage: &Stage, at: Ticks) -> BTreeMap<Id, (Id, Ticks)> {
    let mut all = BTreeMap::new();
    for line in stage.tracks() {
        if let OnTrack::Clip { clip, since, .. } = line.plays
            && !line.is_gone
        {
            all.insert(line.track, (clip, since));
        }
    }
    let mut waiting = stage.waiting();
    waiting.retain(|line| line.lands.is_some_and(|lands| lands.running <= at));
    waiting.sort_by_key(|line| (line.lands.map(|lands| lands.running), line.number));
    for line in waiting {
        let since = line.lands.map_or(at, |lands| lands.running);
        for act in line.acts {
            match act {
                Act::Launch { clip } => {
                    if let Some(track) = stage.song().records().get(clip).and_then(|r| r.owner()) {
                        all.insert(track, (clip, since));
                    }
                }
                Act::Silence { track } | Act::Back { track: Some(track) } => {
                    all.remove(&track);
                }
                Act::Back { track: None } => all.clear(),
                _ => {}
            }
        }
    }
    all
}

/// How far into its round the longest thing that goes round is at this moment, and how long that round is. The same choice
/// as for `"when": "loop"`: the bars that loop, or else the longest clip, and of two as long the one launched first.
fn round_at(stage: &Stage, others: &[(Id, Ticks)], at: Place) -> Option<(i64, i64)> {
    let clips = others.iter().filter_map(|(clip, since)| {
        let records: &Records = stage.sound();
        let records = match records.get(*clip) {
            Some(_) => records,
            None => stage.song().records(),
        };
        let long = time_in(records, *clip, "loop").filter(|long| long.0 > 0)?.0;
        let from = time_in(records, *clip, "from").map_or(0, |from| from.0);
        let into = (from + (at.running.0 - since.0).max(0)).rem_euclid(long);
        Some((long, *since, *clip, into))
    });
    let clip = clips.min_by_key(|(long, since, clip, _)| (Reverse(*long), *since, *clip));
    let bars = stage.course().goes_round();
    let bars = bars.filter(|(from, to)| *from <= at.song && at.song < *to);
    let bars = bars.map(|(from, to)| (at.song.0 - from.0, to.0 - from.0));
    match (bars, clip) {
        (Some((into, long)), clip) if clip.is_none_or(|(clip, ..)| long >= clip) => {
            Some((into, long))
        }
        (_, clip) => clip.map(|(long, _, _, into)| (into, long)),
    }
}

/// `bar 3 of the 4 that go round`.
fn where_in(records: &Records, at: Ticks, into: i64, long: i64) -> String {
    let bars = Bars::of_clip_at(records, at);
    let one = bars.read_length("1 bar").map_or(0, |bar| bar.0);
    if one > 0 && long % one == 0 {
        let partway = if into % one == 0 {
            ""
        } else {
            "partway through "
        };
        match long / one {
            1 => format!("{partway}the bar that goes round"),
            of => format!("{partway}bar {} of the {of} that go round", into / one + 1),
        }
    } else {
        let (into, long) = (bars.length(Ticks(into)), bars.length(Ticks(long)));
        format!("{into} into the {long} that go round")
    }
}

/// One sentence if any clip this launches isn't in step with the others: the time since their round began isn't a whole
/// number of its own loops.
pub fn says(call: &Call, acts: &[Act], asked: &Asked) -> Option<String> {
    let stage = call.dawai.stage();
    let records = stage.song().records();
    // Of several for one track, the last one counts.
    let new: BTreeMap<Id, Id> = acts
        .iter()
        .filter_map(|act| match act {
            Act::Launch { clip } => Some((records.get(*clip)?.owner()?, *clip)),
            _ => None,
        })
        .collect();
    if new.is_empty() {
        return None;
    }
    let at = match &asked.waiting {
        // Nothing is known of one that waits for a file, or for a bar the song doesn't get to.
        Some(waiting) => waiting.lands?,
        None => stage.now(),
    };
    let mut others = launched_by(stage, at.running);
    others.retain(|track, _| !new.contains_key(track));
    let others: Vec<(Id, Ticks)> = others.into_values().collect();
    let (into, long) = round_at(stage, &others, at)?;
    let loops = |clip: &Id| time_in(records, *clip, "loop").map_or(0, |own| own.0);
    // The one with the longest loop, because what's to be done differs for it.
    let (own, shifted) = new
        .values()
        .map(|clip| (loops(clip), *clip))
        .filter(|(own, _)| *own > 0 && into % own != 0)
        .max_by_key(|(own, _)| *own)?;
    let (which, that) = match new.len() {
        1 => ("it".into(), "it"),
        _ => {
            let names = Names::new(records);
            let track = names.name(records.get(shifted)?.owner()?);
            let name = shown_name(records, shifted);
            (format!("{track}/{name}"), "that one")
        }
    };
    // `loop` goes by the longest, so one longer than the others would be going by itself.
    let advice = match own > long {
        true => format!(
            "Stop {that} first, and once that has landed, launch it with \"when\": \"loop\", and it comes in at the top."
        ),
        false => "\"when\": \"loop\" brings it in at the top.".into(),
    };
    let place = where_in(records, at.song, into, long);
    Some(format!(
        "That's {place}, so {which} isn't in step with them. {advice}"
    ))
}

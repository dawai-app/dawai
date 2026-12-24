//! What tracks play now, in words: a clip from the grid, nothing, or the song's timeline. `cue` changes it, and every other
//! tool says it where an agent would take something for heard that isn't.
use crate::about::shown_name;
use crate::names::Names;
use crate::places::Bars;
use serde_json::json;
use song::{Fact, Id, Kind, Records, Who};
use stage::{Act, OnTrack, Stage, TrackPlays, Waiting};

/// How many names one sentence has before it says how many more there are.
pub(crate) const MOST_NAMES: usize = 3;

/// `Bass`, `Bass and Pads`, or `Bass, Pads, Drums and 2 more`.
pub fn together(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        some if some.len() > MOST_NAMES => {
            let (first, rest) = some.split_at(MOST_NAMES);
            format!("{} and {} more", first.join(", "), rest.len())
        }
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// The tracks that don't play the timeline.
pub fn away(stage: &Stage) -> Vec<TrackPlays> {
    let mut all = stage.tracks();
    all.retain(|line| line.plays != OnTrack::Timeline);
    all
}

/// Whether this clip is what its track plays.
pub fn is_playing(stage: &Stage, clip: Id) -> Option<TrackPlays> {
    let plays = |on: &OnTrack| matches!(on, OnTrack::Clip { clip: one, .. } if *one == clip);
    let mut all = stage.tracks().into_iter();
    all.find(|line| plays(&line.plays) && !line.is_gone)
}

/// Whether it's playing, or a cue that's waiting launches it. Then nobody has to be told that it isn't heard.
pub fn is_or_will_be(stage: &Stage, clip: Id) -> bool {
    let launches = |line: &Waiting| line.acts.contains(&Act::Launch { clip });
    is_playing(stage, clip).is_some() || stage.waiting().iter().any(launches)
}

/// What a track does instead of playing the timeline, for its line in `look`: `plays Answer from the grid since bar 13, by
/// Juniper`. Nothing if it plays the timeline and waits for nothing.
pub fn on_track(stage: &Stage, track: Id, name_of: &dyn Fn(&Who) -> String) -> Option<String> {
    let bars = Bars::of_song(stage.sound());
    let line = away(stage).into_iter().find(|line| line.track == track);
    let plays = line.map(|line| {
        let since = bars.bar(line.told_at.unwrap_or_default());
        match &line.plays {
            _ if line.is_gone => "silent, because the clip it played was removed".to_string(),
            OnTrack::Clip { clip, by, .. } => {
                let clip = shown_name(stage.sound(), *clip);
                let by = name_of(by);
                format!("plays {clip} from the grid since bar {since}, by {by}")
            }
            OnTrack::Nothing { by } => format!("stopped since bar {since}, by {}", name_of(by)),
            OnTrack::Timeline => String::new(),
        }
    });
    let waits = stage.waiting().into_iter();
    let waits = waits.filter(|one| one.held && one.tracks.contains(&track));
    let files = waits.flat_map(|one| files_of(stage, &one, track));
    let waits = files.map(|file| format!("waits for {}", recording(stage.song().records(), &file)));
    let all: Vec<String> = plays.into_iter().chain(waits.take(1)).collect();
    (!all.is_empty()).then(|| all.join(", "))
}

/// The recordings that a launch on this track still waits for.
fn files_of(stage: &Stage, cue: &Waiting, track: Id) -> Vec<String> {
    let records = stage.song().records();
    let clips = cue.acts.iter().filter_map(|act| match act {
        Act::Launch { clip } => Some(*clip),
        _ => None,
    });
    let on_it = |clip: &Id| records.get(*clip).and_then(|clip| clip.owner()) == Some(track);
    let clips = clips.filter(on_it);
    clips.flat_map(|clip| loading(stage, clip)).collect()
}

/// The recordings that have to be loaded before this clip can be launched, because the change that makes it waits for them.
pub fn loading(stage: &Stage, clip: Id) -> Vec<String> {
    let Some(maker) = stage.maker(clip) else {
        return vec![];
    };
    let line = stage.waiting().into_iter().find(|one| one.number == maker);
    let files = line.map_or(vec![], |line| line.loading);
    files.iter().map(|file| file.to_string()).collect()
}

/// `the recording "Vocal"`: what the song calls it, or else its file.
pub fn recording(records: &Records, file: &str) -> String {
    let is_it = |id: &Id| {
        let sample = records.get(*id);
        sample.is_some_and(|sample| sample.get("file").and_then(|it| it.text()) == Some(file))
    };
    let sample = records.of(Kind::Sample).map(|(id, _)| id).find(is_it);
    let name = sample.map_or_else(|| file.to_string(), |id| shown_name(records, id));
    format!("the recording \"{name}\"")
}

/// The clips on the timeline that a change is about and that nobody hears now, because their track plays something else: a
/// line for each track. One that's about to be given back is heard soon enough.
pub fn covered(stage: &Stage, number: u64) -> Vec<String> {
    let away = away(stage);
    if away.is_empty() {
        return vec![];
    }
    let records = stage.song().records();
    let names = Names::new(records);
    let on_timeline = |fact: &Fact| {
        let mut at = fact.id();
        while at.kind() != Kind::Clip {
            at = records.get(at)?.owner()?;
        }
        let clip = records.get(at)?;
        clip.get("at").and_then(|_| clip.owner())
    };
    let facts = stage.song().change(number).map(|change| &change.facts);
    let tracks: Vec<Id> = facts
        .into_iter()
        .flatten()
        .filter_map(on_timeline)
        .collect();
    let waiting = stage.waiting();
    let given_back = |track: Id| {
        let mut acts = waiting.iter().flat_map(|one| &one.acts);
        acts.any(
            |act| matches!(act, Act::Back { track: one } if one.is_none_or(|one| one == track)),
        )
    };
    let lines = away
        .iter()
        .filter(|line| tracks.contains(&line.track) && !given_back(line.track));
    let lines = lines.map(|line| {
        let track = names.name(line.track);
        let does = match &line.plays {
            _ if line.is_gone => "is silent now".into(),
            OnTrack::Clip { clip, .. } => {
                format!("plays {} from the grid now", shown_name(records, *clip))
            }
            _ => "is stopped now".to_string(),
        };
        let name = json!(track);
        format!(
            "{track} {does}, so this isn't heard until it's given back: cue {{\"back\": {name}}}"
        )
    });
    lines.collect()
}

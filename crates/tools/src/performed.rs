//! What tracks play now, in words: a clip from the grid, nothing, or the song's timeline. And which settings are where a hand, a
//! ramp or a player moved them. `cue` changes both, and every other tool says it where an agent would take something for heard
//! that isn't.
use crate::about::shown_name;
use crate::names::Names;
use crate::places::Bars;
use crate::places::plain;
use serde_json::json;
use song::{Fact, Id, Kind, Records, Setting, Value, Who};
use stage::{Act, IsSet, OnTrack, SettingTaken, Stage, Taker, TrackGiven, TrackPlays, Waiting};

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

/// What there is to know once to say of every track what it does.
pub struct Playing {
    away: Vec<TrackPlays>,
    waiting: Vec<Waiting>,
    /// The tracks whose notes come from a player.
    given: Vec<TrackGiven>,
    /// The bars that are heard.
    bars: Bars,
}

impl Playing {
    pub fn of(stage: &Stage) -> Playing {
        Playing {
            away: away(stage),
            waiting: stage.waiting(),
            given: stage.given(),
            bars: Bars::of_song(stage.sound()),
        }
    }
}

/// What a track does instead of playing the timeline, for its line in `look`: `plays Answer from the grid since bar 13, by
/// Juniper`, and the player that gives it its notes. Nothing if it plays the timeline as it's written and waits for nothing.
pub fn on_track(
    stage: &Stage,
    playing: &Playing,
    track: Id,
    name_of: &dyn Fn(&Who) -> String,
) -> Option<String> {
    let bars = &playing.bars;
    let line = playing.away.iter().find(|line| line.track == track);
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
    let waits = playing.waiting.iter();
    let waits = waits.filter(|one| one.held && one.tracks.contains(&track));
    let files = waits.flat_map(|one| files_of(stage, one, track));
    let waits = files.map(|file| format!("waits for {}", recording(stage.song().records(), &file)));
    let given = playing.given.iter().find(|given| given.track == track);
    let given = given.map(|given| {
        let player = shown_name(stage.sound(), given.player);
        match given.is_late {
            true => format!("{player} gives its notes, but isn't ready, so what's written plays"),
            false => format!("{player} gives its notes"),
        }
    });
    let all = plays.into_iter().chain(given).chain(waits.take(1));
    let all: Vec<String> = all.collect();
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

/// `the recording "Vocal"`, as the song calls it. What it has in `file` is a fingerprint, and would tell nobody anything.
pub fn recording(records: &Records, file: &str) -> String {
    let is_it = |id: &Id| {
        let sample = records.get(*id);
        sample.is_some_and(|sample| sample.get("file").and_then(|it| it.text()) == Some(file))
    };
    let sample = records.of(Kind::Sample).map(|(id, _)| id).find(is_it);
    match sample {
        Some(id) => format!("the recording \"{}\"", shown_name(records, id)),
        // Its sample is out of the song already, such as when that was undone and still sounds.
        None => "a recording".into(),
    }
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

/// A value that nobody chose, with only as many digits as say something: 606.146 Hz is 606 Hz.
pub fn on_the_way(value: f64) -> f64 {
    format!("{value:.2e}").parse().unwrap_or(value)
}

/// The same for whatever a setting holds.
pub fn rounded(value: Value) -> Value {
    match value {
        Value::Number(x) => on_the_way(x).into(),
        other => other,
    }
}

/// Where a setting that was moved is now, as the song would have it.
pub fn value_now(stage: &Stage, line: &SettingTaken) -> Option<Value> {
    match &line.is {
        IsSet::Still(value) => Some(value.clone()),
        IsSet::Line { from, to } if !line.is_moving && from.0 < to.0 => Some(to.1.into()),
        IsSet::Line { .. } => {
            let is = stage.is_at(line.node, &line.setting)?;
            Some(on_the_way(is.into()).into())
        }
        // A player can move switches and choices too.
        IsSet::Loop { .. } => stage.is_stored_at(line.node, &line.setting).map(rounded),
    }
}

/// Who moved it, and the bar they took it at: `Robin moved it by hand at bar 13`, or `Juniper's ramp is taking it to 90 %, since bar 23`.
pub fn moved_by(
    line: &SettingTaken,
    setting: &Setting,
    names: &Names,
    name_of: &dyn Fn(&Who) -> String,
) -> String {
    let who = name_of(&line.line.who);
    let bar = names.bars().bar(line.line.told_at);
    match &line.line.by {
        Taker::Hand { on: Some(_), .. } => format!("{who} has a hand on it, since bar {bar}"),
        Taker::Hand { on: None, .. } => format!("{who} moved it by hand at bar {bar}"),
        Taker::Ramp { to, .. } if line.is_moving => {
            let to = setting.write(to.1, names.notes);
            format!("a ramp by {who} is taking it to {to}, since bar {bar}")
        }
        Taker::Ramp { .. } => format!("a ramp by {who} from bar {bar} left it there"),
        Taker::Player { player } => {
            let player = shown_name(names.records, *player);
            format!("{player}, a player of {who}, moves it")
        }
        Taker::Left { .. } => format!("a player of {who} left it there at bar {bar}"),
    }
}

/// The settings that a change is about and that nobody hears it on, because they're where something moved them. A line for each
/// of the first few. One that's about to be given back is heard soon enough.
pub fn moved(
    stage: &Stage,
    number: u64,
    me: &Who,
    name_of: &dyn Fn(&Who) -> String,
) -> Vec<String> {
    let taken = stage.settings();
    let Some(change) = stage.song().change(number).filter(|_| !taken.is_empty()) else {
        return vec![];
    };
    let records = stage.song().records();
    // A curve, or one of its points.
    let of_curve = |id: Id| {
        let curve = match id.kind() {
            Kind::Point => records.get(id)?.owner()?,
            _ => id,
        };
        let curve = records.get(curve)?;
        Some((
            curve.get("node")?.id()?,
            curve.get("setting")?.text()?.to_string(),
        ))
    };
    let about = |fact: &Fact| match (fact, fact.id().kind()) {
        (Fact::Set { id, field, .. }, Kind::Node) => {
            let setting = field.to_string().strip_prefix("set.")?.to_string();
            Some((*id, setting))
        }
        (_, Kind::Curve | Kind::Point) => of_curve(fact.id()),
        _ => None,
    };
    let about: Vec<(Id, String)> = change.facts.iter().filter_map(about).collect();
    let waiting = stage.waiting();
    let given_back = |line: &SettingTaken| {
        let mut acts = waiting.iter().flat_map(|one| &one.acts);
        acts.any(|act| match act {
            Act::GiveBack { node, setting } => (*node, setting) == (line.node, &line.setting),
            Act::AutomationOn { track } => {
                line.has_curve && (track.is_none() || records.track_of(line.node) == *track)
            }
            _ => false,
        })
    };
    let names = Names::new(records);
    let coming = stage.coming_back();
    let lines = taken.iter().filter(|line| {
        let mut about = about.iter();
        about.any(|(node, setting)| (*node, setting) == (line.node, &line.setting))
            // A hold on a node that a swap replaces with one in another unit isn't on what's set: that's heard.
            && (line.is_in_the_songs_unit || line.is_in_the_unit_it_went_with)
            && !given_back(line)
    });
    let lines = lines.take(MOST_NAMES).map(|line| {
        let name = names.setting(line.node, &line.setting);
        let who = name_of(&line.line.who);
        if let Taker::Hand { on: Some(_), .. } = line.line.by {
            return format!("{who} has a hand on {name}, so this isn't heard now");
        }
        let mut coming = coming.iter();
        if let Some(it) = coming.find(|it| (it.node, &it.setting) == (line.node, &line.setting)) {
            let when = it.at.map(|at| format!(" from {}", names.bars().place(at.song)));
            let when = when.unwrap_or(", at the next jump or Play".into());
            return format!(
                "{name} was moved by {who}, so this isn't heard until its automation is on again{when}"
            );
        }
        let word = if line.has_curve { "automation_on" } else { "back" };
        let called = json!(plain(&name));
        // What someone else moved isn't for an agent to take from them.
        let then = match line.line.who == *me {
            true => ": ",
            false => ". If they agree: ",
        };
        format!("{name} was moved by {who}, so this isn't heard until it's given back{then}cue {{\"{word}\": {called}}}")
    });
    lines.collect()
}

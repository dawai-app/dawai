//! What a reply says of sound that goes round through a Delay.
use crate::about::{few, in_order, info, shown_name, track_of};
use crate::look::values::Reading;
use song::{FeedsBack, Id, Kind, Records, Setting, Value};
use std::collections::BTreeSet;

/// The most ways round a reply names.
const MOST: usize = 3;
/// What comes round is read a block late, and between samples. So this is the least, besides what else is late.
const LEAST_MS: f64 = 0.8;

/// `The sound now feeds back: Delay > Filter > Delay, once every 20 ms`, for each way round that one of these is on.
pub fn now(reading: &Reading, cables: &[Id]) -> Vec<String> {
    let mut seen: BTreeSet<BTreeSet<Id>> = BTreeSet::new();
    let ways = cables
        .iter()
        .filter_map(|cable| reading.song.feeds_back(*cable));
    let ways = ways.filter(|way| seen.insert(way.nodes.iter().copied().collect()));
    ways.take(MOST).map(|way| one(reading, &way)).collect()
}

fn one(reading: &Reading, FeedsBack { nodes, way }: &FeedsBack) -> String {
    let song = reading.song;
    let is_on = |id: Id| song.value(id, "on") != Some(Value::Switch(false));
    let name = |id: Id| shown_name(song, id);
    let known = nodes.iter().filter_map(|id| Some((*id, info(song, *id)?)));
    let (delays, others): (Vec<_>, Vec<_>) = known.partition(|(_, info)| info.late_on_purpose);
    if let Some((off, _)) = delays.iter().find(|(id, _)| !is_on(*id)) {
        return format!("{} is off, so it doesn't feed back yet: {way}", name(*off));
    }
    let time = |id: Id, setting: &Setting| {
        let set = song.value(id, "set.time").or(setting.start.clone());
        set?.number()
    };
    let times = delays
        .iter()
        .filter_map(|(id, info)| time(*id, info.setting("time")?));
    let time: f64 = times.sum();
    let written = |ms: f64| {
        let setting = delays.first().and_then(|(_, info)| info.setting("time"));
        setting.map_or_else(|| format!("{ms} ms"), |s| s.write(ms, reading.names.notes))
    };
    let mut says = format!("The sound now feeds back: {way}, once every ");
    // A node that's off lets its sound through just as late.
    let late: Vec<_> = others
        .iter()
        .filter(|(_, info)| info.delays > 0.0)
        .collect();
    let least = LEAST_MS + late.iter().map(|(_, info)| info.delays).sum::<f64>();
    if late.is_empty() || time >= least {
        says += &written(time);
        let follows = |id: Id| song.value(id, "set.follow") == Some(Value::Switch(true));
        let boxed = |id: Id| {
            let holder = song.get(id).and_then(|node| node.owner());
            holder.is_some_and(|holder| holder.kind() == Kind::Node)
        };
        if delays.iter().any(|(id, _)| follows(*id) && boxed(*id)) {
            says += " at C4, and it follows the note";
        }
        return says;
    }
    let each: Vec<String> = late
        .iter()
        .map(|(id, info)| format!("{} is {} late", name(*id), written(info.delays)))
        .collect();
    says += &format!(
        "{}. It can't be {}, because {}",
        written(least.ceil()),
        written(time),
        few(&each)
    );
    says
}

/// The cables into this Delay. Nothing for any other node.
pub fn into(records: &Records, delay: Id) -> Vec<Id> {
    if !info(records, delay).is_some_and(|info| info.late_on_purpose) {
        return vec![];
    }
    let cables = records.naming_of(delay, Kind::Cable);
    let into = cables.filter(|cable| {
        let to = records.value(*cable, "to").and_then(|to| to.id());
        to == Some(delay)
    });
    into.collect()
}

/// For bars of the timeline. The sound before them is played too, but only from a few seconds before.
pub fn heard_from_later(records: &Records, heard: &[Id], from: f64, bar: i64, all: bool) -> String {
    // Then it's played from the start of the song.
    if from <= 4.0 {
        return String::new();
    }
    let mut tracks = tracks(records);
    tracks.retain(|id| all || heard.contains(id));
    let names: Vec<String> = tracks.iter().map(|id| shown_name(records, *id)).collect();
    let feed = match names.len() {
        0 => return String::new(),
        1 => "feeds",
        _ => "feed",
    };
    format!(
        "\n\n{} {feed} back, so this can differ from the whole song: it was started a few seconds before bar {bar}.",
        few(&names)
    )
}

/// The tracks where sound goes round through a Delay that's on, in the song's order.
pub fn tracks(records: &Records) -> Vec<Id> {
    let goes_round = |delay: Id| {
        let cables = into(records, delay).into_iter();
        let mut ways = cables.filter_map(|cable| records.feeds_back(cable));
        ways.any(|way| {
            let mut delays = way.nodes.iter().filter(|id| {
                let info = info(records, **id);
                info.is_some_and(|info| info.late_on_purpose)
            });
            delays.all(|id| records.value(*id, "on") != Some(Value::Switch(false)))
        })
    };
    let nodes = records.of(Kind::Node).map(|(id, _)| id);
    let on: BTreeSet<Id> = nodes
        .filter(|id| goes_round(*id))
        .filter_map(|id| track_of(records, id))
        .collect();
    let mut all = in_order(records, Kind::Track);
    all.retain(|id| on.contains(id));
    all
}

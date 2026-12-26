//! What moves a sound by the song's own time, such as a slow LFO. Bars that are kept somewhere else meet it at another point of its
//! cycle, so they sound different there.
use song::{Id, Kind, Record, Records, Value};
use std::collections::BTreeSet;
use time::TICKS_PER_QUARTER;

/// It's slow if its cycle is longer than this many beats. A faster one is heard as part of the sound.
const SLOW: f64 = 1.0;

/// How a node goes by the song's time.
pub(super) enum Sways {
    /// Round and round, once in so many beats.
    Cycle(f64),
    /// It has something else at each place, for so many beats.
    NeverTheSame(f64),
}

impl Sways {
    /// None for a node that sounds the same anywhere. In a Notes box each goes by its note's own time.
    pub fn of(song: &Records, node: Id) -> Option<Sways> {
        let record = song.get(node)?;
        let is_on = record.get("on") != Some(&Value::Switch(false));
        if !is_on || record.owner()?.kind() == Kind::Node {
            return None;
        }
        let info = song.nodes().get(record.get("is")?.text()?)?;
        let beats = |id: &str| {
            info.setting(id).filter(|of| of.unit == "beats")?;
            match song.value(node, &format!("set.{id}"))? {
                Value::Number(beats) => Some(beats),
                _ => None,
            }
        };
        let is_on_beat = || song.value(node, "set.when") == Some("Beat".into());
        let cycle = beats("cycle").map(Sways::Cycle);
        cycle.or_else(|| {
            beats("every")
                .filter(|_| is_on_beat())
                .map(Sways::NeverTheSame)
        })
    }

    /// Whether what's put this many ticks further along meets it at another point, and slowly enough to be told.
    fn is_another(&self, further: i64) -> bool {
        let further = further as f64 / TICKS_PER_QUARTER as f64;
        match self {
            Sways::Cycle(beats) if *beats > SLOW => {
                let into = further.rem_euclid(*beats);
                // A thousandth of a cycle is rounding, and nobody hears it.
                into.min(beats - into) > beats / 1_000.0
            }
            Sways::NeverTheSame(beats) => *beats > SLOW && further != 0.0,
            Sways::Cycle(_) => false,
        }
    }
}

/// Each of these tracks with a node that will be at another point than it was heard at, if the bars are put this many ticks further
/// along. Bars that were heard in several rounds have a number for each.
pub(super) fn differ(
    song: &Records,
    tracks: &BTreeSet<Id>,
    further: &BTreeSet<i64>,
) -> Vec<(Id, Id)> {
    let nodes = song.of(Kind::Node).map(|(node, _)| node);
    let differs = |node: &Id| {
        let sways = Sways::of(song, *node);
        sways.is_some_and(|sways| further.iter().any(|by| sways.is_another(*by)))
    };
    let all = nodes.filter(differs).flat_map(|node| {
        let heard = heard_on(song, node);
        heard.into_iter().map(move |track| (track, node))
    });
    let mut all: Vec<(Id, Id)> = all.filter(|(track, _)| tracks.contains(track)).collect();
    all.sort_unstable();
    all
}

/// The tracks where it changes a sound: its own, or wherever what it moves is, also by way of other controls.
fn heard_on(song: &Records, node: Id) -> BTreeSet<Id> {
    let gives_sound = |node: Id| {
        let is = song.get(node).and_then(|record| record.get("is")?.text());
        is.and_then(|is| song.nodes().get(is))
            .is_some_and(|info| info.gives_sound)
    };
    let (mut tracks, mut seen, mut next) = (BTreeSet::new(), BTreeSet::new(), vec![node]);
    while let Some(node) = next.pop() {
        if !seen.insert(node) {
            continue;
        }
        if gives_sound(node) {
            tracks.extend(song.track_of(node));
            continue;
        }
        let id = |cable: &Record, end: &str| cable.get(end).and_then(Value::id);
        let cables = song.naming_of(node, Kind::Cable);
        let cables = cables.filter_map(|cable| song.get(cable));
        next.extend(
            cables
                .filter(|cable| id(cable, "from") == Some(node))
                .filter_map(|cable| id(cable, "to")),
        );
    }
    tracks
}

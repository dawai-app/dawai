//! A Stutter that began in silence repeats silence, and nothing in the song says so. It shows in the sound: what goes into
//! the Stutter is heard, and what it gives isn't. A Stutter passes its sound on, or repeats a piece of it just as loud, so
//! then the piece it caught had nothing in it.
//!
//! Both are rendered from the song's start. `hear` itself starts a few seconds early, and a Stutter that's held there would
//! catch another piece than when the song plays.
use super::in_time::Heard;
use super::silence::{Silence, Why, is_moved};
use super::{MOST, Sound};
use crate::about::{info, track_of};
use crate::names::Names;
use song::{Id, Kind, Value};
use std::time::Instant;
use time::Ticks;

/// What goes into it is far from silent at least once, so that it can't be the smoothing of a few ms.
const HEARD: f32 = 0.01; // -40 dB
/// What `measure` calls silent.
const SILENT: f32 = 0.001; // -60 dB

/// A Stutter on one of the tracks that are listened to.
struct Stutter {
    /// The track's place among them, from 0.
    place: usize,
    track: Id,
    node: Id,
    /// The nodes its sound comes from: such as an instrument, and what's sent to the track.
    sources: Vec<Id>,
    name: String,
}

/// What to look at again, if one of these tracks is silent and nothing in the song says why.
#[derive(Default)]
pub(super) struct Stutters {
    /// Where the bars begin, in seconds after the song's start, and where they end.
    begins: f64,
    to: Ticks,
    all: Vec<(Stutter, Why)>,
}

impl Stutters {
    pub fn of(names: &Names, tracks: &[Id], (from, to): (Ticks, Ticks)) -> Stutters {
        let records = names.records;
        let mut all = vec![];
        for (node, _) in records.of(Kind::Node) {
            let Some(info) = info(records, node).filter(|info| info.id == "stutter") else {
                continue;
            };
            let track = track_of(records, node);
            let Some(place) = tracks.iter().position(|&one| Some(one) == track) else {
                continue;
            };
            // With `fade` up it also goes quiet a while after catching a sound.
            let fade = records.value(node, "set.fade");
            let fades = fade.as_ref().and_then(Value::number).unwrap_or(0.0) > 0.0;
            if fades || is_moved(records, node, "fade") {
                continue;
            }
            let cables = records.naming_of(node, Kind::Cable).filter_map(|id| {
                let cable = records.get(id)?;
                let is_here = cable.get("to")?.id()? == node
                    && Some(&cable.get("into")?.text()?) == info.inputs.first();
                is_here.then(|| cable.get("from")?.id())?
            });
            let sources: Vec<Id> = cables.filter(|from| from.kind() == Kind::Node).collect();
            let track = tracks[place];
            let stutter = Stutter {
                place,
                track,
                node,
                sources,
                name: names.name(node),
            };
            all.push((stutter, Why::new(names, track, Some((from, to)))));
        }
        Stutters {
            begins: stage::time_map(records).seconds(from).0,
            to,
            all,
        }
    }

    /// The tracks that are silent because of this, each with its Stutter's name. It renders the song up to the end of
    /// the bars a few times for each, so only while there's time, and a track that isn't certain is left out. `called` is when an agent asked.
    pub fn repeating(
        &self,
        sound: &mut dyn Sound,
        heard: &Heard,
        called: Instant,
    ) -> Vec<(Id, String)> {
        let mut found: Vec<(Id, String)> = vec![];
        // A render that ended early isn't of the same bars, and what broke is a better reason.
        if heard.ended.is_some() || !heard.broken.is_empty() {
            return found;
        }
        for (stutter, why) in &self.all {
            // The final mix comes first.
            let numbers = heard.numbers.get(stutter.place + 1);
            let pitches = heard.pitches.get(stutter.place);
            let is_unclear = numbers.is_some_and(|its| its.peak.is_none())
                && pitches.is_some_and(|its| why.is(its) == Silence::Unclear);
            if !is_unclear || found.iter().any(|(track, _)| *track == stutter.track) {
                continue;
            }
            let mut gets_above = |node: Id, level: f32| {
                // Only early enough that the answer still gets there.
                if called.elapsed() > MOST / 3 {
                    return None;
                }
                let mut played = sound.leaves(self.to, node)?;
                // Only what's in the bars counts.
                let mut before = (self.begins * f64::from(played.rate())).round() as usize;
                while let Some(pieces) = played.piece() {
                    // The final mix, and then what the node gives.
                    let its = pieces.get(1)?;
                    let skipped = before.min(its.len());
                    before -= skipped;
                    let mut its = its[skipped..].iter().flatten();
                    if its.any(|sample| sample.abs() > level) {
                        return Some(true);
                    }
                    if called.elapsed() > MOST / 2 {
                        return None;
                    }
                }
                played.broken().is_empty().then_some(false)
            };
            // One that's heard is enough. Two don't take each other away.
            let is_fed =
                (stutter.sources.iter()).any(|&from| gets_above(from, HEARD) == Some(true));
            if is_fed && gets_above(stutter.node, SILENT) == Some(false) {
                found.push((stutter.track, stutter.name.clone()));
            }
        }
        found
    }
}

/// What `hear` says of a track that this is why it's silent.
pub(super) fn says(name: &str) -> String {
    format!(
        "silent. {name} repeats silence: what it caught when it began had no sound in it. Let it begin where something \
         sounds"
    )
}

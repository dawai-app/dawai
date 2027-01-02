//! How loud a Notes box was heard on its old track, so that it needn't come in quieter than that on another one.
//!
//! That's only known between two plain tracks: see [`Plain`]. Whenever something else could make it louder there, nothing is
//! known, and [`comes_beside`](super::comes_beside) does what it does for any box.
use super::{cables_to_level, gives_sound, highest, is, level_of, lifts, points_of};
use song::{Hold, Id, Kind, Part, Record, Records, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The effects that give half as much when half as much comes in, or less. After any other, such as a Drive or a Compressor,
/// a source that's turned down is still nearly as loud. A new effect counts as one of those until it's in here.
/// That also keeps it off while two sounds are measured: see [`goes_by_loudness`].
pub(super) const IN_STEP: [&str; 12] = [
    "chorus", "delay", "echo", "eq", "filter", "gate", "level", "multiply", "phaser", "room",
    "stutter", "width",
];

/// A Notes box on a plain track.
#[derive(PartialEq)]
pub struct Heard {
    track: Plain,
    /// Each thing in the box, and all that sets, moves or plays it.
    has: BTreeMap<Id, Record>,
}

/// A track that does nothing to a box's sound but turn it up or down: the box goes into its own mute, that into its own level,
/// and that's the only way on to one other track. It's never muted, its pan stands still, and it's known how far its level goes.
#[derive(PartialEq)]
struct Plain {
    track: Id,
    to: Id,
    pan: f64,
    /// The lowest and the highest that its level gets, with its curves and with what's connected to it.
    lowest: f64,
    highest: f64,
}

impl Heard {
    /// Read it before the box goes. `all` is the box and what's in it. Nothing if its track isn't a plain one.
    pub fn of(records: &Records, all: &[Id]) -> Option<Heard> {
        let track = Plain::of(records, *all.first()?)?;
        let kinds = [Kind::Cable, Kind::Curve, Kind::Entry, Kind::Player];
        let mut has = BTreeMap::new();
        for id in all {
            let naming = kinds.iter().flat_map(|kind| records.naming_of(*id, *kind));
            let curves = records.naming_of(*id, Kind::Curve);
            let points = curves.flat_map(|curve| records.naming_of(curve, Kind::Point));
            for id in naming.chain(points).chain([*id]) {
                has.insert(id, records.get(id)?.clone());
            }
        }
        Some(Heard { track, has })
    }

    /// By how many dB the box has to go down where it is now, so that at its loudest it's no louder than it was heard. Nothing if
    /// that isn't known.
    ///
    /// A source that's off and is lifted loses its cut from the lift, so its quieter moments go down by less. That's how dawai's own
    /// Clap comes to a higher track.
    pub fn enough(&self, records: &Records, all: &[Id]) -> Option<f64> {
        let here = Plain::of(records, *all.first()?)?;
        if (here.to, here.pan) != (self.track.to, self.track.pan) {
            return None;
        }
        let louder = here.highest - self.track.lowest;
        if louder <= 0.0 {
            return Some(0.0);
        }
        // Its sources have to go down then, and what comes out of the box by as much.
        let mut over: f64 = 0.0;
        for id in all {
            let is = is(records, *id)?;
            let info = records.nodes().get(&is)?;
            if info.takes_sound() && !IN_STEP.contains(&is.as_str()) {
                return None;
            }
            if !info.gives_sound {
                continue;
            }
            // A quieter sound also moves or triggers something less, and that may be what holds the box back.
            let mut cables = cables_from(records, *id).into_iter();
            if cables.any(|(to, cable)| all.contains(&to) && !is_sound(records, to, cable)) {
                return None;
            }
            if !info.takes_sound() && !info.holds_nodes {
                let (start, _, high) = level_of(records, &is)?;
                if is_played(records, *id) {
                    return None;
                }
                // What's past the top of its range isn't heard, so that has to go first.
                over = over.max(highest(records, *id, start) - high);
            }
        }
        Some(louder + over)
    }
}

impl Plain {
    fn of(records: &Records, node: Id) -> Option<Plain> {
        let track = records.track_of(node)?;
        let own = |part| records.own_node(track, part);
        let (mute, level, out) = (own(Part::Mute)?, own(Part::Level)?, own(Part::Out)?);
        // Each has one way on.
        for (from, to) in [(node, mute), (mute, level), (level, out)] {
            match sound_from(records, from)[..] {
                [(goes, _)] if goes == to => {}
                _ => return None,
            }
        }
        let ways = sound_from(records, track);
        let [(to, cable)] = ways[..] else {
            return None;
        };
        let after = cable.get("tap").and_then(Value::text) == Some("after");
        if !after || to.kind() != Kind::Track || !sound_from(records, out).is_empty() {
            return None;
        }

        let mutes = points_of(records, mute, "mute").into_iter();
        let mut mutes = mutes
            .map(|(_, on)| on)
            .chain(records.value(mute, "set.mute"));
        // What a player's code gives isn't known.
        if is_played(records, mute) || is_played(records, level) {
            return None;
        }
        if mutes.any(|on| on.switch() != Some(false)) || moves_pan(records, level) {
            return None;
        }

        let is_a = is(records, level)?;
        let Hold::Number { low, high } = records.nodes().get(&is_a)?.setting("level")?.holds else {
            return None;
        };
        let set = |field| records.value(level, field)?.number();
        let points = points_of(records, level, "level").into_iter();
        let points = points.filter_map(|(_, value)| value.number());
        let numbers: Vec<f64> = points.chain(set("set.level")).collect();
        let mut lowest = numbers.iter().copied().reduce(f64::min)?;
        let mut highest = numbers.into_iter().reduce(f64::max)?;
        for (cable, amount) in cables_to_level(records, level) {
            // Nor is it known how loud a sound gets.
            if gives_sound(records, records.value(cable, "from")?.id()?) {
                return None;
            }
            highest += lifts(records, cable, amount);
            lowest -= lifts(records, cable, -amount);
        }
        Some(Plain {
            track,
            to,
            pan: set("set.pan")?,
            lowest: lowest.max(low),
            highest: highest.min(high),
        })
    }
}

fn moves_pan(records: &Records, level: Id) -> bool {
    let mut cables = records.naming_of(level, Kind::Cable);
    let moves = cables.any(|id| {
        records.get(id).is_some_and(|cable| {
            let here = cable.get("to").and_then(Value::id) == Some(level);
            here && cable.get("into").and_then(Value::text) == Some("pan")
        })
    });
    moves || !points_of(records, level, "pan").is_empty()
}

/// Whether a player plays one of its settings.
fn is_played(records: &Records, node: Id) -> bool {
    records.naming_of(node, Kind::Player).next().is_some()
}

/// The cables that start here, and where each goes.
fn cables_from(records: &Records, from: Id) -> Vec<(Id, &Record)> {
    let cables = records.naming_of(from, Kind::Cable);
    let cables = cables.filter_map(|id| {
        let cable = records.get(id)?;
        let starts_here = cable.get("from")?.id()? == from;
        starts_here.then_some((cable.get("to")?.id()?, cable))
    });
    cables.collect()
}

/// Whether this cable takes sound on to where it goes, and doesn't move or trigger something there.
pub(super) fn is_sound(records: &Records, to: Id, cable: &Record) -> bool {
    if to.kind() == Kind::Track {
        return true;
    }
    let into = cable.get("into").and_then(Value::text);
    let info = is(records, to).and_then(|is| records.nodes().get(&is));
    info.is_some_and(|info| {
        let takes = info.takes_sound() || info.holds_nodes;
        takes && into.is_some() && into == info.inputs.first().copied()
    })
}

fn sound_from(records: &Records, from: Id) -> Vec<(Id, &Record)> {
    let mut cables = cables_from(records, from);
    cables.retain(|(to, cable)| is_sound(records, *to, cable));
    cables
}

/// Whether what comes out of this effect isn't in step with what goes in, by its kind. A Gate isn't either: it shuts.
fn is_out_of_step(records: &Records, id: Id) -> bool {
    let is = is(records, id).unwrap_or_default();
    let info = records.nodes().get(&is);
    let is_effect =
        info.is_some_and(|info| info.gives_sound && info.takes_sound() && !info.only_sends_on);
    is_effect && (is == "gate" || !IN_STEP.contains(&&*is))
}

/// This track and all that its sound gets to.
fn on_the_way(records: &Records, track: Id) -> BTreeSet<Id> {
    let mut all = BTreeSet::new();
    let mut next = vec![track];
    while let Some(one) = next.pop() {
        if all.insert(one) {
            next.extend(records.goes_to(one).into_iter().map(|(to, _)| to));
        }
    }
    all
}

/// The effects on tracks, outside any box, that do more or less to this track's sound by how loud it is. They bring loud and quiet
/// closer together, or further apart, so with them on nobody can read from one try how far a sound has to go up or down. One whose
/// trigger comes from elsewhere isn't one of them: it does the same to any sound.
pub fn goes_by_loudness(records: &Records, track: Id) -> Vec<Id> {
    let way = on_the_way(records, track);
    let on_it = |id: Id| records.track_of(id).is_some_and(|its| way.contains(&its));
    let hears_others = |id: Id| {
        let mut cables = records.naming_of(id, Kind::Cable);
        cables.any(|cable| {
            let value = |field| records.value(cable, field);
            let end = |field| value(field).and_then(|end| end.id());
            let into = value("into");
            let is_trigger = into.as_ref().and_then(Value::text) == Some("trigger");
            end("to") == Some(id) && is_trigger && end("from").is_some_and(|from| !on_it(from))
        })
    };
    let all = records.of(Kind::Node).filter(|(id, node)| {
        let on_a_track = node.owner().is_some_and(|on| on.kind() == Kind::Track);
        let is_added = on_a_track && node.get("own").is_none();
        is_added && on_it(*id) && is_out_of_step(records, *id) && !hears_others(*id)
    });
    all.map(|(id, _)| id).collect()
}

/// Whether this track's sound isn't in step with its sources' levels for another reason: an effect in one of its boxes isn't, or the
/// sound triggers or moves something that it goes through.
pub fn goes_by_itself(records: &Records, track: Id) -> bool {
    let way = on_the_way(records, track);
    let on_it = |id: Id| records.track_of(id).is_some_and(|its| way.contains(&its));
    let mut nodes = records.of(Kind::Node).filter(|(id, node)| {
        let in_a_box = node.owner().is_some_and(|on| on.kind() == Kind::Node);
        in_a_box && records.track_of(*id) == Some(track)
    });
    if nodes.any(|(id, _)| is_out_of_step(records, id)) {
        return true;
    }
    records.of(Kind::Cable).any(|(_, cable)| {
        let end = |field| cable.get(field).and_then(Value::id);
        let (Some(from), Some(to)) = (end("from"), end("to")) else {
            return false;
        };
        on_it(from) && on_it(to) && gives_sound(records, from) && !is_sound(records, to, cable)
    })
}

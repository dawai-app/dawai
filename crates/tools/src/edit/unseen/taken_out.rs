//! A note or a point that an edit makes where someone else took one away, which the agent hasn't seen. Writing a whole clip
//! or curve as the agent knew it does that, and would bring it back without a word.
use crate::Seen;
use crate::about::info;
use crate::look::values::Reading;
use crate::places::Bars;
use song::{Change, Fact, Id, Kind, Record, Song, Step, Value, Who};
use std::collections::{BTreeMap, HashMap};
use time::Ticks;

/// What makes a note or a point the same one as another: not its id, which a new one never shares.
#[derive(PartialEq, Eq, Hash)]
enum Place {
    /// The clip, the start and the pitch.
    Note(Id, Ticks, i64),
    /// The node, the setting, the clip if the curve is in one, and the time. Not the curve: that may have gone and be new.
    Point(Id, String, Option<Id>, Ticks),
}

pub struct TakenOut<'a> {
    /// The one that's gone.
    pub gone: Id,
    /// The clip or curve the edit puts it back into.
    pub holder: Id,
    pub change: &'a Change,
    place: Place,
    record: &'a Record,
}

pub fn find<'a>(song: &'a Song, me: &Who, seen: &Seen, steps: &[Step]) -> Vec<TakenOut<'a>> {
    let made: HashMap<Id, &[(_, Value)]> = steps
        .iter()
        .filter_map(|step| match step {
            Step::Make { id, fields } => Some((*id, fields.as_slice())),
            _ => None,
        })
        .collect();
    let notes_or_points = |id: &Id| matches!(id.kind(), Kind::Note | Kind::Point);
    if !made.keys().any(notes_or_points) {
        return vec![];
    }
    let changes: Vec<&Change> = song.since(seen.all_told_up_to()).collect();
    // Curves that have gone since, for where their points were.
    let gone_curves: HashMap<Id, &Record> = changes
        .iter()
        .flat_map(|change| &change.facts)
        .filter_map(|fact| match fact {
            Fact::Gone(id, record) if id.kind() == Kind::Curve => Some((*id, record)),
            _ => None,
        })
        .collect();
    let curve_field = |curve: Id, name: &str| {
        let new = made.get(&curve);
        let new = new.and_then(|fields| fields.iter().find(|(field, _)| *field == name));
        let there = || song.records().get(curve)?.get(name);
        let gone = || gone_curves.get(&curve)?.get(name);
        new.map(|(_, value)| value)
            .or_else(there)
            .or_else(gone)
            .cloned()
    };
    // What a note or a point with these fields is, and what it's in.
    let place = |id: Id, field: &dyn Fn(&str) -> Option<Value>| {
        let holder = field("in")?.id()?;
        let at = field("at")?.time()?;
        let place = match id.kind() {
            Kind::Note => Place::Note(holder, at, field("pitch")?.whole()?),
            Kind::Point => {
                let node = curve_field(holder, "node")?.id()?;
                let setting = curve_field(holder, "setting")?.text()?.to_string();
                let clip = curve_field(holder, "in").and_then(|clip| clip.id());
                Place::Point(node, setting, clip, at)
            }
            _ => return None,
        };
        Some((place, holder))
    };
    let mut wanted: HashMap<Place, Id> = made
        .iter()
        .filter(|(id, _)| notes_or_points(id))
        .filter_map(|(id, fields)| {
            place(*id, &|name| {
                let found = fields.iter().find(|(field, _)| *field == name);
                found.map(|(_, value)| value.clone())
            })
        })
        .collect();
    let mut all = vec![];
    // Newest first: only the last one taken from a place counts.
    for change in changes.iter().rev() {
        for fact in &change.facts {
            let Fact::Gone(gone, record) = fact else {
                continue;
            };
            if !notes_or_points(gone) {
                continue;
            }
            let Some((place, _)) = place(*gone, &|name| record.get(name).cloned()) else {
                continue;
            };
            let Some((place, holder)) = wanted.remove_entry(&place) else {
                continue;
            };
            // Having seen what it's in, as it has been since, is having seen that this is gone.
            let unseen =
                seen.is_unseen(me, *gone, "", change) && seen.is_unseen(me, holder, "", change);
            if unseen {
                all.push(TakenOut {
                    gone: *gone,
                    holder,
                    change,
                    place,
                    record,
                });
            }
        }
    }
    all
}

/// Which points a change took away, a line for each curve. A change's title only says in which bars it was, and notes have
/// their own lines.
pub fn points(reading: &Reading, all: &[TakenOut], change: &Change) -> Vec<String> {
    let mut curves: BTreeMap<(Id, &str, Option<Id>), BTreeMap<Ticks, &Record>> = BTreeMap::new();
    let these = all.iter().filter(|one| one.change.number == change.number);
    for one in these {
        if let Place::Point(node, setting, clip, at) = &one.place {
            let curve = curves.entry((*node, setting, *clip)).or_default();
            curve.insert(*at, one.record);
        }
    }
    let lines = curves.into_iter().map(|((node, name, clip), points)| {
        let count = clip.map(|clip| Bars::of_clip(reading.song, clip));
        let count = count.as_ref().unwrap_or(reading.names.bars());
        let setting = info(reading.song, node).and_then(|info| info.setting(name));
        let points = points.into_iter().map(|(at, record)| {
            let value = reading.point(setting, record.get("value"));
            format!("{} {value}", count.place(at))
        });
        let points: Vec<String> = points.collect();
        let place = clip.map_or("the song".into(), |clip| {
            format!("{}, by its own bars", reading.names.name(clip))
        });
        let name = reading.names.setting(node, name);
        format!("Points of {name} in {place}: gone {}", points.join(", "))
    });
    lines.collect()
}

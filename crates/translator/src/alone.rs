//! Hearing only some of the tracks, while the others play on unheard.
use crate::ids::{cable_id, copy_id};
use crate::nodes::SOUND;
use crate::translate::{copied_to, left_from_raw};
use engine::CableId;
use song::{Id, Kind, Record, Records, Value};
use std::collections::HashSet;

/// The cables to shut so that only what these tracks sound like is heard: for a solo, and for listening to some of the song.
///
/// Sound from one track to another goes on if it comes from one of these, directly or through others, or leads into one. So
/// a bass keeps its reverb, and a group keeps what's in it. With no tracks nothing is shut.
///
/// What triggers or moves something on another track goes on as before, so the bass still ducks under a kick that isn't
/// heard. If a whole group triggers it, what goes into that group goes on too, and only its way out is shut. The one
/// exception is a trigger that's taken from what these tracks go through, such as their reverb: only their sound is in it.
pub fn shut_all_but(records: &Records, tracks: &[Id]) -> Vec<CableId> {
    if tracks.is_empty() {
        return vec![];
    }
    let walk = Walk::new(records, tracks);
    let (after, before) = (&walk.after, &walk.before);
    let back = walk.sound.iter().map(|way| (way.to, way.from));
    let moving: Vec<Id> = walk.moves.iter().map(|way| way.from).collect();
    let into_moving = reached(&moving, back);
    let goes_on = |way: &&Way| {
        let unheard = into_moving.contains(&way.to) && !after.contains(&way.to);
        after.contains(&way.from) || before.contains(&way.to) || unheard
    };
    let shut = walk.sound.iter().filter(|way| !goes_on(way));
    let raw = left_from_raw(records);
    let both = shut.flat_map(|way| {
        let copied = copied_to(records, &raw, way.end);
        [
            Some(cable_id(way.cable)),
            copied.map(|_| copy_id(way.cable)),
        ]
    });
    both.flatten().collect()
}

/// The tracks that nothing is heard of while only these are: none of their sound gets to one of these, and none of these
/// goes through them. It's the same walk as [`shut_all_but`], so the two never disagree. With no tracks it's none.
///
/// A track that only triggers something is in here, though it plays on. One that these go through isn't, though it may play
/// notes of its own that are heard too.
pub fn unheard_but(records: &Records, tracks: &[Id]) -> Vec<Id> {
    if tracks.is_empty() {
        return vec![];
    }
    let walk = Walk::new(records, tracks);
    let all = records.of(Kind::Track).map(|(id, _)| id);
    all.filter(|track| !walk.after.contains(track) && !walk.before.contains(track))
        .collect()
}

/// Those of [`unheard_but`] that make no difference either: they trigger and move nothing that has a part in what's heard. So
/// whoever renders only `tracks` can leave them out.
pub fn idle_but(records: &Records, tracks: &[Id]) -> Vec<Id> {
    let walk = Walk::new(records, tracks);
    let back = walk.sound.iter().map(|way| (way.to, way.from));
    let mut found: HashSet<Id> = walk.after.union(&walk.before).copied().collect();
    loop {
        let moves = walk.moves.iter();
        let more = moves.filter(|way| found.contains(&way.to) && !found.contains(&way.from));
        let more: Vec<Id> = more.map(|way| way.from).collect();
        if more.is_empty() {
            break;
        }
        // A group that triggers something needs what goes into it.
        found.extend(reached(&more, back.clone()));
    }
    let all = records.of(Kind::Track).map(|(id, _)| id);
    all.filter(|track| !found.contains(track)).collect()
}

/// The cables that bring sound from other tracks to this one. Not those that only trigger or move something there.
pub fn sound_into(records: &Records, track: Id) -> Vec<Id> {
    let all = records.of(Kind::Cable);
    let ways = all.filter_map(|(id, cable)| between_tracks(records, id, cable));
    let ways = ways.filter(|way| way.is_sound && way.to == track);
    ways.map(|way| way.cable).collect()
}

/// Where sound goes from track to track, seen from some of them.
struct Walk {
    sound: Vec<Way>,
    /// What triggers or moves something on another track.
    moves: Vec<Way>,
    /// These tracks, and all that their sound gets to.
    after: HashSet<Id>,
    /// These tracks, and all whose sound gets to them.
    before: HashSet<Id>,
}

impl Walk {
    fn new(records: &Records, tracks: &[Id]) -> Walk {
        let all = records.of(Kind::Cable);
        let (sound, moves): (Vec<_>, Vec<_>) = all
            .filter_map(|(id, cable)| between_tracks(records, id, cable))
            .partition(|way| way.is_sound);
        let forth = sound.iter().map(|way| (way.from, way.to));
        let back = sound.iter().map(|way| (way.to, way.from));
        let (after, before) = (reached(tracks, forth), reached(tracks, back));
        Walk {
            sound,
            moves,
            after,
            before,
        }
    }
}

/// A cable from one track to another.
struct Way {
    cable: Id,
    from: Id,
    to: Id,
    /// Where it ends, which can be a node on that track.
    end: Id,
    /// If not, it's a trigger or moves a setting.
    is_sound: bool,
}

fn between_tracks(records: &Records, id: Id, cable: &Record) -> Option<Way> {
    let end = |field| cable.get(field).and_then(Value::id);
    let (from, to) = (end("from")?, end("to")?);
    // One to a track is always sound. One to a node says what it goes into.
    let into = cable.get("into").and_then(Value::text);
    let way = Way {
        cable: id,
        from: track_of(records, from)?,
        to: track_of(records, to)?,
        end: to,
        is_sound: to.kind() == Kind::Track || into == Some(SOUND),
    };
    (way.from != way.to).then_some(way)
}

/// The track it is or belongs to, also from inside a Notes box.
fn track_of(records: &Records, mut id: Id) -> Option<Id> {
    while id.kind() == Kind::Node {
        id = records.get(id)?.owner()?;
    }
    Some(id)
}

/// These, and all that can be got to from them.
fn reached(from: &[Id], ways: impl Iterator<Item = (Id, Id)> + Clone) -> HashSet<Id> {
    let mut found: HashSet<Id> = from.iter().copied().collect();
    loop {
        let on = |(from, to): &(Id, Id)| found.contains(from) && !found.contains(to);
        let more: Vec<Id> = ways.clone().filter(on).map(|(_, to)| to).collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

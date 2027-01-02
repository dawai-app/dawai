//! Sounds that are tried on a track one after another. Each is as loud as the one that was there before the first of them: by the last
//! one, every drum or Pluck on the way, which has to stay quieter for its peaks, would take some loudness away for good (#2292).
//!
//! It goes on for as long as nothing but these swaps, and undo and redo of them, changed what was measured. Nobody has to say so: the
//! song is compared with how each swap left it. What another track does that makes no difference to this one isn't looked at.
use super::fits::Heard;
use crate::What;
use song::{Id, Kind, Record, Records};
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, PoisonError};
use translator::Performed;

/// More swaps than anybody tries in a row.
const MOST: usize = 1000;

/// The sound that was there before a row, and what it was played with.
#[derive(Clone)]
pub(super) struct First {
    pub what: What,
    /// The notes that the track plays there.
    pub keys: Vec<u8>,
    /// It plays none of them, so it was given others.
    pub is_on_its_own: bool,
    /// Without what goes by loudness, and in LUFS with everything on.
    pub heard: Heard,
    pub with_all: f64,
}

struct Row {
    first: First,
    /// How the song was before the first swap and after each: see [`state`].
    states: Vec<u64>,
}

/// The last row of each track that had one since this song was opened. A clone is the same.
#[derive(Clone, Default)]
pub(in crate::open_song) struct Rows(Arc<Mutex<HashMap<Id, Row>>>);

impl Rows {
    /// The sound before the row that this track is in, if nothing else has changed since.
    pub(super) fn goes_on(&self, track: Id, now: u64) -> Option<First> {
        let rows = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let row = rows.get(&track).filter(|row| row.states.contains(&now))?;
        Some(row.first.clone())
    }

    /// Once a swap was measured: how the song was before it and how it'll be after it.
    pub(super) fn keeps(&self, track: Id, [now, after]: [u64; 2], first: First) {
        let mut rows = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match rows.get_mut(&track) {
            Some(row) if row.states.contains(&now) && row.states.len() < MOST => {
                row.states.push(after);
            }
            _ => {
                let states = vec![now, after];
                rows.insert(track, Row { first, states });
            }
        }
    }
}

/// A number for all that can make a difference to how this track sounds. It's the same for two songs that only differ in the ids of
/// what's in them: the one that was measured never gets the ids of the one that lands.
pub(super) fn state(song: &Records, track: Id, performed: Option<&Performed>) -> u64 {
    let idle: HashSet<Id> = translator::idle_but(song, &[track]).into_iter().collect();
    // Where a section or a row of the grid is makes no difference. And a recording does only if something here plays it.
    let of_sample = |id: Id, record: &Record| {
        let of = Some(id).filter(|id| id.kind() == Kind::Sample);
        of.or(record.owner().filter(|on| on.kind() == Kind::Sample))
    };
    let counts =
        |id: Id| ![Kind::Section, Kind::Row].contains(&id.kind()) && !is_on_one(song, id, &idle, 0);
    let mut all: Vec<(Id, &Record)> = song.iter().filter(|(id, _)| counts(*id)).collect();
    let users = all.iter().filter(|(id, it)| of_sample(*id, it).is_none());
    let named = users.flat_map(|(_, it)| it.fields().filter_map(|(_, value)| value.id()));
    let named: HashSet<Id> = named.collect();
    all.retain(|(id, it)| of_sample(*id, it).is_none_or(|sample| named.contains(&sample)));
    // New ids are always higher, in the order things were made.
    all.sort_unstable_by_key(|(id, _)| *id);
    let places: HashMap<Id, usize> = all.iter().map(|(id, _)| *id).zip(0..).collect();
    let mut hasher = DefaultHasher::new();
    for (id, record) in all {
        places[&id].hash(&mut hasher);
        let mut fields: Vec<(String, String)> = record
            .fields()
            .map(|(field, value)| {
                let says = match value.id().and_then(|id| places.get(&id)) {
                    Some(place) => format!("#{place}"),
                    None => format!("{value:?}"),
                };
                (field.to_string(), says)
            })
            .filter(|(field, _)| field != "name")
            .collect();
        fields.sort_unstable();
        fields.hash(&mut hasher);
    }
    if let Some(performed) = performed {
        let mut says: Vec<(usize, String)> = vec![];
        let place = |id: &Id| places.get(id).copied();
        let held = performed.settings.iter();
        says.extend(held.filter_map(|(id, is)| Some((place(id)?, format!("{is:?}")))));
        let plays = performed.tracks.iter();
        says.extend(plays.filter_map(|(id, its)| Some((place(id)?, format!("{its:?}")))));
        let given = performed.players.iter();
        says.extend(given.filter_map(|(id, its)| Some((place(id)?, format!("{its:?}")))));
        says.sort_unstable();
        says.hash(&mut hasher);
    }
    hasher.finish()
}

/// Whether this is on one of these tracks, or belongs to something there: a cable to it or from it, or a curve there and its points.
fn is_on_one(song: &Records, id: Id, tracks: &HashSet<Id>, deep: usize) -> bool {
    if let Some(track) = song.track_of(id) {
        return tracks.contains(&track);
    }
    let Some(record) = song.get(id).filter(|_| deep < 3) else {
        return false;
    };
    let mut named = record.fields().filter_map(|(_, value)| value.id());
    named.any(|id| is_on_one(song, id, tracks, deep + 1))
}

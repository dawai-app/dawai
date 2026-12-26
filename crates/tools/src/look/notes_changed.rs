//! Which notes a change changed, and what they were: a person who moves two notes means something by the difference, and an
//! agent has nothing to compare with.
use crate::names::Names;
use crate::places::{Bars, Note, Rows};
use song::{Change, Fact, Id, Kind, Record, Records, Song, Value};
use std::collections::BTreeMap;
use time::Ticks;

/// The most notes one change names. With more, the clip is as good as new, and `look` at it says more.
const MOST_NOTES: usize = 12;
/// The most characters for the lines of one change.
const FOR_NOTES: usize = 600;

/// A note's fields, or nothing if it isn't there.
type Fields = Option<BTreeMap<String, Value>>;

/// What was and what is, of one note in one clip.
type Pair = (Option<Note>, Option<Note>);

fn fields(record: &Record) -> BTreeMap<String, Value> {
    let fields = record.fields();
    fields
        .map(|(field, value)| (field.to_string(), value.clone()))
        .collect()
}

/// How it was before this.
fn take_back(note: &mut Fields, fact: &Fact) {
    match fact {
        Fact::Made(..) => *note = None,
        Fact::Gone(_, record) => *note = Some(fields(record)),
        Fact::Set { field, was, .. } => {
            if let Some(note) = note {
                match was {
                    Some(was) => note.insert(field.to_string(), was.clone()),
                    None => note.remove(&field.to_string()),
                };
            }
        }
    }
}

/// The clip it's in, and what it says.
fn read(records: &Records, note: &Fields) -> Option<(Id, Note)> {
    let note = note.as_ref()?;
    let time = |field: &str| note.get(field)?.time();
    let whole = |field: &str| note.get(field)?.whole();
    let clip = note.get("in")?.id()?;
    // A clip that's gone by now has no bars to count in.
    records.get(clip)?;
    let note = Note {
        at: time("at")?,
        pitch: whole("pitch")?,
        length: time("len")?,
        velocity: whole("vel")?,
    };
    Some((clip, note))
}

/// For each clip that the change touched, its notes as they were before it and right after it.
fn changed(song: &Song, change: &Change) -> BTreeMap<Id, Vec<Pair>> {
    let records = song.records();
    let touched = change.facts.iter().map(Fact::id);
    let mut after: BTreeMap<Id, Fields> = touched
        .filter(|id| id.kind() == Kind::Note)
        .map(|id| (id, records.get(id).map(fields)))
        .collect();
    let mut clips: BTreeMap<Id, Vec<Pair>> = BTreeMap::new();
    if after.is_empty() {
        return clips;
    }
    // Back from now to right after this change.
    for later in song.since(change.number).rev() {
        for fact in later.facts.iter().rev() {
            if let Some(note) = after.get_mut(&fact.id()) {
                take_back(note, fact);
            }
        }
    }
    let mut before = after.clone();
    for fact in change.facts.iter().rev() {
        if let Some(note) = before.get_mut(&fact.id()) {
            take_back(note, fact);
        }
    }
    for (id, after) in &after {
        let was = before.get(id).and_then(|note| read(records, note));
        let is = read(records, after);
        match (was, is) {
            (Some((from, was)), Some((to, is))) if from == to => {
                clips.entry(to).or_default().push((Some(was), Some(is)));
            }
            (was, is) => {
                if let Some((clip, was)) = was {
                    clips.entry(clip).or_default().push((Some(was), None));
                }
                if let Some((clip, is)) = is {
                    clips.entry(clip).or_default().push((None, Some(is)));
                }
            }
        }
    }
    // A clip that this change made or removed has nothing to compare.
    for fact in &change.facts {
        if let Fact::Made(id, _) | Fact::Gone(id, _) = fact {
            clips.remove(id);
        }
    }
    for pairs in clips.values_mut() {
        join_written_anew(pairs);
        pairs.retain(|(was, is)| was != is);
        pairs.sort_by_key(|(was, is)| was.or(*is));
    }
    clips.retain(|_, pairs| !pairs.is_empty());
    clips
}

/// A note that's gone and a new one in its place with its pitch are one note that changed. A clip can have thousands written
/// anew, so each is looked up.
fn join_written_anew(pairs: &mut [Pair]) {
    let mut new: BTreeMap<(Ticks, i64), Vec<usize>> = BTreeMap::new();
    for (n, pair) in pairs.iter().enumerate() {
        if let (None, Some(is)) = pair {
            new.entry((is.at, is.pitch)).or_default().push(n);
        }
    }
    for gone in 0..pairs.len() {
        let (Some(was), None) = pairs[gone] else {
            continue;
        };
        if let Some(found) = new.get_mut(&(was.at, was.pitch)).and_then(Vec::pop) {
            pairs[gone].1 = pairs[found].1.take();
        }
    }
}

/// `Notes in Tune@17, by its own bars: 1|1 C4 .5 v96 → 1|1 E4 .5 v96; gone 2|1 G4 1 v90; new 2|2 A4 1 v90`, one line for
/// each clip. None if there's nothing to name, or too much.
pub fn lines(song: &Song, names: &Names, change: &Change) -> Vec<String> {
    let clips = changed(song, change);
    let all: usize = clips.values().map(Vec::len).sum();
    if all > MOST_NOTES {
        return vec![];
    }
    let records = song.records();
    let (mut lines, mut left, mut room) = (vec![], all, FOR_NOTES);
    for (clip, pairs) in clips {
        let bars = Bars::of_clip(records, clip);
        let track = records.get(clip).and_then(Record::owner);
        let rows = track.map(|track| Rows::of_track(records, track));
        let rows = rows.unwrap_or_default();
        let written = |note: Note| note.written(&bars, &rows);
        let name = names.name(clip);
        let mut line = format!("Notes in {name}, by its own bars:");
        let mut some = false;
        for (was, is) in pairs {
            let one = match (was, is) {
                (Some(was), Some(is)) => format!("{} → {}", written(was), written(is)),
                (Some(was), None) => format!("gone {}", written(was)),
                (None, Some(is)) => format!("new {}", written(is)),
                (None, None) => continue,
            };
            if line.chars().count() + one.chars().count() + 2 > room {
                break;
            }
            line.push_str(if some { "; " } else { " " });
            line.push_str(&one);
            (some, left) = (true, left - 1);
        }
        if !some {
            break;
        }
        room = room.saturating_sub(line.chars().count());
        lines.push(line);
    }
    if let Some(last) = lines.last_mut().filter(|_| left > 0) {
        last.push_str(&format!("; and {left} more"));
    }
    lines
}

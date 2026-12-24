//! Which notes are the kick's: any row, box or track with `kick` or `BD` in its name. And how many of the others begin
//! with one of them. It's all counted from the notes, not the sound.
use crate::about::{entries, info, shown_name};
use crate::names::Names;
use song::{Id, Kind, Value};
use std::collections::{BTreeSet, HashMap};
use time::{TICKS_PER_QUARTER, Ticks};

/// Two notes that begin this near are together: a 64th note.
const TOGETHER: i64 = TICKS_PER_QUARTER / 16;

pub struct Kick {
    /// For each track that has one, the lowest and highest pitches that play it.
    plays: HashMap<Id, Vec<(i64, i64)>>,
}

fn is_kick(name: &str) -> bool {
    name.to_lowercase().contains("kick") || name.contains("BD")
}

impl Kick {
    pub fn of(names: &Names) -> Kick {
        let records = names.records;
        let mut plays: HashMap<Id, Vec<(i64, i64)>> = HashMap::new();
        for (track, _) in records.of(Kind::Track) {
            if track != Id::MAIN && is_kick(&names.name(track)) {
                plays.entry(track).or_default().push((0, 127));
            }
        }
        for (node, _) in records.of(Kind::Node) {
            let Some(track) = records.track_of(node) else {
                continue;
            };
            let whole = |field: &str| records.value(node, &format!("set.{field}"))?.whole();
            let is_box = info(records, node).is_some_and(|info| info.holds_nodes);
            if is_box && is_kick(&shown_name(records, node)) {
                let low = whole("lowest").unwrap_or(0);
                let high = whole("highest").unwrap_or(127);
                plays.entry(track).or_default().push((low, high));
            }
            for row in entries(records, node, "rows") {
                let name = records.value(row, "set.name");
                let note = records.value(row, "set.note").and_then(|v| v.whole());
                let name = name.as_ref().and_then(Value::text);
                if let Some(note) = note.filter(|_| name.is_some_and(is_kick)) {
                    plays.entry(track).or_default().push((note, note));
                }
            }
        }
        Kick { plays }
    }

    fn is_one(&self, track: Id, pitch: i64) -> bool {
        let ranges = self.plays.get(&track).into_iter().flatten();
        ranges
            .into_iter()
            .any(|&(low, high)| (low..=high).contains(&pitch))
    }

    /// How many of each track's notes begin with a kick's. A track is left out if there's no kick here, or all it plays
    /// is the kick.
    pub fn counts(&self, starts: &[(Id, Vec<(Ticks, i64)>)]) -> HashMap<Id, usize> {
        let kicks = starts.iter().flat_map(|(track, notes)| {
            let kicks = notes.iter().filter(|note| self.is_one(*track, note.1));
            kicks.map(|note| note.0.0)
        });
        let kicks: BTreeSet<i64> = kicks.collect();
        let mut counts = HashMap::new();
        if kicks.is_empty() {
            return counts;
        }
        for (track, notes) in starts {
            let others = notes.iter().filter(|note| !self.is_one(*track, note.1));
            let mut others = others.peekable();
            if others.peek().is_none() {
                continue;
            }
            let on = others.filter(|(at, _)| {
                let near = at.0 - TOGETHER + 1..at.0 + TOGETHER;
                kicks.range(near).next().is_some()
            });
            counts.insert(*track, on.count());
        }
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kicks_name() {
        for name in ["Kick", "kick 2", "BD", "808 BD", "Sidekick"] {
            assert!(is_kick(name), "{name}");
        }
        for name in ["Snare", "Bd", "Bass"] {
            assert!(!is_kick(name), "{name}");
        }
    }

    #[test]
    fn others_notes_are_counted_and_a_kicks_own_are_not() {
        let [drums, bass, pad] = [1, 2, 3].map(|n| Id::new(Kind::Track, n));
        let kick = Kick {
            plays: HashMap::from([(drums, vec![(36, 36)])]),
        };
        let notes = |all: &[(i64, i64)]| -> Vec<(Ticks, i64)> {
            all.iter().map(|&(at, key)| (Ticks(at), key)).collect()
        };
        let mut starts = vec![
            // Two kicks, and a hat with each.
            (
                drums,
                notes(&[(0, 36), (0, 42), (960, 36), (961, 42), (1_440, 42)]),
            ),
            (
                bass,
                notes(&[(59, 40), (960 - 59, 40), (60, 40), (1_900, 40)]),
            ),
            (pad, vec![]),
        ];
        let counts = kick.counts(&starts);
        assert_eq!(counts, HashMap::from([(drums, 2), (bass, 2)]));
        // Only kicks, so there's nothing to count on that track.
        starts[0].1 = notes(&[(0, 36)]);
        assert_eq!(kick.counts(&starts), HashMap::from([(bass, 1)]));
        // And with none, nothing anywhere.
        starts[0].1 = notes(&[(0, 42)]);
        assert_eq!(kick.counts(&starts), HashMap::new());
    }
}

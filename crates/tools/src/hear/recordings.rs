//! Which notes a track has recordings for, if recordings are all it plays.
use crate::about::{entries, few, info, inside};
use crate::names::Names;
use song::{Hold, Id, Kind, NoteNames, Value};

pub struct Recordings {
    /// `Kit/Sampler`, or the track if there are several.
    name: String,
    /// The lowest and the highest note that plays each of them.
    all: Vec<(i64, i64)>,
    /// How the song's key spells a note.
    spelled: NoteNames,
}

impl Recordings {
    /// Nothing if something on the track sounds by itself, such as a saw, or if it can't be told.
    pub fn of(names: &Names, track: Id) -> Option<Recordings> {
        let records = names.records;
        let mut samplers = vec![];
        let mut all = vec![];
        // Everything on the track, and between which notes the boxes around it play.
        let mut holders = vec![(track, (0, 127))];
        while let Some((holder, (low, high))) = holders.pop() {
            for node in inside(records, holder, Kind::Node) {
                let info = info(records, node)?;
                let whole =
                    |id: Id, field: &str| records.value(id, &format!("set.{field}"))?.whole();
                if info.holds_nodes {
                    let lowest = whole(node, "lowest").unwrap_or(0);
                    let highest = whole(node, "highest").unwrap_or(127);
                    holders.push((node, (low.max(lowest), high.min(highest))));
                    continue;
                }
                if !info.gives_sound || !info.inputs.is_empty() {
                    continue;
                }
                let is_recording = |setting: &song::Setting| setting.holds == Hold::Recording;
                let (list, recording) = info.lists.iter().find_map(|list| {
                    let recording = list.values.iter().find(|value| is_recording(value))?;
                    Some((list.id, recording.id))
                })?;
                samplers.push(node);
                for line in entries(records, node, list) {
                    let is_there = records.value(line, &format!("set.{recording}"));
                    if is_there.as_ref().and_then(Value::id).is_none() {
                        continue;
                    }
                    let lowest = whole(line, "lowest")?.max(low);
                    let highest = whole(line, "highest")?.min(high);
                    if lowest <= highest {
                        all.push((lowest, highest));
                    }
                }
            }
        }
        all.sort_unstable();
        all.dedup();
        let name = match samplers[..] {
            [] => return None,
            [one] => names.name(one),
            _ => names.name(track),
        };
        let spelled = names.notes;
        Some(Recordings { name, all, spelled })
    }

    /// `silent. Kit/Sampler has no recording for E2. It has some for C2 and D2`, if it has one for none of these notes.
    pub fn has_none_for(&self, pitches: &[i64]) -> Option<String> {
        let has = |pitch: &i64| {
            self.all
                .iter()
                .any(|(low, high)| (low..=high).contains(&pitch))
        };
        if pitches.is_empty() || pitches.iter().any(has) {
            return None;
        }
        let mut pitches = pitches.to_vec();
        pitches.sort_unstable();
        pitches.dedup();
        let name = &self.name;
        let note = |pitch| self.spelled.write(pitch);
        let asked: Vec<String> = pitches.into_iter().map(note).collect();
        let asked = few(&asked);
        if self.all.is_empty() {
            return Some(format!("silent. {name} has no recordings at all"));
        }
        let some = self.all.iter().map(|&(low, high)| match low == high {
            true => note(low),
            false => format!("{} to {}", note(low), note(high)),
        });
        let some = few(&some.collect::<Vec<_>>());
        Some(format!(
            "silent. {name} has no recording for {asked}. It has some for {some}"
        ))
    }
}

/// Whether anything on the track, or in one of its clips, is automated.
pub fn is_automated(names: &Names, track: Id) -> bool {
    let records = names.records;
    let mut curves = records.of(Kind::Curve);
    curves.any(|(_, curve)| {
        let node = curve.get("node").and_then(Value::id);
        node.and_then(|node| records.track_of(node)) == Some(track)
    })
}

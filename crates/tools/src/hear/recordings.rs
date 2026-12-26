//! Which notes a track has recordings for, if recordings are all it plays.
use super::{NotLoaded, say::with_why};
use crate::about::{entries, few, info, inside};
use crate::names::Names;
use song::{Hold, Id, Kind, NoteNames, Value};
use std::collections::BTreeSet;

pub struct Recordings {
    /// `Kit/Sampler`, or the track if there are several.
    name: String,
    /// The lowest and the highest note that plays each of them.
    all: Vec<(i64, i64)>,
    /// The same, before the boxes around it keep any note from it.
    without_boxes: Vec<(i64, i64)>,
    /// The sample behind each of them that a box lets through, with those notes.
    samples: Vec<(Id, (i64, i64))>,
    /// The Notes box it's in and what that plays, if there's one sampler.
    in_box: Option<(String, (i64, i64))>,
    /// How the song's key spells a note.
    spelled: NoteNames,
}

impl Recordings {
    /// Nothing if something on the track sounds by itself, such as a saw, or if it can't be told.
    pub fn of(names: &Names, track: Id) -> Option<Recordings> {
        let records = names.records;
        let mut samplers = vec![];
        let (mut all, mut without_boxes, mut samples) = (vec![], vec![], vec![]);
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
                samplers.push((node, holder, (low, high)));
                for line in entries(records, node, list) {
                    let is_there = records.value(line, &format!("set.{recording}"));
                    let Some(used) = is_there.as_ref().and_then(Value::id) else {
                        continue;
                    };
                    // It can be a slice of one.
                    let sample = match used.kind() {
                        Kind::Sample => used,
                        _ => records.get(used).and_then(|slice| slice.owner())?,
                    };
                    let (lowest, highest) = (whole(line, "lowest")?, whole(line, "highest")?);
                    if lowest <= highest {
                        without_boxes.push((lowest, highest));
                    }
                    let (lowest, highest) = (lowest.max(low), highest.min(high));
                    if lowest <= highest {
                        all.push((lowest, highest));
                        samples.push((sample, (lowest, highest)));
                    }
                }
            }
        }
        for ranges in [&mut all, &mut without_boxes] {
            ranges.sort_unstable();
            ranges.dedup();
        }
        let name = match samplers[..] {
            [] => return None,
            [(one, ..)] => names.name(one),
            _ => names.name(track),
        };
        let in_box = match samplers[..] {
            [(_, holder, (low, high))] if holder != track && low <= high => {
                Some((names.name(holder), (low, high)))
            }
            _ => None,
        };
        let spelled = names.notes;
        Some(Recordings {
            name,
            all,
            without_boxes,
            samples,
            in_box,
            spelled,
        })
    }

    /// `silent. Kit/Sampler has no recording for E2. It has some for C2 and D2`, if it has one for none of these notes.
    pub fn has_none_for(&self, pitches: &[i64]) -> Option<String> {
        // If a box keeps a note from a recording that's there, it isn't the recordings that are missing.
        let has = |pitch: &i64| {
            let mut ranges = self.without_boxes.iter();
            ranges.any(|(low, high)| (low..=high).contains(&pitch))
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
        let ranges = |all: &[(i64, i64)]| {
            let each = all.iter().map(|&(low, high)| match low == high {
                true => note(low),
                false => format!("{} to {}", note(low), note(high)),
            });
            few(&each.collect::<Vec<_>>())
        };
        if self.without_boxes.is_empty() {
            return Some(format!("silent. {name} has no recordings at all"));
        }
        if self.all.is_empty() {
            let some = ranges(&self.without_boxes);
            let plays = match &self.in_box {
                Some((notes, range)) => format!("and {notes} only plays {}", ranges(&[*range])),
                None => "which none of its Notes boxes plays".into(),
            };
            return Some(format!(
                "silent. {name} only has recordings for {some}, {plays}"
            ));
        }
        let some = ranges(&self.all);
        Some(format!(
            "silent. {name} has no recording for {asked}. It has some for {some}"
        ))
    }

    /// `silent. The recording "break", which its notes play, is missing`, if all that these notes play can't be heard now.
    pub fn none_is_loaded(&self, pitches: &[i64], not_loaded: &[NotLoaded]) -> Option<String> {
        let plays = |(low, high): (i64, i64)| pitches.iter().any(|at| (low..=high).contains(at));
        let played = self.samples.iter().filter(|(_, range)| plays(*range));
        let played: BTreeSet<Id> = played.map(|(sample, _)| *sample).collect();
        let lacks = |id: &Id| not_loaded.iter().find(|one| one.id == *id).cloned();
        let lacking: Option<Vec<NotLoaded>> = played.iter().map(lacks).collect();
        match &lacking?[..] {
            [] => None,
            [one] => {
                let (name, is) = (&one.name, one.is());
                Some(format!(
                    "silent. The recording \"{name}\", which its notes play, {is}"
                ))
            }
            some => Some(format!(
                "silent. Its notes play recordings that can't be heard: {}",
                with_why(some)
            )),
        }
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

//! Cutting a sample into slices, and giving it another recording. Each is a list of steps for one edit,
//! so one undo brings it all back.
use crate::{Id, Kind, Records, Refusal, Song, SongDraft, Step, Value};
use std::collections::{BTreeMap, BTreeSet};

/// What's played for a sample.
#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    pub file: String,
    pub source: Option<String>,
    /// Frames in a second.
    pub rate: i64,
    pub frames: i64,
    pub channels: i64,
}

impl Song {
    /// Makes these the slices of a sample. One that's still at the same place stays, so whatever plays
    /// it does too. The others go, with the lines of lists that play them, and are taken out of any
    /// setting they're in. What went is in the change's facts.
    pub fn cut(&mut self, sample: Id, places: &[i64]) -> Vec<Step> {
        let (new, gone) = compare(self.records(), sample, places);
        let new = new.into_iter();
        let mut steps: Vec<Step> = new
            .map(|at| slice(self.new_id(Kind::Entry), sample, at))
            .collect();
        steps.extend(gone.into_iter().map(Step::Remove));
        steps
    }

    /// Gives a sample another recording. Its slices and its loop stay at the same time in it, whatever
    /// its rate. Slices past its end go as in [`Song::cut`], and so does a loop that doesn't fit.
    pub fn replace_recording(&self, sample: Id, new: Recording) -> Vec<Step> {
        let old = |field| self.records().get(sample)?.get(field)?.whole();
        let old_rate = i128::from(old("rate").unwrap_or(new.rate).max(1));
        let whole = |at: i128| i64::try_from(at).unwrap_or(i64::MAX);
        let twice = |at: i64| i128::from(at) * i128::from(new.rate) * 2;
        // The nearest frame.
        let moved = |at: i64| whole((twice(at) + old_rate) / (old_rate * 2));
        let mut steps = vec![];
        let mut taken = BTreeSet::new();
        for (at, slice) in slices(self.records(), sample) {
            let at = moved(at);
            // At a lower rate two can end up at one place, and the second would be no longer than nothing.
            steps.push(if at < new.frames && taken.insert(at) {
                Step::set(slice, "set.at", at)
            } else {
                Step::Remove(slice)
            });
        }
        if let (Some(from), Some(to)) = (old("loop_from"), old("loop_to")) {
            // A loop to the very end can be rounded up to one frame more than there is.
            let rounded_past = whole(twice(to) / (old_rate * 2)) == new.frames;
            let (from, to) = match rounded_past {
                true => (moved(from), new.frames),
                false => (moved(from), moved(to)),
            };
            let fits = from < to && to <= new.frames;
            steps.extend(
                [("loop_from", from), ("loop_to", to)].map(|(field, at)| match fits {
                    true => Step::set(sample, field, at),
                    false => Step::clear(sample, field),
                }),
            );
        }
        steps.extend([
            Step::set(sample, "file", new.file),
            Step::set(sample, "rate", new.rate),
            Step::set(sample, "frames", new.frames),
            Step::set(sample, "channels", new.channels),
            Step::Set {
                id: sample,
                field: "source".into(),
                to: new.source.map(Value::from),
            },
        ]);
        steps
    }
}

impl SongDraft<'_> {
    /// As [`Song::cut`], in an edit that's being put together. The sample can be one that an earlier step made.
    pub fn cut(&mut self, sample: Id, places: &[i64]) -> Result<(), Refusal> {
        self.whole(|draft| {
            let (new, gone) = compare(draft.records(), sample, places);
            for at in new {
                let id = draft.new_id(Kind::Entry);
                draft.step(slice(id, sample, at))?;
            }
            gone.into_iter()
                .try_for_each(|id| draft.step(Step::Remove(id)))
        })
    }
}

/// The places that have no slice yet, and the slices that are at none of these places.
fn compare(records: &Records, sample: Id, places: &[i64]) -> (Vec<i64>, Vec<Id>) {
    let mut old = slices(records, sample);
    let new = places.iter().copied();
    let new = new.filter(|at| old.remove(at).is_none()).collect();
    (new, old.into_values().collect())
}

fn slice(id: Id, sample: Id, at: i64) -> Step {
    let fields = [
        ("in", Value::Id(sample)),
        ("list", "slices".into()),
        ("set.at", at.into()),
    ];
    Step::make(id, fields)
}

fn slices(records: &Records, sample: Id) -> BTreeMap<i64, Id> {
    let slices = records.naming_of(sample, Kind::Entry);
    let at = |id| records.value(id, "set.at")?.whole();
    slices.filter_map(|id| Some((at(id)?, id))).collect()
}

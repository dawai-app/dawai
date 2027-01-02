//! Which notes start late, or make no sound: a sound, and where each of its notes should begin.
//!
//! **When in doubt a note is unclear,** never late or missing. A wrong "late" would send someone off to mend what's fine.

use crate::hits::begins_near;
use crate::{SILENT, UnusableRate, usable};

/// Notes that begin less than this after the first of a group are one with it.
const ONE_MS: u64 = 30;
/// A note is looked for from this long before it's due.
const BEFORE_MS: u64 = 2;
/// And until this long after.
const LOOKS_MS: u64 = 100;
/// Less than this after it's due is in time.
const IN_TIME_MS: u64 = 10;
/// What was there just before a note is taken from this long before it's due.
const WAS_MS: u64 = 20;
/// What a late sound reaches is taken from this long after it begins.
const BECOMES_MS: u64 = 25;
/// What's kept from before a note is due, and from after it.
const KEPT_BEFORE_MS: u64 = 35;
const KEPT_AFTER_MS: u64 = 130;
/// What's quieter than this part of the loudest doesn't count as something that came before: −40 dB.
const HARDLY: f32 = 0.01;

/// What was found about the notes of one sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timing {
    /// How many were looked at. Those closer than 30 ms are one.
    pub notes: usize,
    /// Which of `starts`, and by how many seconds. In order.
    pub late: Vec<(usize, f64)>,
    /// Which of `starts` made no sound. In order.
    pub silent: Vec<usize>,
    /// How many begin too softly to tell.
    pub unclear: usize,
}

/// One note, or several that begin together.
struct Due {
    /// The place in `starts` of its first.
    first: usize,
    start: u64,
    /// The loudest value from its start to the next one's.
    loud: f32,
    found: Found,
}

#[derive(Clone, Copy)]
enum Found {
    InTime,
    /// By this many seconds.
    Late(f64),
    Unclear,
}

/// Looks at one stereo sound, handed over in pieces, for the notes that should be in it. Their lengths never change the
/// answer. It keeps only a moment of the sound around the note that's due.
pub struct TimingMeter {
    rate: u32,
    samples: u64,
    from_silence: bool,
    notes: Vec<Due>,
    /// How many samples have come.
    at: u64,
    /// Which note's stretch that's in: the last one that has started.
    now: Option<usize>,
    /// Which is looked at next.
    next: usize,
    /// The sound from `kept_from` on.
    kept: Vec<[f32; 2]>,
    kept_from: u64,
}

impl TimingMeter {
    /// `starts` are where the notes should begin, in samples and in order. `samples` is how long the sound is, and
    /// `from_silence` is whether nothing at all came before its first sample.
    pub fn new(
        rate: u32,
        starts: &[u64],
        samples: u64,
        from_silence: bool,
    ) -> Result<TimingMeter, UnusableRate> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(UnusableRate(rate));
        }
        let one = frames(rate, ONE_MS);
        let mut notes: Vec<Due> = Vec::new();
        for (first, &start) in starts.iter().enumerate() {
            let is_new = notes.last().is_none_or(|note| start >= note.start + one);
            if start < samples && is_new {
                notes.push(Due {
                    first,
                    start,
                    loud: 0.0,
                    found: Found::Unclear,
                });
            }
        }
        let kept_from = notes.first().map_or(samples, |note| {
            note.start.saturating_sub(frames(rate, KEPT_BEFORE_MS))
        });
        Ok(TimingMeter {
            rate,
            samples,
            from_silence,
            notes,
            at: 0,
            now: None,
            next: 0,
            kept: Vec::new(),
            kept_from,
        })
    }

    /// The sound ends sooner than [`new`](TimingMeter::new) was told: so many samples is all there is. A note from there on
    /// isn't looked at. Call it before more than that has been added.
    pub fn ends_at(&mut self, samples: u64) {
        self.samples = samples.min(self.samples);
        self.notes.retain(|note| note.start < samples);
    }

    pub fn add(&mut self, sound: &[[f32; 2]]) {
        for sample in sound {
            if self.at >= self.samples {
                return;
            }
            let sample = sample.map(usable);
            let after = self.now.map_or(0, |now| now + 1);
            if self
                .notes
                .get(after)
                .is_some_and(|note| note.start <= self.at)
            {
                self.now = Some(after);
            }
            if let Some(now) = self.now {
                let loud = &mut self.notes[now].loud;
                *loud = loud.max(peak(&[sample]));
            }
            if self.at >= self.kept_from {
                self.kept.push(sample);
            }
            self.at += 1;
            // Two are never done at once: they're 30 ms apart, or the sound ends.
            while self.next < self.notes.len() && self.at >= self.enough(self.next) {
                self.look();
            }
        }
    }

    pub fn finish(mut self) -> Timing {
        while self.next < self.notes.len() {
            self.look();
        }
        let mut timing = Timing {
            notes: self.notes.len(),
            ..Timing::default()
        };
        for note in &self.notes {
            // A note held from before is given as one that begins at the very start, and may have rung out long ago.
            let held = note.start == 0 && !self.from_silence;
            if note.loud <= SILENT {
                // Right before the end a late one might still come.
                let too_late_to_say = self.samples - note.start < frames(self.rate, LOOKS_MS);
                if !held && !too_late_to_say {
                    timing.silent.push(note.first);
                }
                continue;
            }
            match note.found {
                Found::InTime => {}
                Found::Late(seconds) => timing.late.push((note.first, seconds)),
                Found::Unclear if held => {}
                Found::Unclear => timing.unclear += 1,
            }
        }
        timing
    }

    /// How many samples have to have come before this note can be looked at.
    fn enough(&self, note: usize) -> u64 {
        let after = self.notes[note].start + frames(self.rate, KEPT_AFTER_MS);
        after.min(self.samples)
    }

    /// Looks at the next note, and lets go of what no later one needs.
    fn look(&mut self) {
        let found = self.where_it_begins(self.next);
        self.notes[self.next].found = found;
        self.next += 1;
        let Some(note) = self.notes.get(self.next) else {
            self.kept = Vec::new();
            self.kept_from = self.samples;
            return;
        };
        let from = note.start.saturating_sub(frames(self.rate, KEPT_BEFORE_MS));
        if from > self.kept_from {
            let gone = (from - self.kept_from).min(self.kept.len() as u64);
            self.kept.drain(..gone as usize);
            self.kept_from = from;
        }
    }

    fn where_it_begins(&self, note: usize) -> Found {
        let rate = self.rate;
        let start = self.notes[note].start;
        let before = frames(rate, BEFORE_MS);
        let mut until = start + frames(rate, LOOKS_MS);
        if let Some(next) = self.notes.get(note + 1) {
            until = until.min(next.start.saturating_sub(before));
        }
        // Only as much of what's kept is looked at as there always is, however it was handed over.
        let first = self.kept_from;
        let sound = &self.kept[..place(&self.kept, first, self.enough(note))];
        let part = |from: u64, to: u64| {
            &sound[place(sound, first, from)..place(sound, first, to.max(from))]
        };
        let near = place(sound, first, start.saturating_sub(before))..place(sound, first, until);
        let loudest = peak(&sound[near.clone()]);
        if loudest <= SILENT {
            return Found::Unclear;
        }
        let Some(begin) = begins_near(rate, sound, near, loudest) else {
            return Found::Unclear;
        };
        let begins = first + begin.frame as u64;
        if begins < start + frames(rate, IN_TIME_MS) {
            return Found::InTime;
        }
        let was = peak(part(start.saturating_sub(frames(rate, WAS_MS)), start));
        let waited = peak(part(start, begins - before));
        // Nothing came before it: a soft start with a hard edge in it isn't a late one.
        let nothing_before = waited <= was.max(HARDLY * loudest);
        // And it's a new sound: each wave of a held low note looks like a small hit.
        let becomes = peak(part(begins, begins + frames(rate, BECOMES_MS)));
        let is_new = becomes >= 2.0 * was.max(waited);
        if nothing_before && is_new {
            Found::Late((begins - start) as f64 / f64::from(rate))
        } else {
            Found::Unclear
        }
    }
}

/// Where a sample is in a part of the sound that begins at `first`, or at its near end if it isn't in it.
fn place(part: &[[f32; 2]], first: u64, sample: u64) -> usize {
    sample.saturating_sub(first).min(part.len() as u64) as usize
}

fn frames(rate: u32, ms: u64) -> u64 {
    (ms * u64::from(rate) + 500) / 1_000
}

/// The highest it gets on either side.
fn peak(sound: &[[f32; 2]]) -> f32 {
    let values = sound.iter().flatten();
    values.fold(0.0, |most, value| most.max(value.abs()))
}

#[cfg(test)]
mod tests;

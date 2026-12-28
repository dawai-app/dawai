//! Finds the hits in a sample, before it's cut there. That takes too long for the thread that has the song.
use super::{Found as AnyFound, Making, gone_by, in_step, slices, too_late};
use crate::slow::{self, Waits};
use crate::{Call, NotHere, Recording, Refusal};
use measure::{CLEAR, cuts, hits};
use song::Id;
use stage::Ask;

/// The longest recording in which they're looked for, in minutes.
const MINUTES: f64 = 10.0;
/// Below this against the loudest, nothing is heard: -60 dB, as for what counts as a hit.
const HEARD: f32 = 0.001;
/// A stretch before the first hit that's shorter than this isn't a slice of its own, in milliseconds. It belongs to the hit:
/// a low note is found up to 25 ms late.
const SHORT: u32 = 30;

/// The hits in one recording, for one of the steps.
pub(crate) struct Found {
    step: usize,
    file: String,
    /// What the sample was called, and which it was if it was in the song already.
    pub name: String,
    sample: Option<Id>,
    hits: Hits,
}

/// Where a recording can be cut.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hits {
    /// How many samples the recording has.
    long: usize,
    /// Where each hit's slice begins, in order, and how strong the hit is.
    cuts: Vec<(usize, f64)>,
    /// Where the first thing is heard.
    first: usize,
    /// How many samples are too short for a slice of their own.
    short: usize,
}

impl Found {
    /// How many hits there are.
    pub(super) fn count(&self) -> usize {
        self.hits.cuts.len()
    }
}

/// The slices that hits give.
pub(crate) struct Places {
    pub frames: Vec<i64>,
    /// The first of them is what's heard before the first hit.
    pub has_start: bool,
    /// How many hits there are, also those that aren't used.
    pub all: usize,
}

/// A sample whose hits aren't known yet.
pub(crate) struct Wanted {
    pub step: usize,
    pub sample: Id,
    pub name: String,
    pub file: String,
    pub seconds: f64,
}

impl Hits {
    /// `None` if there are none.
    fn find(of: &Recording) -> Result<Option<Hits>, measure::UnusableRate> {
        let sound = &of.sound;
        let found = hits(of.rate, sound, CLEAR)?;
        let at = cuts(of.rate, &found);
        let strengths = found.iter().map(|hit| hit.strength);
        let mut cuts: Vec<(usize, f64)> = at.into_iter().zip(strengths).collect();
        let Some(cut) = cuts.first_mut() else {
            return Ok(None);
        };
        let level = |sample: &[f32; 2]| {
            let each = sample.map(|x| if x.is_finite() { x.abs() } else { 0.0 });
            each[0].max(each[1])
        };
        let loudest = sound.iter().map(level).fold(0.0, f32::max);
        let first = sound.iter().position(|one| level(one) > loudest * HEARD);
        let first = first.unwrap_or(0);
        let short = (of.rate * SHORT / 1_000) as usize;
        // Nothing that's heard is left out, and a tiny piece of it isn't a slice.
        if first < cut.0 && cut.0 - first < short {
            cut.0 = first;
        }
        Ok(Some(Hits {
            long: sound.len(),
            cuts,
            first,
            short,
        }))
    }

    /// Where to cut a sample of so many frames, into so many slices at most.
    fn places(&self, frames: i64, most: usize) -> Places {
        let is_heard_before = |used: &[(usize, f64)]| {
            let first = used.first().map_or(0, |cut| cut.0);
            first >= self.first + self.short
        };
        let mut used = self.strongest(most);
        let has_start = is_heard_before(&used);
        if has_start && used.len() == most {
            used = self.strongest(most - 1);
        }
        let start = has_start.then_some(0);
        let long = self.long.max(1) as i128;
        let frame = |at: usize| (at as i128 * i128::from(frames) * 2 + long) / (long * 2);
        let at = start.into_iter().chain(used.iter().map(|cut| cut.0));
        let last = i128::from(frames - 1);
        let mut frames: Vec<i64> = at
            .filter_map(|at| i64::try_from(frame(at).min(last)).ok())
            .collect();
        frames.dedup();
        Places {
            frames,
            has_start,
            all: self.cuts.len(),
        }
    }

    fn strongest(&self, most: usize) -> Vec<(usize, f64)> {
        let mut used = self.cuts.clone();
        used.sort_by(|a, b| b.1.total_cmp(&a.1));
        used.truncate(most);
        used.sort_by_key(|cut| cut.0);
        used
    }
}

impl Making<'_> {
    /// The hits found for the step that's being done, in this recording.
    pub fn places(&self, file: &str, frames: i64, most: usize) -> Option<Places> {
        let mut found = self.found_now();
        let one = found.find(|one| one.file == file)?;
        Some(one.hits.places(frames, most))
    }

    fn found_now(&self) -> impl Iterator<Item = &Found> {
        let hits = self.found.iter().filter_map(|one| match one {
            AnyFound::Hits(one) => Some(one),
            AnyFound::Recorded(_) | AnyFound::Files(_) | AnyFound::Rack(_) | AnyFound::Tried(_) => {
                None
            }
        });
        hits.filter(|one| one.step == self.step)
    }

    /// Refuses the step if what was looked at for it has gone since. That comes before its names are read.
    pub fn is_still_there(&self) -> Result<(), Refusal> {
        for one in self.found_now() {
            if let Some(sample) = one.sample
                && self.records().get(sample).is_none()
            {
                let wrong = format!("{} was removed while its hits were being found", one.name);
                return Err(Refusal::new(wrong, "look shows what's there"));
            }
        }
        Ok(())
    }

    /// Of the samples the step cuts at their hits, the first one whose hits aren't known.
    pub fn wants(&self, cut: Vec<Wanted>) -> Result<Option<Wanted>, Refusal> {
        // What was found in another recording is of no use any more.
        let mut found = self.found_now();
        if let Some(one) = found.find(|one| cut.iter().all(|cut| cut.file != one.file)) {
            let wrong = format!("{} was changed while its hits were being found", one.name);
            return Err(Refusal::new(wrong, "Try again"));
        }
        let is_known = |cut: &Wanted| self.found_now().any(|one| one.file == cut.file);
        Ok(cut.into_iter().find(|cut| !is_known(cut)))
    }
}

/// Has them looked for, unless it's clear at once that they can't be found.
pub(crate) fn look_for(
    call: &mut Call,
    found: Vec<AnyFound>,
    wanted: Wanted,
    steps: usize,
    ask: &Ask,
) -> Result<Waits, Refusal> {
    let Wanted {
        step,
        sample,
        name,
        file,
        seconds,
    } = wanted;
    let no = move |no| in_step(step, steps, no);
    let too_long = |seconds: f64| {
        let minutes = seconds / 60.0;
        let wrong = format!(
            "{name} is {} minutes long, and dawai can find hits in {MINUTES} minutes at most",
            minutes.ceil()
        );
        let refusal = || Refusal::new(wrong, format!("Use {}", slices::WAYS));
        (minutes > MINUTES).then(refusal)
    };
    if let Some(long) = too_long(seconds) {
        return Err(no(long));
    }
    if let Some(bar) = gone_by(call, ask) {
        let wrong = format!("Bar {bar} has already gone by");
        let fix = "Ask for a later bar, or leave `when` out";
        return Err(too_late(&found, bar).unwrap_or_else(|| Refusal::new(wrong, fix)));
    }
    // One that this edit brings in isn't known anywhere else yet.
    let mut new = found.iter().flat_map(AnyFound::new);
    let new = new.find(|one| one.file == file);
    let recording = match new {
        Some(one) => Ok(one.recording.clone()),
        None => call.dawai.recording(&file),
    };
    let recording = recording.map_err(|why| no(not_here(&name, why)))?;
    // A song from elsewhere can say its recording is shorter than it is.
    let really = recording.sound.len() as f64 / f64::from(recording.rate.max(1));
    if let Some(long) = too_long(really) {
        return Err(no(long));
    }
    let busy = Refusal::new(
        format!("dawai was busy, and the hits of {name} weren't found within 50 seconds"),
        "Try again, or use \"8 equal\"",
    );
    let is_in_song = call.dawai.stage().song().records().get(sample).is_some();
    let work = move |_: &dyn Fn() -> bool| {
        let hits = Hits::find(&recording).map_err(|why| {
            let wrong = format!("The hits of {name} can't be found: {why}");
            no(Refusal::new(wrong, format!("Use {}", slices::WAYS)))
        })?;
        let hits = hits.ok_or_else(|| {
            let wrong = format!("There are no clear hits in {name}");
            no(Refusal::new(wrong, "Cut it in equal parts: \"8 equal\""))
        })?;
        Ok(AnyFound::Hits(Found {
            step,
            file,
            name,
            sample: is_in_song.then_some(sample),
            hits,
        }))
    };
    slow::work(call, found, busy, work)
}

/// Without its recording a sample is silent, so where equal parts wouldn't help for long they aren't offered.
fn not_here(name: &str, why: NotHere) -> Refusal {
    let cant = "so its hits can't be found";
    let (wrong, fix) = match why {
        NotHere::Loading => (
            format!("{name} isn't loaded yet, {cant}"),
            "Try again in a moment, or use \"8 equal\"",
        ),
        NotHere::Missing => (
            format!("The file of {name} is missing, {cant}"),
            "Use \"8 equal\", or ask the person where it is",
        ),
        NotHere::CantBeRead(_) => (
            format!("{name} can't be read, {cant}"),
            "Ask the person to look at the file",
        ),
        NotHere::DoesntFit { .. } => (
            format!("There isn't enough memory to read {name}, {cant}"),
            "Use a shorter recording",
        ),
    };
    Refusal::new(wrong, fix)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Bursts at these samples, each this loud, in a second of silence.
    fn bursts(at: &[(usize, f32)]) -> Vec<[f32; 2]> {
        let mut sound = vec![[0.0; 2]; RATE as usize];
        for (start, level) in at {
            for i in 0..2_400.min(sound.len() - start) {
                let x = level * (-(i as f32) / 400.0).exp() * (i as f32 * 0.9).cos();
                sound[start + i] = [x; 2];
            }
        }
        sound
    }

    fn find(sound: Vec<[f32; 2]>) -> Option<Hits> {
        let rate = RATE;
        let sound = sound.into();
        Hits::find(&Recording { rate, sound }).unwrap()
    }

    #[test]
    fn a_silent_start_is_in_no_slice_and_one_that_is_heard_is_in_the_first() {
        let quiet = bursts(&[(12_000, 0.5), (24_000, 0.5)]);
        let places = find(quiet.clone()).unwrap().places(48_000, 64);
        assert!(!places.has_start);
        assert_eq!(places.frames.len(), 2);
        assert!(
            (11_800..12_000).contains(&places.frames[0]),
            "{:?}",
            places.frames
        );

        let mut hum = quiet;
        for (i, sample) in hum[..12_000].iter_mut().enumerate() {
            *sample = [0.01 * (i as f32 * 0.02).sin(); 2];
        }
        let places = find(hum).unwrap().places(48_000, 64);
        assert_eq!((places.has_start, places.frames[0]), (true, 0));
        assert_eq!(places.frames.len(), places.all + 1);
    }

    #[test]
    fn with_too_many_the_strongest_stay_and_nothing_that_is_heard_is_lost() {
        let of = |cuts: &[(usize, f64)]| Hits {
            long: 100_000,
            cuts: cuts.to_vec(),
            first: 1_000,
            short: 1_440,
        };
        let four = [(1_000, 0.0), (20_000, -9.0), (40_000, -1.0), (60_000, -3.0)];
        let all = of(&four);
        let places = all.places(100_000, 3);
        assert_eq!(places.frames, [1_000, 40_000, 60_000]);
        assert_eq!((places.all, places.has_start), (4, false));
        // Once the first hit isn't used, what it was is heard before the first that is.
        let places = of(&[(1_000, -20.0), four[1], four[2], four[3]]).places(100_000, 3);
        assert_eq!(places.frames, [0, 40_000, 60_000]);
        assert!(places.has_start);
        // The song can count its frames another way than the file does.
        assert_eq!(all.places(50_000, 3).frames, [500, 20_000, 30_000]);
    }

    #[test]
    fn a_tone_that_only_swells_and_silence_have_none() {
        assert_eq!(find(bursts(&[])), None);
        let swell = (0..48_000).map(|i| [i as f32 / 48_000.0 * (i as f32 * 0.05).sin() * 0.5; 2]);
        assert_eq!(find(swell.collect()), None);
    }
}

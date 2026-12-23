//! Where two tracks are loud in the same narrow band at the same time.

use crate::{SILENT, UnusableRate, spectrum::Spectrum, usable};
use std::{cmp::Reverse, collections::BTreeSet, fmt, ops::Range};

/// Where the bands start and end, in Hz. The first three are an octave each and the rest a third of
/// one: a window as short as these can't tell narrower ones apart so low down.
const EDGES: [f64; 24] = {
    const THIRD: f64 = 1.259_921_049_894_873_2;
    let mut edges = [0.0; 24];
    (edges[0], edges[1], edges[2], edges[3]) = (22.5, 45.0, 90.0, 180.0);
    let mut i = 4;
    while i < edges.len() {
        edges[i] = edges[i - 1] * THIRD;
        i += 1;
    }
    edges
};
const BANDS: usize = EDGES.len() - 1;

/// How far below the loudest moment and band what two tracks share still counts, in dB.
const NEAR: f64 = 15.0;

/// How many clashes are told.
const WORST: usize = 3;

/// Windows start a quarter of a window apart.
const STEPS: usize = 4;

/// Each beat is looked at in four parts.
const PARTS: u64 = 4;

/// Two tracks that are loud in the same place at the same time.
#[derive(Clone, Debug, PartialEq)]
pub struct Clash {
    /// Which two, as the numbers they were added under, the lower first.
    pub tracks: [usize; 2],
    /// Where, in Hz: from the first to the second.
    pub hz: (f64, f64),
    /// When, in beats, each from the first up to, not including, the second. The first beat given is
    /// 1, and (2.5, 3.0) is the second half of the second. They're in quarters of a beat, in order,
    /// with some time between one and the next.
    pub beats: Vec<(f64, f64)>,
    /// How much, in dB: the most the quieter of the two has in one band and a quarter of a beat,
    /// against the loudest band and quarter of a beat of all the tracks together. It's from −15 to
    /// −3, which is two equally loud tracks sharing the loudest place there is.
    pub db: f64,
}

/// What was found in several sounds played together.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clashes {
    /// The worst first, and at most three. A tie goes to the earliest, then to the lowest.
    pub worst: Vec<Clash>,
    /// Some value was infinite or not a number. Each was measured as 0, so the rest still counts.
    pub not_a_number: bool,
}

/// Finds where tracks clash, from the sound of each, handed over in pieces. Their lengths never
/// change the answer, nor does it matter which track's pieces come first.
///
/// It looks at quarters of a beat through windows of about 43 ms. Left and right are added up, so
/// two tracks on opposite sides clash as much as two in the middle.
///
/// ```
/// use measure::ClashMeter;
///
/// // Four beats of half a second. One tone all the way, and another on the third beat.
/// let tone = |hz: f32, beats: std::ops::Range<usize>| -> Vec<[f32; 2]> {
///     let on = beats.start * 24_000..beats.end * 24_000;
///     let value = |i| 0.5 * (i as f32 / 48_000.0 * hz * std::f32::consts::TAU).sin();
///     (0..96_000).map(|i| [if on.contains(&i) { value(i) } else { 0.0 }; 2]).collect()
/// };
/// let mut meter = ClashMeter::new(48_000, 2, &[0, 24_000, 48_000, 72_000], 96_000)?;
/// meter.add(0, &tone(440.0, 0..4));
/// meter.add(1, &tone(430.0, 2..3));
/// let found = meter.finish();
/// assert_eq!(found.worst[0].tracks, [0, 1]);
/// assert_eq!(found.worst[0].beats, [(3.0, 4.0)]);
/// # Ok::<(), measure::Unusable>(())
/// ```
pub struct ClashMeter {
    /// The sample each quarter of a beat starts on, and then where the last one ends.
    parts: Vec<u64>,
    spectrum: Spectrum,
    /// Which items of a spectrum are in each band.
    bands: [Range<usize>; BANDS],
    tracks: Vec<Track>,
    not_a_number: bool,
}

struct Track {
    /// The samples of the window being filled. It starts as silence, and its middle at the first
    /// beat.
    window: Vec<[f32; 2]>,
    filled: usize,
    /// How many samples have been added, with those before the first beat.
    added: u64,
    /// The sample in the middle of the window being filled.
    middle: u64,
    /// The highest value so far.
    peak: f32,
    /// The energy in each quarter of a beat and band, added up over its windows.
    energy: Vec<[f64; BANDS]>,
}

impl ClashMeter {
    /// `rate` is samples a second, from 8,000 to 384,000. `beats` is the sample each beat falls on,
    /// and `end` the one where the last beat is over. What's before the first beat, and from the end
    /// on, isn't looked at. In 7/8, give quarter notes.
    pub fn new(
        rate: u32,
        tracks: usize,
        beats: &[u64],
        end: u64,
    ) -> Result<ClashMeter, Unusable> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(Unusable::Rate(UnusableRate(rate)));
        }
        let ends = beats.iter().skip(1).chain([&end]);
        let mut parts = Vec::with_capacity(beats.len() * PARTS as usize + 1);
        for (&start, &end) in beats.iter().zip(ends) {
            if end <= start {
                return Err(Unusable::Beats);
            }
            let part = |i| (i as u128 * (end - start) as u128).div_ceil(PARTS as u128) as u64;
            parts.extend((0..PARTS).map(|i| start + part(i)));
        }
        let &first = beats.first().ok_or(Unusable::Beats)?;
        parts.push(end);

        // About 43 ms, so that a kick doesn't reach into the next quarter of a beat. The silence
        // after it makes the steps about 6 Hz, which fall in the same bands at every sample rate.
        let window = (rate as usize / 24).next_power_of_two();
        let length = window * 4;
        let item = |hz: f64| (hz * length as f64 / rate as f64).ceil() as usize;
        let items = |hz| item(hz).min(length / 2 + 1);
        let track = || Track {
            window: vec![[0.0; 2]; window],
            filled: window / 2,
            added: 0,
            middle: first,
            peak: 0.0,
            energy: vec![[0.0; BANDS]; parts.len() - 1],
        };
        Ok(ClashMeter {
            spectrum: Spectrum::new(window, length),
            bands: std::array::from_fn(|i| items(EDGES[i])..items(EDGES[i + 1])),
            tracks: (0..tracks).map(|_| track()).collect(),
            parts,
            not_a_number: false,
        })
    }

    /// The next piece of one track's sound. Tracks count from 0. Each item is one sample of the left
    /// and one of the right. A track that gets less than the others is silent after that.
    pub fn add(&mut self, track: usize, piece: &[[f32; 2]]) {
        let track = &mut self.tracks[track];
        let (first, end) = (self.parts[0], self.parts[self.parts.len() - 1]);
        // How many samples of this piece are before a moment.
        let before = |at: u64| at.saturating_sub(track.added).min(piece.len() as u64) as usize;
        let inside = &piece[before(first)..before(end)];
        track.added += piece.len() as u64;

        let mut clean = [[0.0; 2]; 512];
        for piece in inside.chunks(clean.len()) {
            let clean = &mut clean[..piece.len()];
            for (clean, sample) in clean.iter_mut().zip(piece) {
                self.not_a_number |= sample.iter().any(|v| !v.is_finite());
                *clean = sample.map(usable);
                track.peak = clean.iter().fold(track.peak, |peak, v| peak.max(v.abs()));
            }
            track.fill(clean, &mut self.spectrum, &self.bands, &self.parts);
        }
    }

    /// The clashes, once every track's whole sound has been added.
    pub fn finish(mut self) -> Clashes {
        for track in &mut self.tracks {
            // Silence, until the last samples have been in the middle of a window too.
            let after = vec![[0.0; 2]; track.window.len()];
            track.fill(&after, &mut self.spectrum, &self.bands, &self.parts);
        }
        let mut worst = self.all();
        // In steps of a hundredth of a dB, so that a tie isn't settled by the last digits. Those in
        // a tie stay in the order they were found: the lowest first, then as the tracks were given.
        worst.sort_by_key(|clash| {
            let place = Reverse((clash.db * 100.0).round() as i64);
            let start = (clash.beats[0].0 * PARTS as f64) as u64;
            (place, start, (clash.hz.0 * 10.0) as u64)
        });
        worst.truncate(WORST);
        Clashes {
            worst,
            not_a_number: self.not_a_number,
        }
    }

    fn all(&self) -> Vec<Clash> {
        let step = (self.tracks.first()).map_or(1, |track| track.window.len() / STEPS) as u64;
        // The average energy over the windows in each quarter of a beat. With their sum, a slower
        // tempo would count for more.
        let windows: Vec<f64> = self
            .parts
            .windows(2)
            .map(|part| {
                let before = |at: u64| (at - self.parts[0]).div_ceil(step);
                (before(part[1]) - before(part[0])).max(1) as f64
            })
            .collect();
        let average = |track: &Track, part: usize, band: usize| {
            track.energy[part][band] / windows[part]
        };
        let heard: Vec<(usize, &Track)> = (self.tracks.iter().enumerate())
            .filter(|(_, track)| track.peak > SILENT)
            .collect();

        let mut loudest = 0f64;
        for part in 0..windows.len() {
            for band in 0..BANDS {
                let mut energy: Vec<f64> = (heard.iter())
                    .map(|(_, track)| average(track, part, band))
                    .collect();
                // Adding them in another order would change the last digits.
                energy.sort_by(f64::total_cmp);
                loudest = loudest.max(energy.iter().sum());
            }
        }
        if loudest == 0.0 {
            return Vec::new();
        }
        let least = loudest * 10f64.powf(-NEAR / 10.0);

        let mut found = Vec::new();
        for (i, &(a, one)) in heard.iter().enumerate() {
            for &(b, other) in &heard[i + 1..] {
                // What they share is what the quieter one has. For each band, the parts of the
                // stretch where that's enough, and how much it is.
                let shared: Vec<Vec<(usize, f64)>> = (0..BANDS)
                    .map(|band| {
                        (0..windows.len())
                            .map(|part| {
                                let [one, other] = [one, other].map(|t| average(t, part, band));
                                (part, one.min(other))
                            })
                            .filter(|&(_, energy)| energy >= least)
                            .collect()
                    })
                    .collect();
                // Neighbouring bands are one clash.
                let mut band = 0;
                for run in shared.chunk_by(|a, b| !a.is_empty() && !b.is_empty()) {
                    let hz = (EDGES[band], EDGES[band + run.len()]);
                    band += run.len();
                    let most = run.iter().flatten().fold(0f64, |most, at| most.max(at.1));
                    if most > 0.0 {
                        found.push(Clash {
                            tracks: [a, b],
                            hz,
                            beats: beats(run.iter().flatten().map(|at| at.0).collect()),
                            db: 10.0 * (most / loudest).log10(),
                        });
                    }
                }
            }
        }
        found
    }
}

impl Track {
    /// Every value must be a number, and in the stretch that's looked at.
    fn fill(
        &mut self,
        mut piece: &[[f32; 2]],
        spectrum: &mut Spectrum,
        bands: &[Range<usize>; BANDS],
        parts: &[u64],
    ) {
        while !piece.is_empty() {
            let take = piece.len().min(self.window.len() - self.filled);
            self.window[self.filled..self.filled + take].copy_from_slice(&piece[..take]);
            self.filled += take;
            piece = &piece[take..];
            if self.filled == self.window.len() {
                // The window belongs to the quarter of a beat its middle is in.
                let part = parts.partition_point(|&start| start <= self.middle) - 1;
                let sounds = self.window.iter().flatten().any(|&v| v != 0.0);
                if let Some(sums) = self.energy.get_mut(part).filter(|_| sounds) {
                    let energy = spectrum.of(&self.window);
                    for (sum, band) in sums.iter_mut().zip(bands) {
                        *sum += energy[band.clone()].iter().sum::<f64>();
                    }
                }
                let step = self.window.len() / STEPS;
                self.window.copy_within(step.., 0);
                self.filled -= step;
                self.middle += step as u64;
            }
        }
    }
}

/// Quarters of a beat, in any order and some of them twice, as stretches of beats.
fn beats(parts: BTreeSet<usize>) -> Vec<(f64, f64)> {
    let beat = |part: usize| 1.0 + part as f64 / PARTS as f64;
    let parts: Vec<usize> = parts.into_iter().collect();
    parts
        .chunk_by(|a, b| a + 1 == *b)
        .map(|run| (beat(run[0]), beat(run[run.len() - 1] + 1)))
        .collect()
}

/// Why clashes can't be looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable {
    Rate(UnusableRate),
    /// There are none, or one isn't after the one before it, or the end isn't after them all.
    Beats,
}

impl fmt::Display for Unusable {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Unusable::Rate(rate) => rate.fmt(f),
            Unusable::Beats => write!(
                f,
                "Can't look for clashes on these beats. It takes at least one, each later than the \
                 one before, and an end later than them all."
            ),
        }
    }
}

impl std::error::Error for Unusable {}

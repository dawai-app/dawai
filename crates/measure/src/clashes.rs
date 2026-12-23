//! Where two tracks are loud in the same narrow band at the same time.

use crate::{SILENT, UnusableRate, spectrum::Spectrum, usable};
use std::{
    cmp::Reverse,
    collections::{BTreeSet, VecDeque},
    fmt,
    ops::Range,
};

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
    /// Where, in Hz: from the first to the second. Neighbouring bands are one clash, even on different
    /// beats. The range and the beats each cover the whole clash, so not every beat has all of the
    /// range.
    ///
    /// A window this short blurs a tone by up to about 47 Hz either way. So notes just outside the
    /// range can count, and two low notes a few steps apart can be told as a clash: held tones of
    /// 220 and 294 Hz are, at 227–286 Hz.
    pub hz: (f64, f64),
    /// When, in beats, each from the first up to, not including, the second. The first beat given is
    /// 1, and (2.5, 3.0) is the second half of the second. They're in quarters of a beat, in order,
    /// with some time between one and the next.
    pub beats: Vec<(f64, f64)>,
    /// How much, in dB: the most that both have at once in one band, over a quarter of a beat,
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
/// A clash is told only when it's loud in the whole: one between two quiet tracks is missed under a
/// loud kick and bass, and found when those two are measured by themselves.
///
/// It looks at quarters of a beat through windows of about 43 ms. Left and right are added up, so
/// two tracks on opposite sides clash as much as two in the middle.
///
/// Hand the tracks over side by side, a piece of each in turn, and it needs little memory:
/// about 10 MB for 5 minutes of 30 tracks, and more only when many play the same thing equally
/// loud. If one is ahead, about a twentieth of the sound it's ahead by is kept.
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
    /// The sample of the first beat, and the one where the last is over.
    first: u64,
    end: u64,
    /// Which windows are in each quarter of a beat: those with their middle in it. The first
    /// window's is at the first beat.
    parts: Vec<Range<usize>>,
    /// How many of those have been settled: every track has been measured for all of it.
    settled: usize,
    /// The most energy there has been in one band and quarter of a beat, with all tracks added up.
    loudest: f64,
    /// Every place where two tracks share enough of that, so far.
    shared: Vec<Shared>,
    spectrum: Spectrum,
    /// Which items of a spectrum are in each band.
    bands: [Range<usize>; BANDS],
    tracks: Vec<Track>,
    not_a_number: bool,
}

/// What two tracks have at once in one band and quarter of a beat. It's kept small, because many
/// tracks playing the same thing make a lot of them. Each of the two has at least a 32nd of the
/// loudest place's energy, so however many tracks there are, no more than 31 can be in it at once.
struct Shared {
    energy: f64,
    tracks: [u32; 2],
    part: u32,
    band: u8,
}

struct Track {
    /// The samples of the window being filled. It starts half full of silence.
    window: Vec<[f32; 2]>,
    filled: usize,
    /// How many samples have been added, with those before the first beat.
    added: u64,
    /// The highest value so far.
    peak: f32,
    /// The energy in each band, for every window since the last quarter of a beat that was settled.
    energy: VecDeque<[f64; BANDS]>,
}

impl ClashMeter {
    /// `rate` is samples a second, from 8,000 to 384,000. `beats` is the sample each beat falls on,
    /// and `end` the one where the last beat is over. What's before the first beat, and from the end
    /// on, isn't looked at. In 7/8, give quarter notes.
    pub fn new(rate: u32, tracks: usize, beats: &[u64], end: u64) -> Result<ClashMeter, Unusable> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(Unusable::Rate(UnusableRate(rate)));
        }
        // About 43 ms, so that a kick doesn't reach into the next quarter of a beat. The silence
        // after it makes the steps about 6 Hz, which fall in the same bands at every sample rate.
        let window = (rate as usize / 24).next_power_of_two();
        let length = window * 4;
        let item = |hz: f64| (hz * length as f64 / rate as f64).ceil() as usize;
        let items = |hz| item(hz).min(length / 2 + 1);

        let &first = beats.first().ok_or(Unusable::Beats)?;
        let windows = |at: u64| (at - first).div_ceil((window / STEPS) as u64) as usize;
        let mut parts = Vec::with_capacity(beats.len() * PARTS as usize);
        for (&start, &end) in beats.iter().zip(beats.iter().skip(1).chain([&end])) {
            if end <= start {
                return Err(Unusable::Beats);
            }
            let long = (end - start) as u128;
            let part = |i: u64| start + (i as u128 * long).div_ceil(PARTS as u128) as u64;
            parts.extend((0..PARTS).map(|i| windows(part(i))..windows(part(i + 1))));
        }

        let track = || Track {
            window: vec![[0.0; 2]; window],
            filled: window / 2,
            added: 0,
            peak: 0.0,
            energy: VecDeque::new(),
        };
        Ok(ClashMeter {
            spectrum: Spectrum::new(window, length),
            bands: std::array::from_fn(|i| items(EDGES[i])..items(EDGES[i + 1])),
            tracks: (0..tracks).map(|_| track()).collect(),
            first,
            end,
            parts,
            settled: 0,
            loudest: 0.0,
            shared: Vec::new(),
            not_a_number: false,
        })
    }

    /// The next piece of one track's sound. Tracks count from 0. Each item is one sample of the left
    /// and one of the right. A track that gets less than the others is silent after that.
    pub fn add(&mut self, track: usize, piece: &[[f32; 2]]) {
        let track = &mut self.tracks[track];
        // How many samples of this piece are before a moment.
        let before = |at: u64| at.saturating_sub(track.added).min(piece.len() as u64) as usize;
        let inside = &piece[before(self.first)..before(self.end)];
        track.added += piece.len() as u64;

        let mut clean = [[0.0; 2]; 512];
        for piece in inside.chunks(clean.len()) {
            let clean = &mut clean[..piece.len()];
            for (clean, sample) in clean.iter_mut().zip(piece) {
                self.not_a_number |= sample.iter().any(|v| !v.is_finite());
                *clean = sample.map(usable);
                track.peak = clean.iter().fold(track.peak, |peak, v| peak.max(v.abs()));
            }
            track.fill(clean, &mut self.spectrum, &self.bands);
        }
        while let Some(part) = self.parts.get(self.settled)
            && (self.tracks.iter()).all(|track| track.energy.len() >= part.len())
        {
            self.settle();
        }
    }

    /// The clashes, once every track's whole sound has been added.
    pub fn finish(mut self) -> Clashes {
        for track in &mut self.tracks {
            // Silence, until the last samples have been in the middle of a window too.
            let after = vec![[0.0; 2]; track.window.len()];
            track.fill(&after, &mut self.spectrum, &self.bands);
        }
        while self.settled < self.parts.len() {
            self.settle();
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

    /// Works out what's shared in the next quarter of a beat, and lets go of its windows.
    fn settle(&mut self) {
        let windows = self.parts[self.settled].len();
        let part: Vec<Vec<[f64; BANDS]>> = (self.tracks.iter_mut())
            .map(|track| {
                track
                    .energy
                    .drain(..windows.min(track.energy.len()))
                    .collect()
            })
            .collect();

        let alone: Vec<_> = (part.iter())
            .map(|track| average(windows, track.iter().copied()))
            .collect();
        let before = self.loudest;
        for band in 0..BANDS {
            let mut energy: Vec<f64> = alone.iter().map(|track| track[band]).collect();
            // Adding them in another order would change the last digits.
            energy.sort_by(f64::total_cmp);
            self.loudest = self.loudest.max(energy.iter().sum());
        }
        let least = self.least();
        if self.loudest > before {
            self.shared.retain(|shared| shared.energy >= least);
        }

        for (a, one) in part.iter().enumerate() {
            for (b, other) in part.iter().enumerate().skip(a + 1) {
                // It can't be more than either has, and for most pairs that's already too little.
                if (0..BANDS).all(|band| alone[a][band].min(alone[b][band]) < least) {
                    continue;
                }
                // What they share is what the quieter one has, window by window: one early in a
                // quarter of a beat and the other late in it aren't heard at once.
                let both = one.iter().zip(other);
                let both = both.map(|(one, other)| std::array::from_fn(|i| one[i].min(other[i])));
                for (band, energy) in average(windows, both).into_iter().enumerate() {
                    if energy > 0.0 && energy >= least {
                        self.shared.push(Shared {
                            energy,
                            tracks: [a as u32, b as u32],
                            part: self.settled as u32,
                            band: band as u8,
                        });
                    }
                }
            }
        }
        self.settled += 1;
    }

    /// The least two tracks must share for it to count.
    fn least(&self) -> f64 {
        self.loudest * 10f64.powf(-NEAR / 10.0)
    }

    /// Every clash, by its tracks and then from low to high.
    fn all(&mut self) -> Vec<Clash> {
        let silent = |track: u32| self.tracks[track as usize].peak <= SILENT;
        self.shared
            .retain(|shared| !shared.tracks.map(silent).contains(&true));
        self.shared
            .sort_unstable_by_key(|shared| (shared.tracks, shared.band, shared.part));
        // Neighbouring bands are one clash.
        self.shared
            .chunk_by(|a, b| a.tracks == b.tracks && b.band - a.band <= 1)
            .map(|places| {
                let most = places.iter().fold(0f64, |most, at| most.max(at.energy));
                let [low, high] = [0, places.len() - 1].map(|i| places[i].band as usize);
                Clash {
                    tracks: places[0].tracks.map(|track| track as usize),
                    hz: (EDGES[low], EDGES[high + 1]),
                    beats: beats(places.iter().map(|at| at.part as usize).collect()),
                    db: 10.0 * (most / self.loudest).log10(),
                }
            })
            .collect()
    }
}

/// The average energy over the windows of one quarter of a beat. With their sum, a slower tempo
/// would count for more. If there's energy for fewer of them, the rest are silent.
fn average(windows: usize, energy: impl Iterator<Item = [f64; BANDS]>) -> [f64; BANDS] {
    let mut sum = [0.0; BANDS];
    for window in energy {
        for (sum, energy) in sum.iter_mut().zip(window) {
            *sum += energy;
        }
    }
    sum.map(|sum| sum / windows.max(1) as f64)
}

impl Track {
    /// Every value must be a number, and in the stretch that's looked at.
    fn fill(
        &mut self,
        mut piece: &[[f32; 2]],
        spectrum: &mut Spectrum,
        bands: &[Range<usize>; BANDS],
    ) {
        while !piece.is_empty() {
            let take = piece.len().min(self.window.len() - self.filled);
            self.window[self.filled..self.filled + take].copy_from_slice(&piece[..take]);
            self.filled += take;
            piece = &piece[take..];
            if self.filled == self.window.len() {
                let mut found = [0.0; BANDS];
                // Many tracks are silent much of the time, and this is where the time goes.
                if self.window.iter().flatten().any(|&v| v != 0.0) {
                    let energy = spectrum.of(&self.window);
                    found = std::array::from_fn(|i| energy[bands[i].clone()].iter().sum());
                }
                self.energy.push_back(found);
                let step = self.window.len() / STEPS;
                self.window.copy_within(step.., 0);
                self.filled -= step;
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

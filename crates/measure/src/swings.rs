//! How a sound moves while a note is held: how far it goes down and comes back in each range, such as with an LFO, or two
//! tones that beat against each other.

use crate::spectrum::Spectrum;
use crate::{BANDS, UnusableRate, usable};
use std::ops::Range;

/// The two lowest ranges are looked at through windows of a sixth of a second, and the others through half of that. With
/// shorter ones the waves of a low note look like movement. Longer ones smooth a wobble away.
const LONG: u32 = 6;
const SHORT: u32 = 12;

/// Windows start a quarter of a window apart.
const STEPS: usize = 4;

/// So long after a note begins, in seconds, the last note's ringing no longer counts.
const RINGS: f64 = 0.2;

/// A note says how it moves if it's held for this long after that, in seconds.
const LEAST: f64 = 1.0;

/// A window this far down, in dB, is as good as silent.
const SILENCE: f64 = 40.0;

/// Where both what comes before and what comes after get no nearer than this to the loudest, in dB, it has rung out.
const RUNG_OUT: f64 = 25.0;

/// This part of the windows is at or below the number that's given. A short hole says little.
const MOST: f64 = 0.95;

/// A range with less than this part of the energy is too quiet to tell: −25 dB.
const HEARD: f64 = 1.0 / 300.0;

/// How often is told from this many dB on.
const TOLD: f64 = 1.0;

/// Rounds are even if how long they last spreads by less than this part of their average.
const EVEN: f64 = 0.3;

/// How far each range goes down and comes back while a note is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    /// In dB, for each of the [`BANDS`]. A sound that only dies away, or only swells, gives 0. None for one that's too quiet
    /// to tell.
    pub by: [Option<f64>; 6],
    /// How often, in the range that moves most. None if that's less than 1 dB, or it never comes round twice in one note.
    pub often: Option<Often>,
}

/// How often a sound comes round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Often {
    /// The average time from one lowest point to the next, in seconds.
    pub every: f64,
    /// Whether those times are nearly the same.
    pub even: bool,
}

/// Measures how a stereo sound moves, handed over in pieces. Their lengths never change the answer.
///
/// ```
/// use measure::SwingMeter;
/// use std::f64::consts::TAU;
///
/// // One note of 3 s at 440 Hz, that goes down to half and up again twice a second.
/// let sound: Vec<[f32; 2]> = (0..144_000)
///     .map(|i| f64::from(i) / 48_000.0)
///     .map(|t| [((0.75 + 0.25 * (TAU * 2.0 * t).cos()) * (TAU * 440.0 * t).sin()) as f32; 2])
///     .collect();
/// let mut meter = SwingMeter::new(48_000, &[0])?;
/// meter.add(&sound);
/// let swing = meter.finish().unwrap();
/// assert_eq!(swing.by[2].unwrap().round(), 6.0);
/// assert!((swing.often.unwrap().every - 0.5).abs() < 0.03);
/// # Ok::<(), measure::UnusableRate>(())
/// ```
pub struct SwingMeter {
    rate: f64,
    added: u64,
    /// Where each held note counts, in samples. How long the last one is isn't known before the end.
    held: Vec<Range<u64>>,
    long: Windows,
    short: Windows,
}

impl SwingMeter {
    /// `rate` is samples a second, from 8,000 to 384,000. `notes` is where each note begins, in samples and in order.
    pub fn new(rate: u32, notes: &[u64]) -> Result<SwingMeter, UnusableRate> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(UnusableRate(rate));
        }
        let ends = notes.iter().skip(1).copied().chain([u64::MAX]);
        let rings = (RINGS * f64::from(rate)) as u64;
        let mut held: Vec<Range<u64>> = (notes.iter().zip(ends))
            .map(|(note, end)| note + rings..end)
            .collect();
        let rate = f64::from(rate);
        held.retain(|held| long_enough(held, rate));
        Ok(SwingMeter {
            rate,
            added: 0,
            held,
            long: Windows::new(rate as u32, LONG, 0..2),
            short: Windows::new(rate as u32, SHORT, 2..BANDS.len()),
        })
    }

    /// The next piece of the sound. Each item is one sample of the left and one of the right. A value that's infinite or not a
    /// number counts as 0.
    pub fn add(&mut self, piece: &[[f32; 2]]) {
        let mut clean = [[0.0; 2]; 512];
        for piece in piece.chunks(clean.len()) {
            let clean = &mut clean[..piece.len()];
            for (clean, sample) in clean.iter_mut().zip(piece) {
                *clean = sample.map(usable);
            }
            self.long.add(clean, &self.held);
            self.short.add(clean, &self.held);
            self.added += piece.len() as u64;
        }
    }

    /// What was found, once the whole sound has been added. None if no note is held for long enough: about 1.2 s.
    pub fn finish(mut self) -> Option<Swing> {
        if let Some(last) = self.held.last_mut() {
            last.end = last.end.min(self.added);
        }
        self.held.retain(|held| long_enough(held, self.rate));
        if self.held.is_empty() {
            return None;
        }
        let mut by = [None; BANDS.len()];
        let mut most = (0.0, None);
        for windows in [&self.long, &self.short] {
            for (at, band) in windows.bands.clone().enumerate() {
                let Some((moves, levels)) = windows.moves(at, &self.held) else {
                    continue;
                };
                by[band] = Some(moves);
                if moves > most.0 {
                    let every = windows.step as f64 / self.rate;
                    most = (moves, often(&levels, moves / 2.0, every));
                }
            }
        }
        Some(Swing {
            by,
            often: most.1.filter(|_| most.0 >= TOLD),
        })
    }
}

fn long_enough(held: &Range<u64>, rate: f64) -> bool {
    held.end.saturating_sub(held.start) as f64 >= LEAST * rate
}

/// The energy of some of the ranges, in windows of one length.
struct Windows {
    spectrum: Spectrum,
    window: Vec<[f32; 2]>,
    filled: usize,
    step: usize,
    /// The sample the window being filled begins at.
    begins: u64,
    bands: Range<usize>,
    /// The items of a spectrum that belong to each of them.
    items: Vec<Range<usize>>,
    /// For each window within a held note: where it begins, its energy in each range, and all of it.
    found: Vec<(u64, Vec<f64>, f64)>,
}

impl Windows {
    fn new(rate: u32, part: u32, bands: Range<usize>) -> Windows {
        let length = (rate / part).next_power_of_two() as usize;
        let item = |hz: f64| {
            let at = (hz * length as f64 / f64::from(rate)).ceil();
            (at as usize).min(length / 2 + 1)
        };
        Windows {
            spectrum: Spectrum::new(length, length),
            window: vec![[0.0; 2]; length],
            filled: 0,
            step: length / STEPS,
            begins: 0,
            items: (BANDS[bands.clone()].iter())
                .map(|&(from, to)| item(from)..item(to))
                .collect(),
            bands,
            found: Vec::new(),
        }
    }

    fn add(&mut self, mut piece: &[[f32; 2]], held: &[Range<u64>]) {
        while !piece.is_empty() {
            let take = piece.len().min(self.window.len() - self.filled);
            self.window[self.filled..self.filled + take].copy_from_slice(&piece[..take]);
            self.filled += take;
            piece = &piece[take..];
            if self.filled == self.window.len() {
                if held.iter().any(|held| self.lies_in(self.begins, held)) {
                    let energy = self.spectrum.of(&self.window);
                    let bands = self.items.iter().map(|at| energy[at.clone()].iter().sum());
                    let found = (self.begins, bands.collect(), energy.iter().sum());
                    self.found.push(found);
                }
                self.window.copy_within(self.step.., 0);
                self.filled -= self.step;
                self.begins += self.step as u64;
            }
        }
    }

    fn lies_in(&self, begins: u64, held: &Range<u64>) -> bool {
        begins >= held.start && begins + self.window.len() as u64 <= held.end
    }

    /// How far one range goes down and comes back, and how loud it is in dB, window by window, in each held note. None if it's
    /// too quiet.
    fn moves(&self, band: usize, held: &[Range<u64>]) -> Option<(f64, Vec<Vec<f64>>)> {
        let (mut heard, mut all) = (0.0, 0.0);
        let mut down = Vec::new();
        let mut levels = Vec::new();
        for held in held {
            let found = || self.found.iter().filter(|at| self.lies_in(at.0, held));
            let energies: Vec<f64> = found().map(|at| at.1[band]).collect();
            let here: f64 = energies.iter().sum();
            let whole: f64 = found().map(|at| at.2).sum();
            heard += here;
            all += whole;
            // In a tune, a range can be loud in one note and only hold the edge of another's lowest tone, which flickers.
            if here < whole * HEARD {
                continue;
            }
            let kept = below(&energies);
            down.extend(kept.iter().map(|at| at.0));
            levels.push(kept.into_iter().map(|at| at.1).collect());
        }
        if down.is_empty() || heard < all * HEARD {
            return None;
        }
        down.sort_by(f64::total_cmp);
        let most = (down.len() as f64 * MOST).ceil() as usize - 1;
        Some((down[most], levels))
    }
}

/// For each window of a held note: how many dB it's below both the loudest before it and the loudest after it, and how loud it
/// is. So where a sound only dies away or only swells, that's 0. Windows where it has rung out are left out.
fn below(energies: &[f64]) -> Vec<(f64, f64)> {
    let loudest = energies.iter().copied().fold(0.0, f64::max);
    if loudest == 0.0 {
        return Vec::new();
    }
    let mut after: Vec<f64> = (energies.iter().rev())
        .scan(0.0, |most, &energy| {
            *most = energy.max(*most);
            Some(*most)
        })
        .collect();
    after.reverse();
    let mut before = 0f64;
    let decibels = |part: f64| 10.0 * part.log10();
    (energies.iter().zip(after))
        .filter_map(|(&energy, after)| {
            before = before.max(energy);
            let around = before.min(after);
            if decibels(around / loudest) < -RUNG_OUT {
                return None;
            }
            let down = decibels(around / energy).min(SILENCE);
            Some((down, decibels(around / loudest) - down))
        })
        .collect()
}

/// How often it goes down by so many dB and up again by as much. `every` is the time from one window to the next, in seconds.
fn often(levels: &[Vec<f64>], half: f64, every: f64) -> Option<Often> {
    let mut rounds = Vec::new();
    for levels in levels {
        // The highest since the last round, or once it's gone down, where it's lowest. And where the last round was lowest.
        let (mut highest, mut lowest, mut last) = (f64::NEG_INFINITY, None, None);
        for (at, &level) in levels.iter().enumerate() {
            match lowest {
                None => {
                    highest = level.max(highest);
                    if level <= highest - half {
                        lowest = Some((at, level));
                    }
                }
                Some((_, low)) if level < low => lowest = Some((at, level)),
                Some((low_at, low)) if level >= low + half => {
                    rounds.extend(last.map(|last| (low_at - last) as f64 * every));
                    last = Some(low_at);
                    (highest, lowest) = (level, None);
                }
                Some(_) => (),
            }
        }
    }
    let many = rounds.len() as f64;
    let average = rounds.iter().sum::<f64>() / many;
    let spread = rounds
        .iter()
        .map(|round| (round - average).powi(2))
        .sum::<f64>()
        / many;
    (!rounds.is_empty()).then(|| Often {
        every: average,
        even: spread.sqrt() < EVEN * average,
    })
}

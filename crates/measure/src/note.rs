//! One note by itself: its pitch, and how its brightness moves.

use crate::{SILENT, UnusableRate, spectrum::Spectrum, spectrum::brightness, usable};
use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::{f64::consts::TAU, sync::Arc};

/// The lowest and highest pitch that's looked for, in Hz: from just under G0 to about D♯8.
const LOWEST: f64 = 24.0;
const HIGHEST: f64 = 5_000.0;

/// How well a moment must match itself one period later, where 1 is exactly.
const CLEAR: f64 = 0.9;

/// A period also matches itself after two or three of them. The first that's nearly as good as the
/// best is the one that's heard.
const NEARLY: f64 = 0.93;

/// How much of a note's energy must be at its pitch, and how far from it still counts, in semitones.
const MOST: f64 = 0.5;
const NEAR: f64 = 0.6;

/// An overtone with less of the energy than this isn't there: −30 dB.
const FAINT: f64 = 0.001;

/// A tone without overtones has at least this much of the energy. With less, it's what lies between
/// two that are close together.
const PLAIN: f64 = 0.7;

/// A vibrato moves a tone's energy away from its pitch, but hardly within this many waves.
const FEW: f64 = 4.0;

/// With fewer stretches of that length in a window, its pitch is so low that a vibrato does no harm.
const STRETCHES: usize = 8;

/// A tone that wavers has at least this much of the energy at its pitch, stretch by stretch.
const WAVERING: f64 = 0.9;

/// A moment more than 30 dB below the loudest doesn't count for brightness. As a note goes out, any
/// faint hiss behind it would otherwise be its brightest moment.
const QUIET: f64 = 0.001;

/// The first moment that's this near the loudest counts as it, so that a steady note is loudest from its start: 0.1 dB.
const AS_LOUD: f64 = 0.977;

/// As bright as this part of the brightest moment is as good as there. A filter that stays open
/// still wavers a little.
const OPEN: f64 = 0.98;

/// What was measured about the sound of one note.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Note {
    /// The pitch it has for at least half of its energy. None when there's no clear one: noise, most
    /// drums, several notes at once, a pitch that keeps sliding, or a sound too short to tell. A light
    /// vibrato has the pitch it moves around. A drum that rings on one pitch has that pitch. Two low plain tones less than 10 Hz apart have one
    /// between them: they sound like one that swells and fades.
    pub pitch: Option<Pitch>,
    /// How its brightness moves. None when it's silent.
    pub brightness: Option<Moves>,
    /// How it falls while it's held. None unless [`NoteMeter::held`] said for how long that is, or when it's held for less
    /// than about 65 ms, or is still getting louder in the last third of that.
    pub falls: Option<Falls>,
    /// Some value was infinite or not a number. Each was measured as 0, so the rest still counts.
    pub not_a_number: bool,
}

/// A pitch, as the nearest note and how far it is from that.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pitch {
    /// The nearest note: 60 is C4, and 69 is A4, which is 440 Hz.
    pub note: u8,
    /// Hundredths of a semitone above that note, or below it when it's negative: from −50 to 50.
    pub cents: f64,
}

/// How loud a note stays while it's held, over about 43 ms at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Falls {
    /// How many dB below its loudest it settles: the middle of the last third of the time it's held.
    pub by: f64,
    /// When it's halfway there, in seconds from the first sample added.
    pub halfway: f64,
}

/// Brightness as a note goes on, each in Hz: the middle of its energy, as in
/// [`Numbers`](crate::Numbers), over about 43 ms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moves {
    /// As it starts, over its first 43 ms.
    pub start: f64,
    /// At its brightest.
    pub top: f64,
    /// When it first gets there, or within 2 % of it, in seconds from the first sample added. So for
    /// a filter that opens and stays open, it's when it's open.
    pub top_at: f64,
    /// Once it settles: what's usual over the last third of the time it's held. If that isn't known, or
    /// is too short, it's the last third of all of it, up to where it's 30 dB below its loudest. If it's
    /// still moving there, that's the middle of what it moves through.
    pub settled: f64,
}

/// Measures the sound of one note, handed over in pieces. Their lengths never change the answer.
///
/// ```
/// use measure::NoteMeter;
///
/// // Half a second of a plain tone at 440 Hz.
/// let tone: Vec<[f32; 2]> = (0..24_000)
///     .map(|i| [0.5 * (i as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin(); 2])
///     .collect();
/// let mut meter = NoteMeter::new(48_000)?;
/// meter.add(&tone);
/// let pitch = meter.finish().pitch.unwrap();
/// assert_eq!(pitch.note, 69);
/// assert!(pitch.cents.abs() < 1.0);
/// # Ok::<(), measure::UnusableRate>(())
/// ```
pub struct NoteMeter {
    rate: f64,
    /// How many samples have been added.
    added: u64,
    /// The first sample after it's let go.
    ends: Option<u64>,
    /// The first sample above −60 dB, and the one after the last. Windows start at the first.
    sounds: Option<(u64, u64)>,
    for_pitch: Windows,
    for_brightness: Windows,
    repeats: Repeats,
    spectrum: Spectrum,
    /// The Hz from each item of a spectrum to the next.
    apart: f64,
    /// For each window, its energy and its pitch in semitones, if it has a clear one.
    pitches: Vec<(f64, Option<f64>)>,
    /// For each window, its energy and its brightness.
    brightnesses: Vec<(f64, f64)>,
    not_a_number: bool,
}

impl NoteMeter {
    /// `rate` is samples a second, from 8,000 to 384,000. Pitches above an eighth of it aren't found.
    pub fn new(rate: u32) -> Result<NoteMeter, UnusableRate> {
        if !(8_000..=384_000).contains(&rate) {
            return Err(UnusableRate(rate));
        }
        // 100 ms, which holds the lowest pitch more than twice.
        let long = rate as usize / 10;
        // About 43 ms, with silence after it for finer steps, as for clashes.
        let short = (rate as usize / 24).next_power_of_two();
        Ok(NoteMeter {
            rate: rate as f64,
            added: 0,
            ends: None,
            sounds: None,
            for_pitch: Windows::new(long),
            for_brightness: Windows::new(short),
            repeats: Repeats::new(rate as f64, long),
            spectrum: Spectrum::new(short, short * 4),
            apart: rate as f64 / (short * 4) as f64,
            pitches: Vec::new(),
            brightnesses: Vec::new(),
            not_a_number: false,
        })
    }

    /// The note is let go after so many samples. What comes later is it fading, which isn't where it settles.
    pub fn held(self, samples: u64) -> NoteMeter {
        NoteMeter {
            ends: Some(samples),
            ..self
        }
    }

    /// The next piece of the sound. Each item is one sample of the left and one of the right.
    pub fn add(&mut self, piece: &[[f32; 2]]) {
        let mut clean = [[0.0; 2]; 512];
        for piece in piece.chunks(clean.len()) {
            let clean = &mut clean[..piece.len()];
            for (clean, sample) in clean.iter_mut().zip(piece) {
                self.not_a_number |= sample.iter().any(|v| !v.is_finite());
                *clean = sample.map(usable);
            }
            let loud = |sample: &[f32; 2]| sample.iter().any(|v| v.abs() > SILENT);
            if let Some(last) = clean.iter().rposition(loud) {
                let first = clean.iter().position(loud).unwrap_or(last);
                let end = self.added + last as u64 + 1;
                let start = (self.sounds).map_or(self.added + first as u64, |(start, _)| start);
                self.sounds = Some((start, end));
            }
            if let Some((start, _)) = self.sounds {
                let before = start.saturating_sub(self.added) as usize;
                self.measure(&clean[before..]);
            }
            self.added += piece.len() as u64;
        }
    }

    fn measure(&mut self, clean: &[[f32; 2]]) {
        self.for_pitch.fill(clean, |window| {
            self.pitches.push(self.repeats.of(window));
        });
        self.for_brightness.fill(clean, |window| {
            let energy = self.spectrum.of(window);
            let hz = brightness(energy, self.apart).unwrap_or(0.0);
            self.brightnesses.push((energy.iter().sum(), hz));
        });
    }

    /// The numbers, once the whole sound has been added.
    pub fn finish(mut self) -> Note {
        let Some((start, end)) = self.sounds else {
            return Note {
                not_a_number: self.not_a_number,
                ..Note::default()
            };
        };
        // Silence, until every window that starts within the sound is full.
        let after = vec![[0.0; 2]; self.for_pitch.window.len()];
        self.measure(&after);
        Note {
            pitch: self.pitch(),
            brightness: self.moves(start, (end - start) as usize),
            falls: self.falls(start),
            not_a_number: self.not_a_number,
        }
    }

    fn pitch(&self) -> Option<Pitch> {
        let mut clear: Vec<(f64, f64)> = (self.pitches.iter())
            .filter_map(|&(energy, pitch)| Some((pitch?, energy)))
            .collect();
        clear.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The middle one, each counted by its energy. Moments with another pitch, such as the slide
        // a kick starts with, then don't pull it.
        let half = clear.iter().map(|at| at.1).sum::<f64>() / 2.0;
        let mut sum = 0.0;
        let middle = clear.iter().find(|at| {
            sum += at.1;
            sum >= half
        })?;
        let (mut near, mut pitch) = (0.0, 0.0);
        for (at, energy) in &clear {
            if (at - middle.0).abs() <= NEAR {
                near += energy;
                pitch += energy * at;
            }
        }
        let all: f64 = self.pitches.iter().map(|at| at.0).sum();
        let pitch = pitch / near;
        (near >= MOST * all).then(|| Pitch {
            note: pitch.round() as u8,
            cents: 100.0 * (pitch - pitch.round()),
        })
    }

    /// How many windows lie wholly in the time it's held, if they're enough to say anything.
    fn in_time(&self, start: u64) -> Option<usize> {
        let Windows { window, step, .. } = &self.for_brightness;
        let held = self.ends?.checked_sub(start)? as usize;
        let many = held.checked_sub(window.len())? / step + 1;
        Some(many.min(self.brightnesses.len())).filter(|many| *many >= 3)
    }

    fn falls(&self, start: u64) -> Option<Falls> {
        let Windows { window, step, .. } = &self.for_brightness;
        let held = &self.brightnesses[..self.in_time(start)?];
        let most = held.iter().fold(0f64, |most, at| most.max(at.0));
        let loudest = held.iter().position(|at| at.0 >= most * AS_LOUD)?;
        let third = held.len() * 2 / 3;
        if loudest >= third || most == 0.0 {
            return None;
        }
        let below = |energy: f64| 10.0 * (most / energy.max(most * 1e-12)).log10();
        let mut last: Vec<f64> = held[third..].iter().map(|at| below(at.0)).collect();
        last.sort_by(f64::total_cmp);
        let by = last[last.len() / 2];
        let after = held.iter().enumerate().skip(loudest);
        let mut half = after.filter(|(_, at)| below(at.0) >= by / 2.0);
        let (halfway, _) = half.next()?;
        Some(Falls {
            by,
            halfway: (start as f64 + (halfway * step + window.len() / 2) as f64) / self.rate,
        })
    }

    fn moves(&self, start: u64, long: usize) -> Option<Moves> {
        let Windows { window, step, .. } = &self.for_brightness;
        // A sound that stops dead, or a window that's part silence, spreads over every frequency. So
        // only windows wholly within the sound count, unless it's shorter than one.
        let whole = (long.saturating_sub(window.len()) / step + 1).min(self.brightnesses.len());
        let whole = &self.brightnesses[..whole];
        let loudest = whole.iter().fold(0f64, |most, at| most.max(at.0));
        let counts: Vec<(usize, f64)> = (whole.iter().enumerate())
            .filter(|(_, at)| at.0 > 0.0 && at.0 >= loudest * QUIET)
            .map(|(i, at)| (i, at.1))
            .collect();
        let &(first, hz) = counts.first()?;
        let top = counts.iter().fold(hz, |top, at| top.max(at.1));
        let there = counts.iter().find(|at| at.1 >= top * OPEN);
        let top_at = there.map_or(first, |at| at.0);
        let in_time = self.in_time(start).unwrap_or(0);
        let held = counts.iter().filter(|(i, _)| *i < in_time).count();
        let to = if held >= 3 { held } else { counts.len() };
        let mut last: Vec<f64> = (counts[to * 2 / 3..to].iter()).map(|at| at.1).collect();
        last.sort_by(f64::total_cmp);
        Some(Moves {
            start: hz,
            top,
            top_at: (start as f64 + (top_at * step + window.len() / 2) as f64) / self.rate,
            settled: last[last.len() / 2],
        })
    }
}

/// Cuts a sound into windows that start a quarter of a window apart.
struct Windows {
    window: Vec<[f32; 2]>,
    filled: usize,
    step: usize,
}

impl Windows {
    fn new(length: usize) -> Windows {
        Windows {
            window: vec![[0.0; 2]; length],
            filled: 0,
            step: length / 4,
        }
    }

    fn fill(&mut self, mut piece: &[[f32; 2]], mut full: impl FnMut(&[[f32; 2]])) {
        while !piece.is_empty() {
            let take = piece.len().min(self.window.len() - self.filled);
            self.window[self.filled..self.filled + take].copy_from_slice(&piece[..take]);
            self.filled += take;
            piece = &piece[take..];
            if self.filled == self.window.len() {
                full(&self.window);
                self.window.copy_within(self.step.., 0);
                self.filled -= self.step;
            }
        }
    }
}

/// Finds the pitch of a window by comparing it with itself a little later. A sound with a pitch
/// comes out the same after each period, even when its lowest harmonic is quiet.
struct Repeats {
    rate: f64,
    forward: Arc<dyn Fft<f64>>,
    back: Arc<dyn Fft<f64>>,
    values: Vec<Complex<f64>>,
    scratch: Vec<Complex<f64>>,
    /// The window, with each side's middle at 0.
    level: Vec<[f64; 2]>,
    /// How well the window matches itself that many samples later, from −1 to 1.
    alike: Vec<f64>,
}

impl Repeats {
    fn new(rate: f64, window: usize) -> Repeats {
        // Up to half a window later, with room so that its end doesn't meet its start.
        let length = (window + window / 2).next_power_of_two();
        let mut planner = FftPlanner::new();
        let (forward, back) = (
            planner.plan_fft_forward(length),
            planner.plan_fft_inverse(length),
        );
        let scratch = (forward.get_inplace_scratch_len()).max(back.get_inplace_scratch_len());
        Repeats {
            rate,
            values: vec![Complex::default(); length],
            scratch: vec![Complex::default(); scratch],
            level: vec![[0.0; 2]; window],
            alike: vec![0.0; window / 2],
            forward,
            back,
        }
    }

    /// The window's energy, and its pitch in semitones if it has a clear one.
    fn of(&mut self, window: &[[f32; 2]]) -> (f64, Option<f64>) {
        let long = window.len() as f64;
        let mut middle = [0.0; 2];
        for sample in window {
            middle = [0, 1].map(|side| middle[side] + sample[side] as f64 / long);
        }
        for (level, sample) in self.level.iter_mut().zip(window) {
            *level = [0, 1].map(|side| sample[side] as f64 - middle[side]);
        }
        let energy: f64 = self.level.iter().map(|&s| power(s)).sum();
        if energy == 0.0 {
            return (0.0, None);
        }
        self.compare(energy);
        let pitch = (self.period())
            .filter(|&period| self.is_one_note(period))
            .map(|period| 69.0 + 12.0 * (self.rate / period / 440.0).log2());
        (energy, pitch)
    }

    /// Fills in `alike`.
    fn compare(&mut self, energy: f64) {
        // Through frequencies, which is far quicker than comparing sample by sample.
        let mut sum = vec![0.0; self.values.len()];
        for side in 0..2 {
            self.values.fill(Complex::default());
            for (value, level) in self.values.iter_mut().zip(&self.level) {
                value.re = level[side];
            }
            (self.forward).process_with_scratch(&mut self.values, &mut self.scratch);
            for (sum, value) in sum.iter_mut().zip(&self.values) {
                *sum += value.norm_sqr();
            }
        }
        for (value, sum) in self.values.iter_mut().zip(&sum) {
            *value = Complex::new(*sum, 0.0);
        }
        (self.back).process_with_scratch(&mut self.values, &mut self.scratch);

        // Against the energy of just the two stretches that were compared, so that a sound that dies
        // away matches itself as well as one that doesn't.
        let length = self.values.len() as f64;
        let mut both = 2.0 * energy;
        for (later, alike) in self.alike.iter_mut().enumerate() {
            if later > 0 {
                both -= power(self.level[later - 1]) + power(self.level[self.level.len() - later]);
            }
            let same = 2.0 * self.values[later].re / length;
            *alike = if both > energy * 1e-9 {
                same / both
            } else {
                0.0
            };
        }
    }

    /// After how many samples it repeats, if it clearly does and it's in the range looked for.
    fn period(&self) -> Option<f64> {
        // The top of each stretch above 0, leaving out the first: any sound is like itself at once.
        let mut tops: Vec<(f64, f64)> = Vec::new();
        let mut at = self.alike.iter().position(|&alike| alike < 0.0)?;
        while let Some(up) = self.alike[at..].iter().position(|&alike| alike > 0.0) {
            let from = at + up;
            let long = self.alike[from..].iter().position(|&alike| alike <= 0.0);
            let to = long.map_or(self.alike.len(), |long| from + long);
            tops.extend(self.top(from, to));
            at = to;
        }
        let best = tops.iter().fold(0f64, |best, top| best.max(top.1));
        let &(first, alike) = tops.iter().find(|top| top.1 >= NEARLY * best)?;
        let shortest = self.rate / HIGHEST.min(self.rate / 8.0);
        if alike < CLEAR || !(shortest..=self.rate / LOWEST).contains(&first) {
            return None;
        }
        // The same again after more and more periods: each says more exactly how long one is.
        let mut period = first;
        for times in 2.. {
            let near = times as f64 * period;
            let (from, to) = (
                (near - first / 4.0) as usize,
                (near + first / 4.0) as usize + 1,
            );
            if to >= self.alike.len() {
                break;
            }
            match self.top(from, to) {
                Some((at, alike)) if alike >= CLEAR => period = at / times as f64,
                _ => break,
            }
        }
        Some(period)
    }

    /// The highest point in a stretch of `alike`, between samples too: where, and how high. None if
    /// that's at an end of the stretch, and so not a top.
    fn top(&self, from: usize, to: usize) -> Option<(f64, f64)> {
        let alike = |i: usize| self.alike[i];
        let at = (from..to).max_by(|&a, &b| alike(a).total_cmp(&alike(b)))?;
        if at == 0 || at + 1 >= self.alike.len() {
            return None;
        }
        let (before, top, after) = (alike(at - 1), alike(at), alike(at + 1));
        let bend = before - 2.0 * top + after;
        if before > top || after > top || bend >= 0.0 {
            return None;
        }
        let aside = 0.5 * (before - after) / bend;
        Some((at as f64 + aside, top - 0.25 * (before - after) * aside))
    }

    /// Two notes at once can repeat together: a C and the G above it do so at the C an octave down,
    /// which nobody is playing. What gives them away is harmonics that are missing.
    fn is_one_note(&self, period: f64) -> bool {
        // A whole number of periods, so that no harmonic is counted as another.
        let long = (self.level.len() as f64 / period).floor() * period;
        let fade = |i: usize| 0.5 - 0.5 * (TAU * i as f64 / long).cos();
        let faded =
            || (self.level[..long as usize].iter().enumerate()).map(|(i, s)| (i, fade(i), s));
        let whole: f64 = faded().map(|(_, fade, &s)| fade * fade * power(s)).sum();
        let share = |harmonic: usize| {
            let mut sum = [Complex::<f64>::default(); 2];
            for (i, fade, sample) in faded() {
                let turn = Complex::from_polar(fade, TAU * harmonic as f64 * i as f64 / period);
                sum = [0, 1].map(|side| sum[side] + turn * sample[side]);
            }
            // A sound that's only this harmonic gives 1.
            (sum[0].norm_sqr() + sum[1].norm_sqr()) * 3.0 / (long * whole)
        };
        let there = |harmonic| share(harmonic) >= FAINT;
        match share(1) {
            PLAIN.. => true,
            FAINT.. => (2..=5).any(there) || self.is_one_that_wavers(period),
            _ => (2..=5).all(there) || self.is_one_that_wavers(period),
        }
    }

    /// A plain tone with a vibrato: one tone from moment to moment, though its pitch moves a little.
    /// Two that are close together also look like one for a moment, but they swell and fade.
    fn is_one_that_wavers(&self, period: f64) -> bool {
        let stretches = self.level.chunks_exact((FEW * period).round() as usize);
        if stretches.len() < STRETCHES {
            return false;
        }
        let (mut at_pitch, mut whole) = (0.0, 0.0);
        let mut energies = Vec::with_capacity(stretches.len());
        for stretch in stretches {
            let mut sum = [Complex::<f64>::default(); 2];
            for (i, sample) in stretch.iter().enumerate() {
                let turn = Complex::from_polar(1.0, TAU * i as f64 / period);
                sum = [0, 1].map(|side| sum[side] + turn * sample[side]);
            }
            let energy: f64 = stretch.iter().map(|&s| power(s)).sum();
            at_pitch += (sum[0].norm_sqr() + sum[1].norm_sqr()) * 2.0 / stretch.len() as f64;
            whole += energy;
            energies.push(energy);
        }
        at_pitch >= WAVERING * whole && !fades_and_swells(&energies)
    }
}

/// Whether one of these is less than half of one before it, and also of one after it.
fn fades_and_swells(energies: &[f64]) -> bool {
    let (mut most, mut least_since) = (0f64, f64::INFINITY);
    energies.iter().any(|&energy| {
        // The least that has been less than half of one before it.
        if energy < most / 2.0 {
            least_since = least_since.min(energy);
        }
        most = most.max(energy);
        least_since < energy / 2.0
    })
}

/// The two sides added up.
fn power(sample: [f64; 2]) -> f64 {
    sample[0] * sample[0] + sample[1] * sample[1]
}

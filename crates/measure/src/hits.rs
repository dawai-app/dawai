//! Where each hit in a sound begins, so that it can be cut up there.
//!
//! First a rough look finds the moments when many frequencies get louder at once. Then a close look
//! at the samples around each finds where it begins, or that nothing does. What's only the next wave
//! of a low, buzzing sound is left out again: see `waves`. Low notes that touch are found by their
//! waves: see `turns`.

mod lows;
mod turns;
mod waves;

use crate::{SILENT, UnusableRate, spectrum::Spectrum, usable};
use std::{f64::consts::TAU, ops::Range};

/// How clear a hit has to be, to start with. See [`hits`].
pub const CLEAR: f64 = 0.25;

/// Hits closer than this are one: a clap's three bursts, or a kick and a hat together.
const APART_MS: u64 = 30;

/// How long before its hit each cut is. Notes fade in over 1 ms, so a hit has to begin at least
/// that long after its cut to keep its edge. The rest is for one that's found slightly late.
const CUT_BEFORE_MS: u64 = 2;

/// Below this against the loudest, nothing counts: −60 dB.
const FLOOR: f64 = 1e-6;

/// One hit in a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    /// The frame where it begins, from 0.
    pub frame: usize,
    /// How much sound it adds to what was there already, in dB against the hit that adds the most.
    /// That one has 0, and the others less.
    pub strength: f64,
}

/// Every hit in a whole sound, in order. Empty when there are none.
///
/// `rate` is samples a second, from 8,000 to 384,000. `clear` is how clear a hit has to be: how
/// many dB louder 20 ms of sound are than the loudest of the 40 ms before, on average over the whole
/// range from low to high. In each part of the range the first 1.5 dB don't count, and no more than
/// 12 do. Start with [`CLEAR`]. Lower finds more quiet hits, and more that aren't there.
///
/// What to expect:
/// - **Drums** are found within about a millisecond. A quiet one right after a loud one that still
///   rings can be missed: 6 to 11 of 64 in full mixes at 170 bpm, all of them the quieter hats.
///   Asking for less to find them would bring hits that aren't there.
/// - **Two hits closer than 30 ms** are one. It's nearly always at the first, but can be at the louder
///   second: a kick is found, and the quiet hat just before it may not be.
/// - **Low notes** start slowly, and can be up to 25 ms off. Under a kick, five of ten bass notes were
///   7 to 16 ms late and two 12 ms early.
/// - **An echo** is a hit like any other when it's clear enough: nothing here knows it's an echo.
/// - **A sound that swells in** has no hit, and one that's held has one, where it begins.
/// - **Very low, buzzing sounds** can break both rules, because each of their waves is a small hit. Of
///   made-up bare saws, held or swelling in, about a fifth still gave false hits at 41 Hz, and one in
///   80 from 55 Hz up.
/// - **Low notes that follow each other with no gap** are found by their wave, from 30 to 180 Hz and
///   where only one note plays at a time. Of made-up bass lines, 92 in 100 were within 15 ms and 74
///   within 5, with 2 false hits in 1,000 notes. The same note played again isn't heard as new if its
///   wave happens to go on: 7 to 9 in 10 were found. Under drums and in chords, most aren't.
///   `clear` doesn't count for these, since nothing gets louder, and in the last 70 ms there's too
///   little left to tell. A glide has no hit, but 2 in 100 very fast ones did. Above 180 Hz nothing is
///   looked for, so a high line needs a gap or something louder at each note.
///   Touching notes less than 60 ms apart count as one, and one that begins within 60 ms of another
///   hit, such as a drum, isn't found.
/// - **A low note with strong vibrato**, a semitone up and down, can have hits that aren't there: about
///   one in five of made-up ones did, nearly all of them two saws or a bare one below 110 Hz.
/// - **The very start** is a hit when the sound rises from quiet there, or falls away after it, as a
///   drum does. If it just goes on, it was cut from the middle of something, and there's none.
/// - A hit in the last few milliseconds isn't found.
///
/// Turning the sound up or down, or swapping its sides, changes nothing. But one that never gets
/// above −60 dB counts as silent, and has none. A value that's infinite or not a number counts as 0.
///
/// ```
/// use measure::{CLEAR, cuts, hits};
///
/// // A second of silence, with a short burst after a quarter and after a half.
/// let mut sound = vec![[0.0f32; 2]; 48_000];
/// for start in [12_000, 24_000] {
///     for i in 0..2_400 {
///         let level = 0.5 * (-(i as f32) / 400.0).exp();
///         sound[start + i] = [level * (i as f32 * 0.9).cos(); 2];
///     }
/// }
/// let found = hits(48_000, &sound, CLEAR)?;
/// assert_eq!(found.len(), 2);
/// assert!(found[0].frame.abs_diff(12_000) < 48);
/// assert!(cuts(48_000, &found)[1] < 24_000);
/// # Ok::<(), measure::UnusableRate>(())
/// ```
pub fn hits(rate: u32, sound: &[[f32; 2]], clear: f64) -> Result<Vec<Hit>, UnusableRate> {
    if !(8_000..=384_000).contains(&rate) {
        return Err(UnusableRate(rate));
    }
    let values = sound.iter().flatten();
    let loudest = values.fold(0.0f32, |most, &v| most.max(usable(v).abs()));
    if loudest <= SILENT {
        return Ok(Vec::new());
    }
    let windows = Windows::new(rate, sound);
    let mut begins: Vec<Begin> = Vec::new();
    let jumps = windows.jumps();
    let tops: Vec<usize> = tops(&jumps, clear).collect();
    for &top in &tops {
        // The hit is somewhere in the window, or a little before it if it's a low one.
        let end = (top + 1) * PIECES_IN_STEP;
        let near = frame_of(end.saturating_sub(60), rate)..frame_of(end + 2, rate);
        let found = begins_near(rate, sound, near, loudest);
        begins.extend(
            found.filter(|begin| !waves::is_a_wave(rate, sound, begin, jumps[top], loudest)),
        );
    }
    begins.sort_by_key(|begin| begin.frame);
    begins
        .dedup_by(|next, kept| ((next.frame - kept.frame) as u64) * 1_000 < APART_MS * rate as u64);
    let mut kept = windows.without_swells(sound, begins);
    // A kick can hide behind the hat just before it, or under a chord: its highs hardly show there.
    let close = APART_MS as usize * rate as usize / 1_000;
    for top in tops {
        let near = windows.loudest_after(top, rate);
        let found = begins_from(rate, sound, near, loudest, &[LOW_HZ]);
        let new = found.filter(|begin| windows.arrives(begin.frame));
        let alone = |begin: &Begin| kept.iter().all(|k| k.frame.abs_diff(begin.frame) >= close);
        kept.extend(new.filter(alone));
    }
    let kept: Vec<usize> = kept.iter().map(|begin| begin.frame).collect();
    // In a line of low notes that touch, nothing gets louder. Another hit nearby has the better place.
    let turns = turns::turns(rate, sound, loudest).into_iter();
    let apart = (turns::APART * rate as f64 / 1_000.0) as usize;
    let alone = |frame: &usize| kept.iter().all(|k| k.abs_diff(*frame) >= apart);
    let turns: Vec<usize> = turns.filter(alone).collect();
    let mut kept: Vec<(usize, f64)> = (kept.iter())
        .map(|&frame| (frame, windows.added(frame)))
        .collect();
    // The old note has ended, so all of the new one is new.
    kept.extend(
        turns
            .iter()
            .map(|&frame| (frame, windows.lows_after(frame))),
    );
    kept.sort_unstable_by_key(|hit| hit.0);

    let most = kept.iter().map(|hit| hit.1).fold(0.0, f64::max);
    let strength = |added: f64| 10.0 * (added / most).max(1e-12).log10();
    let found = kept.iter().map(|&(frame, added)| Hit {
        frame,
        strength: if most > 0.0 { strength(added) } else { 0.0 },
    });
    Ok(found.collect())
}

/// Where to cut a sound so that each slice begins with a hit: one place for each, 2 ms before it.
/// `hits` are in order, as [`hits`] gives them, and `rate` is the same.
///
/// A cut is never before the start, and always after the hit in front of it.
pub fn cuts(rate: u32, hits: &[Hit]) -> Vec<usize> {
    let before = ((CUT_BEFORE_MS * rate as u64 + 500) / 1_000) as usize;
    let mut least = 0;
    hits.iter()
        .map(|hit| {
            let cut = hit.frame.saturating_sub(before).max(least);
            least = hit.frame + 1;
            cut
        })
        .collect()
}

// The close look, in pieces of half a millisecond.

const PIECES_IN_SECOND: u64 = 2_000;
/// What comes after a place: 2 ms. It's compared with the 8 ms before it.
const AFTER: usize = 4;
const BEFORE: usize = 16;
/// How far back a hit has to stand out: 22 ms, more than one wave of the lowest notes.
const BACK: usize = 44;
/// How many dB louder the 2 ms from a hit are than the 8 ms before it. Steady noise gets to 2, and what
/// only sometimes seemed a hit in a real song to 4. Its drums give 11 or more.
const LEAST_RISE: f64 = 5.0;
/// The part of the steepest rise that's enough for an earlier one to be taken instead.
const NEARLY: f64 = 0.7;
/// Looks at the sound from here up, in Hz, and again from the second up: a hat over a bass shows
/// only in its highs. Whichever rises more counts. Lows are left out because each of their waves
/// goes up and down.
const FROM_HZ: [f64; 2] = [800.0, 5_000.0];
/// Only for a sound that's suddenly much louder though no hit was found there: a kick's lows count too.
const LOW_HZ: f64 = 100.0;

/// The first frame of a piece.
fn frame_of(piece: usize, rate: u32) -> usize {
    (piece as u64 * rate as u64 / PIECES_IN_SECOND) as usize
}

/// The first piece that doesn't start before a frame.
fn piece_from(frame: usize, rate: u32) -> usize {
    (frame as u64 * PIECES_IN_SECOND).div_ceil(rate as u64) as usize
}

/// Where a sound begins, and how clearly.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Begin {
    pub(crate) frame: usize,
    /// How many dB louder its first 2 ms are than any 2 ms of the 22 ms before it.
    stands_out: f64,
    /// The look that found it: from this many Hz up.
    hz: f64,
}

/// Where the sound begins among the frames `near`, or None when nothing rises there. What's before
/// them is looked at too, so a note that's already sounding isn't taken for one that begins.
/// `loudest` is the highest value in the whole sound that this is a part of.
///
/// It reads about 30 ms before `near` and 2 ms after, and no more unless that's at the very start.
pub(crate) fn begins_near(
    rate: u32,
    sound: &[[f32; 2]],
    near: Range<usize>,
    loudest: f32,
) -> Option<Begin> {
    begins_from(rate, sound, near, loudest, &FROM_HZ)
}

/// The same, looking only from these frequencies up.
fn begins_from(
    rate: u32,
    sound: &[[f32; 2]],
    near: Range<usize>,
    loudest: f32,
    looks: &[f64],
) -> Option<Begin> {
    let near = piece_from(near.start, rate)..piece_from(near.end, rate);
    // Some more than is compared, so the filters have settled.
    let first = near.start.saturating_sub(BACK + 16);
    // At the very start there's nothing before to compare with, only what it settles to.
    let early = near.start < BACK;
    let settles = 100..200;
    let last = near.end + AFTER;
    let last = if early { last.max(settles.end) } else { last };
    let floor = (loudest as f64).powi(2) * FLOOR;
    let goes_on = early && already_sounding(rate, sound);

    let mut best: Option<(f64, Begin)> = None;
    for &hz in looks {
        let energy = pieces(rate, sound, first..last, hz);
        let settled = if goes_on {
            // A shorter sound is taken for what its last quarter is.
            let from = settles.start.min(energy.len() * 3 / 4);
            let later = &energy[from..energy.len().min(settles.end)];
            mean(later.iter().copied())
        } else {
            0.0
        };
        // Counted from the first frame of the sound, so it can be before it.
        let at = |piece: isize| {
            let inside = piece - first as isize;
            let known = usize::try_from(inside).ok().and_then(|i| energy.get(i));
            floor
                + known
                    .copied()
                    .unwrap_or(if piece < 0 { settled } else { 0.0 })
        };
        let after = |piece: isize| mean((0..AFTER as isize).map(|i| at(piece + i)));
        let before = |piece: isize| mean((1..=BEFORE as isize).map(|i| at(piece - i)));

        let rise = |piece: isize| db(after(piece) / before(piece));
        let rises: Vec<f64> = near.clone().map(|piece| rise(piece as isize)).collect();
        let most = rises.iter().copied().fold(0.0, f64::max);
        if most < LEAST_RISE {
            continue;
        }
        // The top of the first rise that's nearly the steepest: each wave of a low note is one.
        let nearly = rises.iter().take_while(|&&rise| rise < NEARLY * most);
        let mut top = nearly.count();
        while rises.get(top + 1).is_some_and(|&next| next > rises[top]) {
            top += 1;
        }
        let steepest = (near.start + top) as isize;
        // It begins where the sound has first gone some of the way up.
        let (low, high) = (before(steepest), after(steepest));
        let begins = (steepest - AFTER as isize).max(0)..steepest;
        let mut begins = begins.skip_while(|&piece| at(piece) < low + 0.15 * (high - low));
        let piece = begins.next().unwrap_or(steepest);
        let recent = (6..=BACK as isize).map(|i| after(steepest - i));
        let begin = Begin {
            frame: frame_of(piece as usize, rate),
            stands_out: db(high / recent.fold(0.0, f64::max)),
            hz,
        };
        // The one that rises more, or the earlier one if it's nearly as much: a kick before its hat.
        let better = best.as_ref().is_none_or(|(other, was)| {
            let earlier = begin.frame < was.frame;
            most * if earlier { 1.0 } else { NEARLY } > other * if earlier { NEARLY } else { 1.0 }
        });
        if better {
            best = Some((most, begin));
        }
    }
    best.map(|(_, begin)| begin)
}

/// The energy in each of these pieces, both sides added up, with what's below `hz` taken down.
/// Pieces after the sound's end are left out.
fn pieces(rate: u32, sound: &[[f32; 2]], which: Range<usize>, hz: f64) -> Vec<f64> {
    let follow = 1.0 - (-TAU * hz / rate as f64).exp();
    let start = frame_of(which.start, rate).min(sound.len());
    let mut slow = sound.get(start).map_or([0.0; 2], |s| s.map(value));
    let mut slower = [0.0; 2];
    let mut energy = Vec::with_capacity(which.len());
    for piece in which {
        let frames = frame_of(piece, rate)..frame_of(piece + 1, rate).min(sound.len());
        if frames.is_empty() {
            break;
        }
        let long = frames.len() as f64;
        let mut sum = 0.0;
        for sample in &sound[frames] {
            let mut sides = [0.0; 2];
            for side in 0..2 {
                let value = value(sample[side]);
                slow[side] += follow * (value - slow[side]);
                let high = value - slow[side];
                slower[side] += follow * (high - slower[side]);
                sides[side] = (high - slower[side]).powi(2);
            }
            sum += sides[0] + sides[1];
        }
        energy.push(sum / long);
    }
    energy
}

/// Whether it's cut from the middle of something, as far as its first moments tell: its first 2 ms
/// are about as loud as its first 20.
fn already_sounding(rate: u32, sound: &[[f32; 2]]) -> bool {
    let energy = |pieces: usize| {
        let part = &sound[..frame_of(pieces, rate).min(sound.len())];
        mean(part.iter().flatten().map(|&v| value(v).powi(2)))
    };
    energy(4) > 0.08 * energy(40)
}

fn value(sample: f32) -> f64 {
    usable(sample) as f64
}

fn db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (mut sum, mut count) = (0.0, 0);
    for value in values {
        sum += value;
        count += 1;
    }
    sum / f64::max(count as f64, 1.0)
}

// The rough look, through windows of 20 ms that end every 5 ms.

const PIECES_IN_STEP: usize = 10;
/// How far back a window is compared: 40 ms, since the lowest notes come and go within less.
const WINDOWS_BACK: usize = 8;
/// How far ahead: 70 ms.
const WINDOWS_AHEAD: usize = 14;
/// A band that's this far below what it gets to within 70 ms counts as silent: −12 dB. So a sound
/// that swells in doesn't seem to jump each time a little more of it can be heard.
const SOON: f64 = 0.06;
/// How many dB a band has to rise before it counts, and the most that one band can count for.
const COUNTS_FROM: f64 = 1.5;
const COUNTS_TO: f64 = 12.0;
/// How many times as much energy a sound that arrives has as what was there before it, 8 dB, and how
/// much more it may still grow, 2 dB. What swells in goes on growing.
const ARRIVES: f64 = 6.3;
const GROWS: f64 = 1.6;
/// The first bands, from 50 up to 450 Hz.
const LOW_BANDS: usize = 4;
/// A hit is the highest of the windows this near on both sides: 25 ms.
const WINDOWS_NEAR: usize = 5;

/// The energy in each band, for one window after another.
struct Windows {
    rate: u32,
    energy: Vec<Vec<f64>>,
    /// What each window has in all bands.
    all: Vec<f64>,
    /// What to take each band for before the sound starts.
    earlier: Vec<f64>,
}

impl Windows {
    /// Only windows that end within the sound: where a recording stops dead isn't a hit.
    fn new(rate: u32, sound: &[[f32; 2]]) -> Windows {
        // An even number, 50 Hz from one item of the spectrum to the next at any rate.
        let length = 2 * (rate as usize).div_ceil(100);
        let bands = bands(length);
        let mut spectrum = Spectrum::new(length, length);
        let mut window = vec![[0.0f32; 2]; length];
        let mut energy: Vec<Vec<f64>> = Vec::new();
        loop {
            let end = frame_of((energy.len() + 1) * PIECES_IN_STEP, rate);
            if end > sound.len() {
                break;
            }
            let start = end.saturating_sub(length);
            let silence = length - (end - start);
            window[..silence].fill([0.0; 2]);
            for (value, sample) in window[silence..].iter_mut().zip(&sound[start..end]) {
                *value = sample.map(usable);
            }
            let found = spectrum.of(&window);
            let band = |band: &Range<usize>| found[band.clone()].iter().sum();
            energy.push(bands.iter().map(band).collect());
        }
        let mut earlier = vec![0.0; bands.len()];
        if !energy.is_empty() && already_sounding(rate, sound) {
            // From 65 ms on, or the last one of a shorter sound.
            let settled = &energy[12.min(energy.len() - 1)..energy.len().min(20)];
            for (band, earlier) in earlier.iter_mut().enumerate() {
                *earlier = mean(settled.iter().map(|window| window[band]));
            }
        }
        Windows {
            rate,
            all: energy.iter().map(|window| window.iter().sum()).collect(),
            energy,
            earlier,
        }
    }

    /// Below this there's nothing to hear, next to the loudest window.
    fn floor(&self) -> f64 {
        self.all.iter().copied().fold(0.0, f64::max) * FLOOR
    }

    /// The most one band had in the 40 ms up to a window, not counting that one.
    fn before(&self, window: usize, band: usize) -> f64 {
        let known = &self.energy[window.saturating_sub(WINDOWS_BACK)..window];
        let known = known.iter().map(|window| window[band]);
        let earlier = if window < WINDOWS_BACK {
            self.earlier[band]
        } else {
            0.0
        };
        known.fold(earlier, f64::max)
    }

    /// How many dB each window is above the 40 ms before it, on average over the bands.
    fn jumps(&self) -> Vec<f64> {
        let floor = self.floor();
        let bands = self.earlier.len();
        let jump = |at: usize| {
            let ahead = &self.energy[at..self.energy.len().min(at + WINDOWS_AHEAD + 1)];
            let rises = (0..bands).map(|band| {
                let soon = ahead.iter().map(|window| window[band]).fold(0.0, f64::max);
                let quiet = floor + SOON * soon;
                let rise = db((self.energy[at][band] + quiet) / (self.before(at, band) + quiet));
                (rise - COUNTS_FROM).clamp(0.0, COUNTS_TO)
            });
            rises.sum::<f64>() / bands as f64
        };
        // With nothing at all, there's no floor to compare with.
        let any = floor > 0.0;
        (0..self.energy.len())
            .map(|at| if any { jump(at) } else { 0.0 })
            .collect()
    }

    /// Leaves out what only seems to be a hit because a sound swells in: the sound goes on growing
    /// by more than the hit stood out. A hit is always kept if it was louder shortly before.
    fn without_swells(&self, sound: &[[f32; 2]], begins: Vec<Begin>) -> Vec<Begin> {
        let mut kept: Vec<Begin> = Vec::new();
        // From the end, because a hit stops the look ahead of the one before it, and a false one
        // mustn't.
        for begin in begins.into_iter().rev() {
            // The window with the hit's first 20 ms.
            let first = (self.nearest(begin.frame) + 3).min(self.all.len() - 1);
            let next = kept.last().map_or(self.all.len(), |next| {
                self.rate_steps(next.frame).saturating_sub(1)
            });
            let until = next.min(first + 16).min(self.all.len() - 1);
            let later = self.all.get(first..=until).unwrap_or(&[]);
            let most = later.iter().copied().fold(self.all[first], f64::max);
            let recent = &self.all[first.saturating_sub(24)..(first + 1).saturating_sub(7)];
            let louder_before = recent.iter().any(|&all| all > self.all[first]);
            let grows = || {
                let next = kept.last().map(|next| next.frame);
                begin.stands_out < db(most / self.all[first])
                    || waves::still_grows(self.rate, sound, &begin, next)
            };
            if louder_before || !grows() {
                kept.push(begin);
            }
        }
        kept.reverse();
        kept
    }

    /// The frames in which the loudest sound of the 30 ms from a window on may begin.
    fn loudest_after(&self, window: usize, rate: u32) -> Range<usize> {
        let ahead = &self.all[window..self.all.len().min(window + 7)];
        let most = ahead.iter().copied().fold(0.0, f64::max);
        // Its first window with half of that has 10 ms of it or more.
        let half = ahead.iter().take_while(|&&all| all < 0.5 * most).count();
        let end = (window + half + 1) * PIECES_IN_STEP;
        frame_of(end.saturating_sub(40), rate)..frame_of(end, rate)
    }

    /// Whether it's suddenly much louder from here on than in the 40 ms before, and hardly grows after.
    fn arrives(&self, frame: usize) -> bool {
        // The first window that has nothing from before it, and those that end by then.
        let first = (self.nearest(frame) + 4).min(self.all.len() - 1);
        let most = |windows: &[f64]| windows.iter().copied().fold(self.floor(), f64::max);
        let before = most(&self.all[first.saturating_sub(12)..first.saturating_sub(4)]);
        let after = most(&self.all[first..self.all.len().min(first + 17)]);
        self.all[first] > ARRIVES * before && after < GROWS * self.all[first]
    }

    /// How much energy a hit adds: what each band has more in the 25 ms after it than before it.
    fn added(&self, frame: usize) -> f64 {
        let first = self.rate_steps(frame).min(self.energy.len());
        let after = &self.energy[first..self.energy.len().min(first + 5)];
        let more = (0..self.earlier.len()).map(|band| {
            let most = after.iter().map(|window| window[band]).fold(0.0, f64::max);
            (most - self.before(first, band)).max(0.0)
        });
        more.sum()
    }

    /// How much energy there is in the lows in the 25 ms after a frame.
    fn lows_after(&self, frame: usize) -> f64 {
        let first = self.rate_steps(frame).min(self.energy.len());
        let after = &self.energy[first..self.energy.len().min(first + 5)];
        let lows = |window: &Vec<f64>| window[..LOW_BANDS].iter().sum::<f64>();
        after.iter().map(lows).fold(0.0, f64::max)
    }

    /// The first window that ends after a frame.
    fn rate_steps(&self, frame: usize) -> usize {
        (frame as u64 * 200 / self.rate as u64) as usize
    }

    /// The same, to the nearest step.
    fn nearest(&self, frame: usize) -> usize {
        ((frame as u64 * 400 / self.rate as u64) as usize).div_ceil(2)
    }
}

/// Which items of a spectrum are in each band. They're a third of an octave wide, or 100 Hz where
/// that's more, from 50 Hz to 18.5 kHz or half the sample rate.
fn bands(length: usize) -> Vec<Range<usize>> {
    let mut bands = Vec::new();
    let mut from = 1usize;
    loop {
        let to = (from + 2).max((from as f64 * 2f64.powf(1.0 / 3.0)).round() as usize);
        if to > (length / 2).min(400) {
            return bands;
        }
        bands.push(from..to);
        from = to;
    }
}

/// The windows that stand out from those around them, and are clear enough.
fn tops(jumps: &[f64], clear: f64) -> impl Iterator<Item = usize> {
    (0..jumps.len()).filter(move |&at| {
        let jump = jumps[at];
        let before = &jumps[at.saturating_sub(WINDOWS_NEAR)..at];
        let after = &jumps[at + 1..jumps.len().min(at + 1 + WINDOWS_NEAR)];
        jump > 0.0
            && jump >= clear
            && before.iter().all(|&other| other < jump)
            && after.iter().all(|&other| other <= jump)
    })
}

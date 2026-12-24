//! Where one low note takes over from another with nothing getting louder, as in a bass line whose notes touch.
//!
//! While a note is held, its lows are the same again one wave later. Where that stops, and another wave goes on from
//! there, a new note begins. Chords, drums and noise never repeat like that, so nothing is said there.

use super::{mean, value};
use std::{f64::consts::TAU, ops::Range};

/// The lows that are compared, up to here in Hz, at about so many samples a second.
const LOWS_HZ: f64 = 400.0;
const LOWS_RATE: f64 = 3_000.0;
/// So many ms later than the sound itself they are, after that filter.
const LATE: f64 = 0.8;
/// How long one wave can be, in ms: 30 to 180 Hz. A higher note is found by two or more of its waves.
const WAVE: Range<f64> = 5.5..33.0;
/// So many ms are compared with those one wave earlier.
const PART: f64 = 35.0;
/// From one look to the next, in ms.
const HOP: f64 = 5.0;
/// How alike two waves are at least that follow each other in a held note: 1 is the same.
const REPEATS: f64 = 0.9;
/// A longer wave has to match this much better: two waves of a note match as well as one.
const LONGER: f64 = 0.04;
/// Below this in the next 10 ms, the wave has stopped.
const STOPS: f64 = 0.7;
const SOON: f64 = 10.0;
/// A held note's wave stays within so many semitones, for so many looks before a change and after it. It's what tells a new
/// note from a glide.
const STEADY: f64 = 0.25;
const LOOKS: usize = 3;
/// After those 10 ms the new wave has begun within so many ms.
const WITHIN: f64 = 40.0;
/// So many semitones apart it's another note.
const ANOTHER: f64 = 0.7;
/// The same note goes on if the wave before still fits this well, so many waves later. Below that, it was played again.
const SAME: f64 = 0.8;
/// Under this part of the loudest there's nothing to follow: −40 dB.
const FAINT: f64 = 0.01;
/// How much of the energy is new, once the wave before is taken away, where the new note begins. It's also so many
/// times what was left before.
const NEW: f64 = 0.03;
const GROWS: f64 = 4.0;
/// Between two notes with a gap, it's quieter than this part of both.
const GAP: f64 = 0.02;
/// And the new one begins where it's this loud again.
const AGAIN: f64 = 0.05;
/// Two changes closer than this, in ms, are one.
const APART: f64 = 60.0;

/// The frames where another note begins, in order. `loudest` is the highest value in the whole sound.
pub(super) fn turns(rate: u32, sound: &[[f32; 2]], loudest: f32) -> Vec<usize> {
    let lows = Lows::new(rate, sound);
    let looks = lows.looks(loudest);
    let mut found: Vec<usize> = Vec::new();
    for at in LOOKS..looks.len() {
        let Some(begins) = lows.turns_at(&looks, at) else {
            continue;
        };
        let late = (LATE * rate as f64 / 1_000.0).round() as usize;
        let frame = (begins * lows.step).saturating_sub(late);
        let apart = (APART * rate as f64 / 1_000.0) as usize;
        if found.last().is_none_or(|last| frame >= last + apart) {
            found.push(frame);
        }
    }
    found
}

/// How long one wave is: in whole samples, and more exactly.
#[derive(Clone, Copy)]
struct Wave {
    whole: usize,
    exact: f64,
}

impl Wave {
    fn semitones_from(self, other: Wave) -> f64 {
        (12.0 * (self.exact / other.exact).log2()).abs()
    }
}

/// The last sample of a part, not included, and its wave, if it repeats.
type Look = (usize, Option<Wave>);

struct Lows {
    /// Both sides, one value for every `step` frames.
    values: Vec<[f64; 2]>,
    /// The energy of all before each.
    energy: Vec<f64>,
    step: usize,
    rate: f64,
}

impl Lows {
    fn new(rate: u32, sound: &[[f32; 2]]) -> Lows {
        let step = ((rate as f64 / LOWS_RATE).round() as usize).max(1);
        let follow = 1.0 - (-TAU * LOWS_HZ * step as f64 / rate as f64).exp();
        let (mut slow, mut slower) = ([0.0; 2], [0.0; 2]);
        let values = sound.chunks_exact(step).map(|frames| {
            for side in 0..2 {
                let now = mean(frames.iter().map(|frame| value(frame[side])));
                slow[side] += follow * (now - slow[side]);
                slower[side] += follow * (slow[side] - slower[side]);
            }
            slower
        });
        let values: Vec<[f64; 2]> = values.collect();
        let mut sum = 0.0;
        let energy = values.iter().map(|value| {
            sum += value[0] * value[0] + value[1] * value[1];
            sum
        });
        Lows {
            energy: std::iter::once(0.0).chain(energy).collect(),
            values,
            step,
            rate: rate as f64 / step as f64,
        }
    }

    fn ms(&self, ms: f64) -> usize {
        (ms * self.rate / 1_000.0).round() as usize
    }

    /// The energy of a part. Never less than 0, which rounding could give.
    fn of(&self, part: Range<usize>) -> f64 {
        (self.energy[part.end] - self.energy[part.start]).max(0.0)
    }

    /// How well a part matches the one so many samples earlier, from −1 to 1. Each side with itself, so sides that are
    /// opposite don't cancel. 0 if one of them isn't there.
    fn alike(&self, part: Range<usize>, earlier: usize) -> f64 {
        if part.start < earlier || part.end > self.values.len() {
            return 0.0;
        }
        let before = part.start - earlier..part.end - earlier;
        let sizes = self.of(part.clone()) * self.of(before.clone());
        if sizes <= 1e-16 * (part.len() as f64).powi(2) {
            return 0.0;
        }
        let pairs = self.values[part].iter().zip(&self.values[before]);
        let both: f64 = pairs.map(|(a, b)| a[0] * b[0] + a[1] * b[1]).sum();
        both / sizes.sqrt()
    }

    /// The shortest wave that matches nearly as well as the best. None if nothing repeats.
    fn wave(&self, part: Range<usize>) -> Option<Wave> {
        let at = |ms: f64| ms * self.rate / 1_000.0;
        let first = at(WAVE.start) as usize;
        let last = at(WAVE.end).ceil() as usize;
        let alike = (first - 1..=last + 1).map(|wave| self.alike(part.clone(), wave));
        let alike: Vec<f64> = alike.collect();
        let best = alike.iter().copied().fold(0.0, f64::max);
        if best < REPEATS {
            return None;
        }
        let top = |of: &&[f64]| of[1] >= best - LONGER && of[1] >= of[0] && of[1] >= of[2];
        let (at, top) = alike.windows(3).enumerate().find(|(_, three)| top(three))?;
        let bend = top[0] - 2.0 * top[1] + top[2];
        let aside = if bend < 0.0 {
            0.5 * (top[0] - top[2]) / bend
        } else {
            0.0
        };
        let whole = first + at;
        Some(Wave {
            whole,
            exact: whole as f64 + aside,
        })
    }

    /// How it repeats, look by look.
    fn looks(&self, loudest: f32) -> Vec<Look> {
        let part = self.ms(PART);
        let first = part + self.ms(WAVE.end) + 2;
        let faint = loudest as f64 * FAINT;
        let looks = (first..self.values.len()).step_by(self.ms(HOP).max(1));
        let looks = looks.map(|end| {
            let part = end - part..end;
            let mut values = self.values[part.clone()].iter().flatten();
            let is_heard = values.any(|value| value.abs() > faint);
            (end, is_heard.then(|| self.wave(part)).flatten())
        });
        looks.collect()
    }

    /// The sample where another note begins, if the wave goes on up to the look before this one and then stops.
    fn turns_at(&self, looks: &[Look], at: usize) -> Option<usize> {
        let part = self.ms(PART);
        let (end, wave) = looks[at - 1];
        let wave = wave?;
        let next = end..(end + self.ms(SOON)).min(self.values.len());
        if self.alike(next, wave.whole) > STOPS {
            return None;
        }
        let is_near = |look: &Look, wave: Wave| {
            look.1
                .is_some_and(|other| other.semitones_from(wave) <= STEADY)
        };
        let before = &looks[(at - 1).checked_sub(LOOKS)?..at - 1];
        if !before.iter().all(|look| is_near(look, wave)) {
            return None;
        }

        // Then another one goes on. All of its first look lies after the change.
        let latest = end + self.ms(SOON + WITHIN + PART + WAVE.end);
        let mut after = (at..looks.len()).take_while(|&then| looks[then].0 <= latest);
        let (then_end, then) = after.find_map(|then| {
            let (then_end, wave) = looks[then];
            let wave = wave.filter(|_| then_end - part >= end)?;
            let following = looks.get(then + 1..=then + LOOKS)?;
            let is_steady = following.iter().all(|look| is_near(look, wave));
            is_steady.then_some((then_end, wave))
        })?;
        if then.semitones_from(wave) < ANOTHER {
            // Compared over as many whole waves as lie between the two.
            let average = (wave.exact + then.exact) / 2.0;
            let waves = ((then_end - end) as f64 / wave.exact).round().max(1.0);
            let far = (waves * average).round() as usize;
            let same = (far - 1..=far + 1).map(|far| self.alike(then_end - part..then_end, far));
            if same.fold(0.0, f64::max) > SAME {
                return None;
            }
        }
        Some(self.place(end, wave, then_end, then))
    }

    /// Exactly where: `end` and `then_end` are the ends of the last look at the one wave and the first at the other.
    fn place(&self, end: usize, wave: Wave, then_end: usize, then: Wave) -> usize {
        let length = self.values.len();
        let part = self.ms(PART);
        let short = self.ms(2.0);
        let average = |part: Range<usize>| self.of(part.clone()) / part.len().max(1) as f64;
        // What's left of a part once the one a wave away is taken from it.
        let left = |part: Range<usize>, other: &dyn Fn(usize) -> usize| {
            let long = part.len().max(1) as f64;
            let squares = part.map(|i| {
                let (a, b) = (self.values[i], self.values[other(i)]);
                (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
            });
            squares.sum::<f64>() / long
        };
        let earlier = |i: usize| i.saturating_sub(wave.whole);
        let was = average(end - part..end);
        let rest = left(end - part..end - self.ms(8.0), &earlier);
        let new = (GROWS * rest).max(NEW * was);
        let near = end - self.ms(12.0)..(end + self.ms(12.0)).min(length.saturating_sub(3 * short));
        let mut near = near.filter(|&i| {
            left(i..i + short, &earlier) > new && left(i + short..i + 3 * short, &earlier) > new
        });
        let place = near.next().unwrap_or(end);

        // The first sample from which the new wave repeats, looked for backwards.
        let first = then_end - part;
        let is = average(first..then_end);
        let later = |i: usize| i + then.whole;
        let repeats =
            |&i: &usize| i + short + then.whole <= length && left(i..i + short, &later) <= NEW * is;
        let from = place.saturating_sub(short) + 1;
        let start = (from..=first).rev().take_while(repeats).last();
        let start = start.unwrap_or(first);
        if start <= place || start - place >= self.ms(30.0) {
            return place;
        }
        // If it's quieter between the two, they don't touch, and the new one begins where it's loud again.
        let tiny = self.ms(1.0);
        let around = |i: usize| average(i..(i + tiny).min(length));
        let least = (place..start).map(around).fold(f64::INFINITY, f64::min);
        let usual = was.min(is);
        if least >= GAP * usual {
            return place;
        }
        let lowest = (place..start).rfind(|&i| around(i) <= least * 1.01);
        let mut again = lowest.unwrap_or(place)..start;
        again.find(|&i| around(i) >= AGAIN * usual).unwrap_or(start)
    }
}

//! Where one low note takes over from another with nothing getting louder, as in a bass line whose notes touch.
//!
//! While a note is held, its lows are the same again one wave later. Where that stops, and another wave goes on from
//! there, a new note begins. Chords, drums and noise never repeat like that, so nothing is said there.

use super::lows::Lows;
use std::ops::Range;

/// The lows are compared at about so many samples a second.
const LOWS_RATE: f64 = 3_000.0;
/// So many ms later than the sound itself they are, after that filter.
const LATE: f64 = 0.8;
/// How long one wave can be, in ms: 30 to 180 Hz. A higher note isn't followed. It repeats after several of its waves too, and
/// when its pitch moves, which of those fits best jumps about like a change of note.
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
const SAME: f64 = 0.7;
/// The same if the new wave is two or three of the old one: then a note an octave down can't fit this well, but one whose
/// lowest tone only gets clearer does.
const SAME_IN_MORE: f64 = 0.55;
/// Under this part of the loudest there's nothing to follow: −40 dB.
const FAINT: f64 = 0.01;
/// How much of the energy is new, once the wave before is taken away, where the new note begins. It's also so many
/// times what was left before.
const NEW: f64 = 0.03;
const GROWS: f64 = 4.0;
/// From one wave to the other takes no more than so many ms. After a longer gap the new note gets louder, and is found
/// by that.
const OVER: f64 = 40.0;
/// Between two notes with a gap, it's quieter than this part of both.
const GAP: f64 = 0.02;
/// And the new one begins where it's this loud again.
const AGAIN: f64 = 0.05;
/// Two changes closer than this, in ms, are one. So is a change this close to a hit that was found by its loudness: that's
/// the same note, and the hit has the better place.
pub(super) const APART: f64 = 60.0;

/// The frames where another note begins, in order. `loudest` is the highest value in the whole sound.
pub(super) fn turns(rate: u32, sound: &[[f32; 2]], loudest: f32) -> Vec<usize> {
    let lows = Lows::new(rate, LOWS_RATE, sound, loudest);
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

/// How high the top is that lies between these three, if the middle one is the highest. The waves of a high note are only a
/// few samples long, so its top is mostly between two of them: it's worked out as that of a sine.
fn crest(three: &[f64]) -> Option<f64> {
    let (before, top, after) = (three[0], three[1], three[2]);
    if top <= 0.0 || top < before || top < after {
        return None;
    }
    let turn = ((before + after) / (2.0 * top)).clamp(-1.0, 1.0).acos();
    let aside = (after - before) / (2.0 * turn.sin().max(1e-6));
    Some(top.hypot(aside))
}

impl Lows {
    /// The shortest wave that matches nearly as well as the best. None if nothing repeats, or only a higher note does.
    fn wave(&self, part: Range<usize>) -> Option<Wave> {
        let at = |ms: f64| ms * self.rate / 1_000.0;
        let first = at(WAVE.start) as usize;
        let last = at(WAVE.end).ceil() as usize;
        let alike = (0..=last + 1).map(|wave| self.alike(part.clone(), wave));
        let all: Vec<f64> = alike.collect();
        let alike = &all[first - 1..];
        let best = alike.iter().copied().fold(0.0, f64::max);
        if best < REPEATS {
            return None;
        }
        let is_higher = |three: &[f64]| crest(three).is_some_and(|crest| crest >= best - LONGER);
        if all[..=first].windows(3).any(is_higher) {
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
        let times = (then.exact / wave.exact).round().max(1.0);
        let multiple = Wave {
            exact: wave.exact * times,
            ..wave
        };
        if times <= 3.0 && then.semitones_from(multiple) < ANOTHER {
            // Compared over as many whole waves as lie between the two.
            let average = (multiple.exact + then.exact) / 2.0;
            let waves = ((then_end - end) as f64 / average).round().max(1.0);
            let far = (waves * average).round() as usize;
            let fits = (far - 1..=far + 1).map(|far| self.alike(then_end - part..then_end, far));
            let same = if times == 1.0 { SAME } else { SAME_IN_MORE };
            if fits.fold(0.0, f64::max) > same {
                return None;
            }
        }
        self.place(end, wave, then_end, then)
    }

    /// Exactly where, or None if it takes too long. `end` and `then_end` are the ends of the last look at the one wave and
    /// the first at the other.
    fn place(&self, end: usize, wave: Wave, then_end: usize, then: Wave) -> Option<usize> {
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
        let usual = was.min(is);
        if start <= place {
            return Some(place);
        }
        if start - place > self.ms(OVER) {
            return None;
        }
        // If it's quieter between the two, they don't touch, and the new one begins where it's loud again.
        let tiny = self.ms(1.0);
        let around = |i: usize| average(i..(i + tiny).min(length));
        let least = (place..start).map(around).fold(f64::INFINITY, f64::min);
        if least >= GAP * usual {
            return Some(place);
        }
        let lowest = (place..start).rfind(|&i| around(i) <= least * 1.01);
        let mut again = lowest.unwrap_or(place)..start;
        Some(again.find(|&i| around(i) >= AGAIN * usual).unwrap_or(start))
    }
}

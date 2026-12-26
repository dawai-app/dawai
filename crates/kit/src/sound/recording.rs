//! Reading a recording at any speed, so that nothing is heard that isn't in it.
use super::shares::{Fades, PLACES};
use crate::Audio;
use std::array::from_fn;
use std::sync::OnceLock;

/// How many samples each one that's read is worked out from: half before it and half after.
const POINTS: usize = 24;
const HALF: usize = POINTS / 2;
/// How many steps the cut goes down by for each octave of speed, and how many octaves it follows.
const STEPS: usize = 4;
const OCTAVES: usize = 4;
/// How steep the cut is, against how much gets past it.
const STEEP: f64 = 8.0;

/// How much of each sample there is in what's read.
type Shares = [f32; POINTS];

/// Reads recordings at any speed, smoothly between their samples. Make it in `new`: the first one works out a table that
/// all of them share, which takes memory.
///
/// Read faster than it was recorded, a recording's highest sounds go too high to play, and would come back as wrong notes.
/// So they're taken out first.
///
/// ```
/// # use kit::*;
/// # let audio = Audio { rate: 48_000.0, root: 60.0, beats: None, loops: None, sound: vec![[0.5; 2]; 100].into() };
/// let reader = Reader::new();
/// // Its 50th sample, at the speed it was recorded: just as it is.
/// assert_eq!(reader.read(&audio, 50.0, 1.0), [0.5; 2]);
/// // Halfway to the next one, on the way through it an octave up.
/// let [left, right] = reader.read(&audio, 50.5, 2.0);
/// # assert!((left - 0.5).abs() < 0.01 && left == right);
/// ```
#[derive(Clone, Copy)]
pub struct Reader {
    /// For each step of the cut, for each place between two samples and one more.
    table: &'static [Shares],
}

impl Default for Reader {
    fn default() -> Self {
        Self::new()
    }
}

impl Reader {
    pub fn new() -> Self {
        static TABLE: OnceLock<Box<[Shares]>> = OnceLock::new();
        Reader {
            table: TABLE.get_or_init(table),
        }
    }

    /// Left and right at a place counted in the recording's own samples. `speed` is how many of those it goes on by for
    /// each one that's read, below 0 for backwards. On a whole sample, at a speed from -1 to 1, it's exactly
    /// that sample. Outside the recording there's silence, so a slice never plays what's around it.
    pub fn read(&self, audio: &Audio, at: f64, speed: f32) -> [f32; 2] {
        let whole = at.floor() as isize;
        // All but the very ends, where nothing has to be left out, and a slice's fade.
        let first = usize::try_from(whole.saturating_sub(HALF as isize - 1));
        if let Ok(first) = first
            && let Some(near) = audio.sound.as_it_is(first)
        {
            return self.mix(near, at, speed);
        }
        self.gather(audio, at, speed, (0, isize::MAX), false)
    }

    /// The same, but beyond either end the recording stays at its last sample there, and isn't silent. For fading away from an
    /// end, or into one, without the step that silence would make.
    pub fn read_held(&self, audio: &Audio, at: f64, speed: f32) -> [f32; 2] {
        let Some(last) = audio.sound.len().checked_sub(1) else {
            return [0.0; 2];
        };
        let (first, end) = (at.floor() - (HALF as f64 - 1.0), at.floor() + HALF as f64);
        if !at.is_finite() || (first >= 0.0 && end <= last as f64) {
            return self.read(audio, at, speed);
        }
        let near = from_fn(|i| {
            let place = (first + i as f64).clamp(0.0, last as f64) as usize;
            audio.sound.get(place).unwrap_or_default()
        });
        self.mix(&near, at, speed)
    }

    /// The same as `read` for a recording that goes round a loop, from its first sample to before its last. `at` goes on past
    /// the loop's end, where the loop comes again and again. What's before the loop is only heard the first time, so where it
    /// goes round is as smooth as the rest, also in a very short one.
    ///
    /// With a speed below 0 it goes round backwards: `at` goes down past the loop's first sample, and there the loop comes
    /// again from its last.
    pub fn read_round(
        &self,
        audio: &Audio,
        at: f64,
        speed: f32,
        (from, to): (usize, usize),
    ) -> [f32; 2] {
        let back = speed < 0.0;
        let inside = if back {
            at > from as f64 - 1.0 + HALF as f64
        } else {
            at < to as f64 - HALF as f64
        };
        if inside {
            return self.read(audio, at, speed);
        }
        self.gather(audio, at, speed, (from as isize, to as isize), back)
    }

    /// The same place some whole rounds earlier, for a place that has gone on past a loop's end. It only goes back once
    /// that reads the same, with nothing from before the loop within reach. Without this, `at` would never be back among
    /// the samples that read quickly.
    ///
    /// It only counts forwards. For a recording that plays backwards, count its places from its end, and the loop's too.
    pub fn back_round(at: f64, (from, to): (usize, usize)) -> f64 {
        let long = to.saturating_sub(from).max(1) as f64;
        let first = from as f64 + HALF as f64;
        if at < first + long {
            return at;
        }
        first + (at - first) % long
    }

    /// Takes the samples it needs one by one. After the one before `to` it goes on from `from`, or with `back` the other way
    /// round: after `from` comes the one before `to`.
    #[inline(never)] // it's seldom needed, and the rest is quicker without it
    fn gather(
        &self,
        audio: &Audio,
        at: f64,
        speed: f32,
        (from, to): (isize, isize),
        back: bool,
    ) -> [f32; 2] {
        if !at.is_finite() {
            return [0.0; 2];
        }
        // Far beyond any recording, one place is as silent as the next, and counting on from there can't overflow.
        let whole = at.floor().clamp(-1e15, 1e15) as isize;
        // Backwards, everything is counted down from 0, and then it's the same.
        let (mut i, from, to) = if back {
            (-(whole + HALF as isize), 1 - to, 1 - from)
        } else {
            (whole - (HALF as isize - 1), from, to)
        };
        if i >= to {
            i = from + (i - from) % to.saturating_sub(from).max(1);
        }
        let mut near = [[0.0; 2]; POINTS];
        for k in 0..POINTS {
            let (k, place) = if back { (POINTS - 1 - k, -i) } else { (k, i) };
            // Before the recording's start it's below 0, which is far past any end as a `usize`.
            if let Some(sound) = audio.sound.get(place as usize) {
                near[k] = sound;
            }
            i += 1;
            if i == to {
                i = from;
            }
        }
        self.mix(&near, at, speed)
    }

    fn mix(&self, near: &[[f32; 2]; POINTS], at: f64, speed: f32) -> [f32; 2] {
        let place = (at - at.floor()) as f32 * PLACES as f32;
        let whole = (place as usize).min(PLACES - 1);
        let part = place - whole as f32;
        let (step, further) = cut(speed);
        let rows = |step: usize| {
            let row = step * (PLACES + 1) + whole;
            [&self.table[row], &self.table[row + 1]].map(|shares| shares.as_chunks::<4>().0)
        };
        let [here, next] = rows(step);
        // Four sums for each side, because a processor can add to four at once.
        let mut sums = [[0.0; 4]; 2];
        let mut add = |four: usize, shares: [f32; 4]| {
            let near = &near.as_chunks::<4>().0[four];
            for i in 0..4 {
                sums[0][i] += near[i][0] * shares[i];
                sums[1][i] += near[i][1] * shares[i];
            }
        };
        let mix = |a: [f32; 4], b: [f32; 4], part: f32| -> [f32; 4] {
            from_fn(|i| a[i] + (b[i] - a[i]) * part)
        };
        if further == 0.0 {
            for four in 0..POINTS / 4 {
                add(four, mix(here[four], next[four], part));
            }
        } else {
            // Some of the next step of the cut too, so that nothing ticks when the speed slides from one to another.
            let [lower, lower_next] = rows(step + 1);
            for four in 0..POINTS / 4 {
                let shares = mix(here[four], next[four], part);
                add(
                    four,
                    mix(shares, mix(lower[four], lower_next[four], part), further),
                );
            }
        }
        sums.map(|[a, b, c, d]| (a + b) + (c + d))
    }
}

/// Which step of the cut this speed needs, and how far it is towards the next one, from 0 up to 1. Up to a speed of 1
/// nothing is cut, and backwards needs the same as forwards. It's close to the logarithm, without the slow way of working
/// that out.
fn cut(speed: f32) -> (usize, f32) {
    /// 2 to the powers of 0, a quarter, a half, three quarters and 1.
    const EACH: [f32; STEPS + 1] = [1.0, 1.189_207_1, std::f32::consts::SQRT_2, 1.681_792_9, 2.0];
    let (mut speed, mut octaves) = (speed.abs().max(1.0), 0);
    while speed >= 2.0 {
        octaves += 1;
        if octaves == OCTAVES {
            return (OCTAVES * STEPS, 0.0);
        }
        speed *= 0.5;
    }
    let step = (1..STEPS).filter(|step| speed >= EACH[*step]).count();
    let further = (speed - EACH[step]) / (EACH[step + 1] - EACH[step]);
    (octaves * STEPS + step, further)
}

/// The shares for each step of the cut, one after another.
fn table() -> Box<[Shares]> {
    let fades = Fades::new(STEEP);
    let steps = 0..=OCTAVES * STEPS;
    let cuts = steps.map(|step| 2f64.powf(-(step as f64) / STEPS as f64));
    cuts.flat_map(|cut| fades.shares(cut)).collect()
}

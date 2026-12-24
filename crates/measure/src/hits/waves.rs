//! Which of the hits that were found are only the waves of a low, buzzing sound.
//!
//! At 41 Hz a wave comes every 24 ms, and each is a small, sharp rise. Two saws a little out of
//! tune also line up now and then, which looks like something new.

use super::{AFTER, BEFORE, Begin, FLOOR, FROM_HZ, LEAST_RISE, db, frame_of, mean, pieces, value};
use std::{f64::consts::TAU, ops::Range};

/// A hit is this many dB louder than all of the 35 ms before it. A wave isn't.
static LOUDER: std::sync::LazyLock<f64> = std::sync::LazyLock::new(|| given("LOUDER", 5.0));
/// The first piece of those 35 ms, and the last, counted back from the hit.
const RECENT: Range<usize> = 6..71;
/// How steeply something rose shortly before, against this rise, for both to be waves.
static AS_STEEP: std::sync::LazyLock<f64> = std::sync::LazyLock::new(|| given("AS_STEEP", 0.5));
/// From this rise in the rough look up it's a hit, whatever came before: a bass note right after
/// another one can be no louder.
static MANY_BANDS: std::sync::LazyLock<f64> = std::sync::LazyLock::new(|| given("MANY_BANDS", 0.9));
/// How alike two waves are that follow each other in the same note: 1 is the same.
static ALIKE: std::sync::LazyLock<f64> = std::sync::LazyLock::new(|| given("ALIKE", 0.9));
/// The length of one wave, in ms: 30 to 110 Hz.
const WAVE_MS: Range<usize> = 9..34;
/// The lows that are compared, up to here in Hz, at about so many samples a second.
const LOWS_HZ: f64 = 400.0;
const LOWS_RATE: f64 = 6_000.0;
/// How many dB a sound still grows that swells in, from its first 55 ms to 60 to 120 ms later.
static STILL_GROWS: std::sync::LazyLock<f64> =
    std::sync::LazyLock::new(|| given("STILL_GROWS", 3.0));
/// 120 ms, in pieces.
const LATER: usize = 240;

/// Whether what begins here is only the next wave of a sound that was there already. `jump` is how
/// far the rough look rose there. `loudest` is the highest value in the whole sound.
pub(super) fn is_a_wave(
    rate: u32,
    sound: &[[f32; 2]],
    begin: &Begin,
    jump: f64,
    loudest: f32,
) -> bool {
    jump < *MANY_BANDS
        && is_like_those_before(rate, sound, begin.frame, loudest)
        && goes_on(rate, sound, begin.frame)
}

/// The nearest piece to where it begins, which is always at the start of one.
fn piece_at(frame: usize, rate: u32) -> usize {
    (frame as f64 * 2_000.0 / rate as f64).round() as usize
}

/// Whether it's no louder than what came just before, and something rose about as steeply there.
fn is_like_those_before(rate: u32, sound: &[[f32; 2]], frame: usize, loudest: f32) -> bool {
    let begins = piece_at(frame, rate);
    if begins < super::BACK {
        return false;
    }
    let first = begins.saturating_sub(90);
    let here = begins - first;
    let floor = (loudest as f64).powi(2) * FLOOR;
    let (mut louder, mut steep) = (f64::NEG_INFINITY, 0.0f64);
    for hz in FROM_HZ {
        let energy = pieces(rate, sound, first..begins + 12, hz);
        let at = |piece: usize| floor + energy.get(piece).copied().unwrap_or(0.0);
        let after = |piece: usize| mean((piece..piece + AFTER).map(at));
        let rise = |piece: usize| db(after(piece) / mean((piece - BEFORE..piece).map(at)));

        let near = here - 2..here + 7;
        let recent = here.saturating_sub(RECENT.end - 1)..here + 1 - RECENT.start;
        let most = top(near.clone().map(after));
        louder = louder.max(db(most / top(recent.clone().map(after))));
        let rises = top(near.map(rise));
        if rises >= LEAST_RISE {
            // Not the last 5 ms, where this rise itself has begun.
            let earlier = recent.start.max(BEFORE)..here - 9;
            steep = steep.max(top(earlier.map(rise)) / rises);
        }
    }
    louder < *LOUDER && steep >= *AS_STEEP
}

fn top(all: impl Iterator<Item = f64>) -> f64 {
    all.fold(f64::NEG_INFINITY, f64::max)
}

/// Whether the lows after it are like those one wave earlier. Also true if this can't tell: a chord
/// doesn't repeat within a wave of its notes.
fn goes_on(rate: u32, sound: &[[f32; 2]], frame: usize) -> bool {
    let step = ((rate as f64 / LOWS_RATE).round() as usize).max(1);
    let ms = |ms: usize| (ms as f64 * rate as f64 / step as f64 / 1_000.0).round() as usize;
    let here = ms(75);
    let Some(first) = (frame / step).checked_sub(here) else {
        return true;
    };
    let last = first + here + ms(35);
    let Some(part) = sound.get(first * step..last * step) else {
        return true;
    };
    let lows = lows(rate, step, part);
    // Each side with itself, so sides that are opposite don't cancel.
    let alike = |part: Range<usize>, wave: usize| {
        let (mut both, mut now, mut then) = (0.0, 0.0, 0.0);
        for i in part {
            for (a, b) in lows[i].iter().zip(lows[i - wave]) {
                both += a * b;
                now += a * a;
                then += b * b;
            }
        }
        both / (now * then + 1e-30).sqrt()
    };
    let waves = ms(WAVE_MS.start)..=ms(WAVE_MS.end - 1);
    let before = waves.map(|wave| (alike(here - ms(38)..here - ms(3), wave), wave));
    let best = before.max_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, wave)) = best.filter(|(alike, _)| *alike >= *ALIKE) else {
        return true;
    };
    let after = |from: usize| alike(here + ms(from)..here + ms(from + 22), wave);
    after(0) >= *ALIKE && after(10) >= *ALIKE
}

/// The lows of both sides, one value for every `step` frames.
fn lows(rate: u32, step: usize, sound: &[[f32; 2]]) -> Vec<[f64; 2]> {
    let follow = 1.0 - (-TAU * LOWS_HZ * step as f64 / rate as f64).exp();
    let (mut slow, mut slower) = ([0.0; 2], [0.0; 2]);
    let steps = sound.chunks_exact(step).map(|frames| {
        for side in 0..2 {
            let now = mean(frames.iter().map(|frame| value(frame[side])));
            slow[side] += follow * (now - slow[side]);
            slower[side] += follow * (slow[side] - slower[side]);
        }
        slower
    });
    steps.collect()
}

/// Whether the same highs go on getting louder, as in a sound that swells in. `next` is where the hit
/// after it begins: one that comes soon says nothing about this one, and neither does the end.
pub(super) fn still_grows(
    rate: u32,
    sound: &[[f32; 2]],
    begin: &Begin,
    next: Option<usize>,
) -> bool {
    let begins = piece_at(begin.frame, rate);
    let until = frame_of(begins + LATER, rate);
    if next.is_some_and(|next| next < until) || until > sound.len() {
        return false;
    }
    let first = begins.saturating_sub(BEFORE);
    let energy = pieces(rate, sound, first..begins + LATER, begin.hz);
    let energy = &energy[begins - first..];
    // The loudest 30 ms among these pieces.
    let loudest = |part: Range<usize>| {
        let all = energy[part].windows(60).step_by(5);
        all.map(|some| mean(some.iter().copied()))
            .fold(1e-20, f64::max)
    };
    db(loudest(120..LATER) / loudest(0..110)) > *STILL_GROWS
}

fn given(name: &str, usual: f64) -> f64 {
    std::env::var(name).map_or(usual, |value| value.parse().unwrap())
}

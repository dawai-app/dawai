//! Whether anything clicks when a setting is turned or the tempo moves. A click is a moment with a lot in it that's very
//! high, so a low, smooth tone goes in, and what comes out above 5,000 Hz is measured.
use super::play;
use kit::describe::{Def, Gives, Input, Moves};
use kit::*;

const RATE: usize = 48_000;
/// 2 ms.
const MOMENT: usize = RATE / 500;
const TONE: f64 = 110.0;
const LOUD: f64 = 0.5;

/// What's above this pitch counts.
const HIGH: f64 = 5_000.0;
/// How much more of it there may be than with nothing moving, in dB.
const MORE: f32 = 6.0;
/// Or this far under the tone, if that's more: nobody hears it there. A good echo gives -77 when its time is turned.
const UNDER: f32 = -60.0;

/// When it's turned, in beats: a moment in the middle of a block, for a tempo of 120. The engine tells a node of a tempo that
/// steps there in two parts.
const WHEN: f64 = 1.003;
const BEATS: f64 = 2.0;
/// It's measured from here on, in samples, so not while the sound begins.
const FROM: usize = RATE / 5;

pub fn turning_makes_no_click(def: &Def) {
    try_all(def, &[(0.25, 0.75)], false);
}

/// Each way, further, and with a tempo that glides.
pub fn turning_makes_no_click_in_full(def: &Def) {
    try_all(
        def,
        &[(0.25, 0.75), (0.75, 0.25), (0.05, 0.95), (0.95, 0.05)],
        true,
    );
}

/// `places` are how far through a setting's range it goes from and to.
fn try_all(def: &Def, places: &[(f32, f32)], in_full: bool) {
    if def.gives != Gives::Sound {
        return;
    }
    let mut base = Try::node(def.id).alone();
    if def.takes(Input::Sound) {
        base = base.wave(|t| (t * TONE * std::f64::consts::TAU).sin() as f32 * LOUD as f32);
    }
    if def.takes(Input::Notes) {
        base = base.note(57.0, 1e6);
    }
    for s in def
        .settings
        .iter()
        .filter(|s| s.unit.moves() != Moves::Never)
    {
        for (from, to) in places {
            let [from, to] = [from, to].map(|place| s.at_place(*place));
            let still = [from, to].map(|x| base.set(s.id, x));
            let turned = still[0].then(WHEN, s.id, to);
            let what = || {
                format!(
                    "{} goes from {} to {}",
                    s.id,
                    s.written(from),
                    s.written(to)
                )
            };
            no_click(&turned, &still, what);
        }
    }
    for bpm in [90.0, 150.0] {
        let still = [base.clone(), base.bpm(bpm)];
        let steps = base.bpm_to(WHEN, bpm, WHEN);
        no_click(&steps, &still, || {
            format!("the tempo steps from 120 to {bpm}")
        });
        if in_full {
            let glides = base.bpm_to(0.6, bpm, 1.6);
            no_click(&glides, &still, || {
                format!("the tempo glides from 120 to {bpm}")
            });
        }
    }
}

/// `still` are the same with nothing moving: as it is before and as it is after.
fn no_click(moving: &Try, still: &[Try; 2], what: impl Fn() -> String) {
    let most = still
        .iter()
        .flat_map(|still| highs(&play(still, BEATS)))
        .fold(0f32, |most, (_, x)| most.max(x));
    let tone = (LOUD * LOUD / 2.0) as f32;
    let allowed = (most * power(MORE)).max(tone * power(UNDER));
    let highest = highs(&play(moving, BEATS)).into_iter();
    let highest = highest.max_by(|a, b| a.1.total_cmp(&b.1));
    let (sample, high) = highest.expect("something was played");
    if high > allowed {
        let db = |x: f32| 10.0 * (x / tone).max(1e-20).log10();
        panic!(
            "it clicks when {}: at {:.3} s there's {:.0} dB above {HIGH} Hz beside the tone, and with nothing moving {:.0} dB \
             at most. Use a number setting at every sample, with `.at(i)`. For how long ago something was in beats, ask \
             `Passed`, and never work it out from the tempo of the moment",
            what(),
            sample as f32 / RATE as f32,
            db(high),
            db(most),
        );
    }
}

fn power(db: f32) -> f32 {
    10f32.powf(db / 10.0)
}

/// How strong what's very high is in each moment, on the side that has more of it, and the sample the moment begins on.
fn highs(heard: &Heard) -> Vec<(usize, f32)> {
    let [left, right] = [&heard.sound, &heard.right].map(|side| {
        let high = above(&above(
            &side.iter().map(|x| f64::from(*x)).collect::<Vec<_>>(),
        ));
        let moments = high[FROM.min(high.len())..].chunks_exact(MOMENT);
        let strength = |moment: &[f64]| moment.iter().map(|x| x * x).sum::<f64>() / MOMENT as f64;
        moments
            .map(|moment| strength(moment) as f32)
            .collect::<Vec<_>>()
    });
    let both = left.into_iter().zip(right).enumerate();
    both.map(|(n, (left, right))| (FROM + n * MOMENT, left.max(right)))
        .collect()
}

/// The usual high-pass filter, 12 dB an octave. Twice, the tone itself is more than 120 dB down.
fn above(sound: &[f64]) -> Vec<f64> {
    let g = (std::f64::consts::PI * HIGH / RATE as f64).tan();
    let root = std::f64::consts::SQRT_2;
    let all = 1.0 + root * g + g * g;
    let back = [2.0 * (1.0 - g * g) / all, (1.0 - root * g + g * g) / all];
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    let next = |x: &f64| {
        let y = (x - 2.0 * x1 + x2) / all + back[0] * y1 - back[1] * y2;
        (x2, x1, y2, y1) = (x1, *x, y1, y);
        y
    };
    sound.iter().map(next).collect()
}

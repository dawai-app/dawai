//! Where a sound sits between left and right, and whether it moves.

use measure::{Side, SideMeter, Sides, Spot};
use std::f64::consts::{FRAC_PI_2, TAU};

const RATE: u32 = 48_000;

/// So many seconds of what `at` gives at each moment.
fn sound(seconds: f64, mut at: impl FnMut(f64) -> [f64; 2]) -> Sides {
    let samples = (seconds * f64::from(RATE)) as usize;
    let all: Vec<[f32; 2]> = (0..samples)
        .map(|i| at(i as f64 / f64::from(RATE)).map(|x| x as f32))
        .collect();
    let mut meter = SideMeter::new(RATE).unwrap();
    for piece in all.chunks(500) {
        meter.add(piece);
    }
    meter.finish()
}

/// What `level` makes of it at this pan.
fn panned(x: f64, pan: f64) -> [f64; 2] {
    let far = (FRAC_PI_2 * pan.abs() / 100.0).cos();
    match pan > 0.0 {
        true => [x * far, x],
        false => [x, x * far],
    }
}

fn tone(t: f64) -> f64 {
    0.5 * (TAU * 440.0 * t).sin()
}

/// Noise from `low` to `high` Hz, the same every time for a seed.
fn noise(low: f64, high: f64, seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let pole = |hz: f64| (-TAU * hz / f64::from(RATE)).exp();
    let (above, below) = (pole(low), pole(high));
    let mut kept = [0.0; 4];
    move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let mut x = (state >> 11) as f64 / (1u64 << 53) as f64 - 0.5;
        for (at, kept) in kept.iter_mut().enumerate() {
            let pole = if at < 2 { below } else { above };
            *kept = *kept * pole + x * (1.0 - pole);
            // Twice below `high`, and then twice away with what's below `low`.
            x = if at < 2 { *kept } else { x - *kept };
        }
        x
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 2.0
}

#[test]
fn a_tone_sits_where_its_pan_is() {
    for pan in [-100.0, -30.0, 5.0, 100.0] {
        let found = sound(2.0, |t| panned(tone(t), pan)).side();
        assert!(
            matches!(found, Some(Side::Sits(at)) if near(at, pan)),
            "{pan}: {found:?}"
        );
    }
    assert_eq!(sound(2.0, |t| [tone(t); 2]).side(), None);
    assert_eq!(sound(2.0, |_| [0.0; 2]).side(), None);
}

#[test]
fn a_pan_that_goes_to_and_fro_gives_its_ends_and_its_time() {
    let found = sound(8.0, |t| panned(tone(t), 60.0 * (TAU * t / 2.0).sin())).side();
    let Some(Side::Moves { left, right, often }) = found else {
        panic!("{found:?}");
    };
    assert!(near(left, -60.0) && near(right, 60.0), "{left} {right}");
    let often = often.unwrap();
    assert!((often.every - 2.0).abs() < 0.1 && often.even, "{often:?}");
}

#[test]
fn one_way_across_and_hits_left_and_right_in_turn() {
    let found = sound(16.0, |t| panned(tone(t), -60.0 + 120.0 * t / 16.0)).side();
    assert!(
        matches!(found, Some(Side::Goes { from, to }) if (from + 54.0).abs() < 3.0 && (to - 54.0).abs() < 3.0),
        "{found:?}"
    );
    // A hit every half second, dying away, one side and then the other.
    let hits = sound(8.0, |t| {
        let x = tone(t) * (-(t % 0.5) * 20.0).exp();
        panned(
            x,
            if (t / 0.5) as u64 % 2 == 0 {
                -100.0
            } else {
                100.0
            },
        )
    });
    assert!(
        matches!(hits.side(), Some(Side::Moves { left, right, .. }) if left < -90.0 && right > 90.0),
        "{:?}",
        hits.side()
    );
}

#[test]
fn a_wide_sound_that_stays_put_is_not_said_to_move() {
    for (low, high) in [(50.0, 80.0), (100.0, 200.0), (200.0, 4_000.0)] {
        for seed in [1, 2, 3] {
            let (mut left, mut right) = (noise(low, high, seed), noise(low, high, seed + 50));
            let wide = sound(16.0, |_| [left(), right()]);
            assert_eq!(wide.side(), None, "{low}-{high}, seed {seed}");
            // Dying away.
            let (mut left, mut right) = (noise(low, high, seed), noise(low, high, seed + 50));
            let dies = sound(8.0, |t| [left(), right()].map(|x| x * (-t).exp()));
            assert_eq!(dies.side(), None, "{low}-{high}, seed {seed}, dying");
        }
    }
    // The same kind of noise, with its pan going from side to side.
    let (mut left, mut right) = (noise(200.0, 4_000.0, 1), noise(200.0, 4_000.0, 51));
    let moved = sound(16.0, |t| {
        let pan = 60.0 * (TAU * t / 4.0).sin();
        [panned(left(), pan)[0], panned(right(), pan)[1]]
    });
    assert!(
        matches!(moved.side(), Some(Side::Moves { .. })),
        "{:?}",
        moved.side()
    );
}

#[test]
fn where_it_is_in_each_part() {
    // A second left, a second of nothing, and a second on the way from left to right.
    let sides = sound(3.0, |t| match t {
        t if t < 1.0 => panned(tone(t), -60.0),
        t if t < 2.0 => [0.0; 2],
        t => panned(tone(t), -50.0 + 100.0 * (t - 2.0)),
    });
    assert!(matches!(sides.spot(0.0, 1.0), Spot::At(at) if near(at, -60.0)));
    assert_eq!(sides.spot(1.0, 2.0), Spot::Silent);
    assert!(matches!(sides.spot(2.0, 3.0), Spot::From(from, to) if from < -40.0 && to > 40.0));
    assert_eq!(sides.spot(5.0, 6.0), Spot::Silent);
}

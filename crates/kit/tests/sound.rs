//! The shared maths of sound, each held to what it says it's for.
use kit::*;
use std::f64::consts::TAU;

/// How strong this pitch is in one second of sound. A full tone is 1.
fn strength(sound: &[f32], hz: f64) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        let (sin, cos) = (i as f64 * hz / sound.len() as f64 * TAU).sin_cos();
        (a, b) = (a + *x as f64 * sin, b + *x as f64 * cos);
    }
    (a * a + b * b).sqrt() * 2.0 / sound.len() as f64
}

fn db(x: f64) -> f64 {
    20.0 * x.log10()
}

/// One second of a saw, once it has settled.
fn saw(hz: f32, rate: usize) -> Vec<f32> {
    let mut saw = Saw::<1>::new(SampleRate(rate as f32));
    let mut next = || saw.next(Wide([hz])).0[0];
    (0..4).for_each(|_| _ = next());
    (0..rate).map(|_| next()).collect()
}

#[test]
fn a_saw_has_the_strengths_it_should_and_no_wrong_notes() {
    for rate in [48_000, 96_000] {
        let hz = 2093.0; // a C7, near the top of a piano
        let sound = saw(hz as f32, rate);
        // A saw's overtones are 1, a half, a third and so on.
        for n in 1..=4 {
            let wants = 2.0 / std::f64::consts::PI / n as f64;
            let off = db(strength(&sound, hz * n as f64) / wants);
            assert!(off.abs() < 0.6, "overtone {n} is {off:.2} dB out at {rate}");
        }
        // What's too high comes back as other pitches: overtone 22 at 48,000 as 1,954 Hz, for one. A plain saw has them
        // 25 dB down.
        for n in 12..60 {
            let high = hz * n as f64 % rate as f64;
            let back = high.min(rate as f64 - high);
            if hz * n as f64 > rate as f64 / 2.0 && back < 12_000.0 {
                let loud = db(strength(&sound, back) / strength(&sound, hz));
                assert!(
                    loud < -58.0,
                    "{back} Hz is there at {loud:.1} dB, at {rate}"
                );
            }
        }
    }
}

#[test]
fn a_saw_that_is_too_high_is_silent() {
    let mut saw = Saw::<1>::new(SampleRate(48_000.0));
    saw.begin(Which::ALL, 0.3);
    assert!((0..1000).all(|_| saw.next(Wide([30_000.0])) == Wide::ZERO));
}

#[test]
fn a_filter_stays_sane_however_wildly_its_edge_moves() {
    // Anywhere from 20 to 20,000 Hz at every sample, at its highest peak, with full-level noise coming in. A steady tone
    // at the edge would come out 16 times as loud, and nothing may go past that.
    let mut filter = Filter::<1>::new();
    let mut n = 0;
    let mut random = || {
        n += 1;
        kit::engine::mix(7, n) as f32 / u32::MAX as f32
    };
    let mut most = 0f32;
    let mut run = |filter: &mut Filter<1>, loud: f32| {
        let hz = 20.0 * 1000f32.powf(random());
        let edge = Edge::new(SampleRate(48_000.0), Wide([hz]), Wide([16.0]));
        let bands = filter.next(Stereo::both(Wide([(random() * 2.0 - 1.0) * loud])), &edge);
        [bands.low, bands.band, bands.high]
            .map(|x| x.left.0[0].abs())
            .into_iter()
            .fold(0.0, f32::max)
    };
    for _ in 0..2_000_000 {
        most = most.max(run(&mut filter, 1.0));
    }
    assert!((0.5..16.0).contains(&most), "it got as loud as {most}");
    // And with nothing coming in, it dies away.
    (0..48_000).for_each(|_| _ = run(&mut filter, 0.0));
    let left = run(&mut filter, 0.0);
    assert!(left < 1e-3, "{left} is left after a second");
}

#[test]
fn a_filters_bands_add_up_to_what_came_in() {
    let mut filter = Filter::<1>::new();
    for i in 0..1000 {
        let x = (i as f32 * 0.3).sin();
        let edge = Edge::new(SampleRate(48_000.0), Wide([700.0 + i as f32]), Wide([4.0]));
        let bands = filter.next(Stereo::both(Wide([x])), &edge);
        let all = bands.low + bands.band * 0.25 + bands.high;
        assert!((all.left.0[0] - x).abs() < 1e-5);
    }
}

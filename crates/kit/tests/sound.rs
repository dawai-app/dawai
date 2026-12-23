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
fn a_high_saw_is_as_loud_as_a_low_one() {
    // Its lowest tone, which is all that's left of it to hear. It only fades out just below half the sample rate.
    for hz in [100.0, 4000.0, 8000.0, 11_000.0] {
        let off = db(strength(&saw(hz, 48_000), hz as f64) * std::f64::consts::PI / 2.0);
        assert!(off.abs() < 1.0, "at {hz} Hz it's {off:.2} dB out");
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

#[test]
fn a_line_goes_back_as_far_as_it_says_with_its_own_distance_for_each_voice() {
    let wave = |i: f32| (i * 0.05).sin();
    let mut line = Line::<2>::new(300);
    for i in 0..1000 {
        line.push(Stereo::both(Wide::all(wave(i as f32))));
    }
    assert_eq!(line.ago(0).left.0, [wave(999.0); 2]);
    assert_eq!(line.ago(300).right.0, [wave(699.0); 2]);
    let near = |x: f32, i: f32| assert!((x - wave(i)).abs() < 1e-3, "{x} isn't what it was at {i}");
    let [a, b] = line.between(Wide([100.5, 7.25])).left.0;
    near(a, 999.0 - 100.5);
    near(b, 999.0 - 7.25);
    // One voice forgets, and the other doesn't notice.
    line.clear(Which([true, false]));
    assert_eq!(line.ago(5).left.0, [0.0, wave(994.0)]);
    line.push(Stereo::both(Wide::all(0.5)));
    assert_eq!(line.ago(0).left.0, [0.5; 2]);
    assert_eq!(line.ago(1).left.0, [0.0, wave(999.0)]);
    let [a, b] = line.between(Wide([50.0, 50.0])).left.0;
    assert_eq!(a, 0.0);
    near(b, 1000.0 - 50.0);
}

#[test]
fn a_recording_is_read_smoothly_and_is_silent_outside_itself() {
    let wave = |i: f64| (i * 0.05).sin() as f32;
    let recording = Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: (0..1000).map(|i| [wave(i as f64), 1.0]).collect(),
    };
    assert_eq!(recording.read(123.0), [wave(123.0), 1.0]);
    assert!((recording.read(123.4)[0] - wave(123.4)).abs() < 1e-4);
    for outside in [-3.0, 1001.0, -1e12, 1e12] {
        assert_eq!(recording.read(outside), [0.0; 2]);
    }
    // Round a loop, the last sample leads to the first of it.
    let halfway = recording.read_round(199.5, (100, 200))[0];
    let [a, b] = [199.0, 100.0].map(wave);
    assert!(
        (halfway - (a + b) / 2.0).abs() < 0.1,
        "{halfway} isn't between {a} and {b}"
    );
    assert_eq!(
        recording.read_round(250.0, (100, 200)),
        recording.read(150.0)
    );
}

#[test]
fn peaks_between_samples_are_found_on_either_side() {
    // A tone at a quarter of the rate, whose samples all fall 3 dB below its top.
    let tone = |i: usize| Wide([((i as f32 / 4.0 + 0.125) * kit::TAU).sin()]);
    for left_is_loud in [true, false] {
        let mut peaks = Peaks::<1>::new();
        let mut found = [Wide::ZERO; BLOCK];
        for b in 0..4 {
            found = peaks.next(&std::array::from_fn(|i| {
                let (loud, quiet) = (tone(b * BLOCK + i), Wide::ZERO);
                let [left, right] = if left_is_loud {
                    [loud, quiet]
                } else {
                    [quiet, loud]
                };
                Stereo { left, right }
            }));
        }
        // Its tops are in every other gap.
        for gaps in found.chunks(2) {
            let most = gaps[0].max(gaps[1]).0[0];
            assert!((most - 1.0).abs() < 0.02, "it found {most}");
        }
        // One loud sample by itself, with less to either side of it.
        let mut sound = [Stereo::SILENCE; BLOCK];
        let loud = if left_is_loud {
            &mut sound[10].left
        } else {
            &mut sound[10].right
        };
        *loud = Wide::ONE;
        let found = Peaks::<1>::new().next(&sound);
        assert_eq!(found[10 + Peaks::<1>::LATE], Wide::ONE);
    }
}

#[test]
fn a_line_takes_any_distance() {
    for longest in [0, 1, 50] {
        let mut line = Line::<1>::new(longest);
        for i in 0..200 {
            line.push(Stereo::both(Wide([i as f32])));
        }
        let at = |samples| line.between(Wide([samples])).left.0[0];
        assert_eq!(at(f32::NAN), 198.0); // as near as it can be
        assert_eq!(at(-5.0), 198.0);
        assert_eq!(at(f32::INFINITY), 199.0 - longest.max(1) as f32);
    }
}

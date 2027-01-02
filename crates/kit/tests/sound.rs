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

/// What comes of a single 1 that's read back at this distance, for as long as anything does.
fn read_back(samples: f32, read: impl Fn(&Line<1>, Wide<1>) -> Stereo<1>) -> Vec<f64> {
    let mut line = Line::<1>::new(100);
    let mut all = vec![];
    for i in 0..60 {
        line.push(Stereo::both(Wide([if i == 0 { 1.0 } else { 0.0 }])));
        all.push(f64::from(read(&line, Wide([samples])).left.0[0]));
    }
    all
}

/// How loud a pitch comes out of that, in dB. `turns` is how much of a cycle each sample is.
fn comes_out(all: &[f64], turns: f64) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in all.iter().enumerate().filter(|(_, x)| **x != 0.0) {
        let (sin, cos) = (i as f64 * turns * TAU).sin_cos();
        (a, b) = (a + x * sin, b + x * cos);
    }
    db(a.hypot(b))
}

/// A Delay sends what it reads round again, thousands of times. If any pitch came out louder than it went in, it would swell by
/// itself at a feedback of 100 %, up to a howl, and nobody would know why. So a change to the table has to keep to this.
#[test]
fn what_is_read_finely_is_never_louder() {
    for place in 0..=256 {
        let all = read_back(20.0 + place as f32 / 256.0, |line, n| line.finely(n));
        for pitch in 0..=200 {
            let louder = comes_out(&all, f64::from(pitch) / 400.0);
            assert!(
                louder <= 0.0002,
                "{louder} dB at place {place} of 256, at {pitch} of 200 of the way up"
            );
        }
    }
}

/// The notes E4 and F4, going round at 48,000 samples a second. What they lose has to be too little to tell them apart.
#[test]
fn what_is_read_finely_keeps_its_highs_from_note_to_note() {
    for note in [64.0, 65.0] {
        let often = 440.0 * ((note - 69.0) / 12.0_f64).exp2();
        let samples = (48_000.0 / often) as f32 % 1.0 + 20.0;
        for (hz, most) in [(5_000.0, 0.3), (10_000.0, 0.5)] {
            // In dB a second.
            let lost = |read: fn(&Line<1>, Wide<1>) -> Stereo<1>| {
                -comes_out(&read_back(samples, read), hz / 48_000.0) * often
            };
            let fine = lost(|line, n| line.finely(n));
            assert!((-0.08..most).contains(&fine), "{note} at {hz} Hz: {fine}");
            // So that it's known to be a hard test.
            let usual = lost(|line, n| line.between(n));
            assert!(usual > most * 25.0, "{note} at {hz} Hz: {usual}");
        }
    }
}

#[test]
fn what_is_read_finely_is_right_there_and_takes_any_distance() {
    let wave = |i: f32| (i * 0.05).sin();
    let mut line = Line::<2>::new(300);
    for i in 0..1000 {
        line.push(Stereo::both(Wide::all(wave(i as f32))));
    }
    // Exactly on a sample, up to the furthest, and where the memory begins again.
    for ago in 6..=300 {
        let read = line.finely(Wide([ago as f32, 306.0 - ago as f32]));
        assert_eq!(
            read.left.0,
            [line.ago(ago).left.0[0], line.ago(306 - ago).left.0[1]]
        );
    }
    let [a, b] = line.finely(Wide([100.5, 7.25])).right.0;
    assert!((a - wave(999.0 - 100.5)).abs() < 1e-4, "{a}");
    assert!((b - wave(999.0 - 7.25)).abs() < 1e-4, "{b}");
    for (samples, ago) in [(f32::NAN, 6), (-5.0, 6), (f32::INFINITY, 300)] {
        assert_eq!(line.finely(Wide::all(samples)).left, line.ago(ago).left);
    }
    // One voice forgets, and the other doesn't notice.
    let before = line.ago(50).left.0[1];
    line.clear(Which([true, false]));
    let [a, b] = line.finely(Wide::all(50.0)).left.0;
    assert_eq!((a, b), (0.0, before));
    // Shorter than what it looks at, it goes back the 6 it needs.
    let mut short = Line::<1>::new(1);
    for i in 0..20 {
        short.push(Stereo::both(Wide([i as f32])));
    }
    assert_eq!(short.finely(Wide([1.0])).left.0, [13.0]);
}

/// A recording of this tone, made at this rate.
fn recorded(hz: f64, rate: f64) -> Audio {
    let tone = |i: usize| (i as f64 * hz / rate * TAU).sin() as f32;
    Audio {
        rate: rate as f32,
        root: 60.0,
        beats: None,
        loops: None,
        sound: (0..60_000).map(|i| [tone(i), -tone(i)]).collect(),
    }
}

/// One second of it, read from somewhere inside. `speed` is how many of its samples each one goes on by.
fn read(audio: &Audio, speed: f64, count: usize) -> Vec<f32> {
    let reader = Reader::new();
    let one = |i: usize| reader.read(audio, 100.0 + i as f64 * speed, speed as f32)[0];
    (0..count).map(one).collect()
}

/// The strength of one tone in it, and of all the rest together, in dB. `turns` is how much of a cycle each sample is.
fn tone_and_rest(sound: &[f32], turns: f64) -> [f64; 2] {
    let long = sound.len() as f64;
    let (mut a, mut b) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        // It comes in and goes out gently, so that the ends don't count as something else.
        let fade = 1.0 - (TAU * (i as f64 + 0.5) / long).cos();
        let (sin, cos) = (i as f64 * turns * TAU).sin_cos();
        let x = *x as f64 * 2.0 / long * fade;
        (a, b) = (a + x * sin, b + x * cos);
    }
    let rest = sound.iter().enumerate().map(|(i, x)| {
        let (sin, cos) = (i as f64 * turns * TAU).sin_cos();
        (*x as f64 - a * sin - b * cos).powi(2)
    });
    let rest = (rest.sum::<f64>() / long * 2.0).sqrt();
    [db(a.hypot(b)), db(rest)]
}

#[test]
fn a_recording_at_another_rate_keeps_its_highs_and_gets_no_wrong_notes() {
    let speed = 44_100.0 / 48_000.0;
    for hz in [100.0, 1000.0, 10_000.0, 15_000.0] {
        let sound = read(&recorded(hz, 44_100.0), speed, 20_000);
        let [tone, rest] = tone_and_rest(&sound, hz / 48_000.0);
        assert!(tone.abs() < 0.1, "{hz} Hz comes out {tone:.2} dB louder");
        assert!(
            rest < -75.0,
            "with {hz} Hz there's something else, at {rest:.1} dB"
        );
    }
}

#[test]
fn what_is_too_high_to_play_is_taken_out() {
    // An octave up, 15,000 Hz would be 30,000, and would come back as 18,000.
    let high = recorded(15_000.0, 48_000.0);
    let back = read(&high, 2.0, 20_000);
    let loud = back.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / back.len() as f64;
    assert!(db((loud * 2.0).sqrt()) < -25.0);
    // Backwards is no different.
    let reader = Reader::new();
    for i in 0..100 {
        let at = 500.0 + i as f64 * 0.7;
        for speed in [1.3, 2.0, 7.0] {
            assert_eq!(
                reader.read(&high, at, -speed),
                reader.read(&high, at, speed)
            );
        }
    }
    // What isn't too high stays, at any speed up to four octaves.
    for speed in [1.5, 2.0, 5.0, 16.0] {
        let sound = read(&recorded(500.0, 48_000.0), speed, 3_500);
        let [tone, _] = tone_and_rest(&sound, 500.0 * speed / 48_000.0);
        assert!(
            tone.abs() < 0.3,
            "at a speed of {speed} it's {tone:.2} dB louder"
        );
    }
}

#[test]
fn a_recording_is_exact_on_its_own_samples_and_silent_outside_itself() {
    let mut audio = recorded(3100.0, 48_000.0);
    audio.sound = (0..1000).filter_map(|i| audio.sound.get(i)).collect();
    let reader = Reader::new();
    for i in 0..1000 {
        assert_eq!(Some(reader.read(&audio, i as f64, 1.0)), audio.sound.get(i));
    }
    for outside in [-1.0, -40.5, 1000.0, 1040.5, -1e12, 1e12, 1e300, f64::NAN] {
        assert_eq!(reader.read(&audio, outside, 1.0), [0.0; 2]);
    }
    // Round a loop of ten whole cycles it's one tone, however often it has been round, and just as exact.
    let tone = |at: f64| (at * 0.1 * TAU).sin() as f32;
    audio.sound = (0..1000)
        .map(|i| {
            [if (300..400).contains(&i) {
                tone(i as f64)
            } else {
                9.0
            }; 2]
        })
        .collect();
    for i in 0..5000 {
        let at = 312.0 + i as f64 / 10.0;
        let [left, right] = reader.read_round(&audio, at, 1.0, (300, 400));
        assert!(
            (left - tone(at)).abs() < 1e-3 && left == right,
            "at {at} it's {left}"
        );
    }
    // Even one that's shorter than what's read from.
    for i in 0..500 {
        let at = 322.0 + i as f64 / 5.0;
        let left = reader.read_round(&audio, at, 1.0, (310, 320))[0];
        assert!((left - tone(at)).abs() < 1e-3, "at {at} it's {left}");
    }
}

#[test]
fn a_recording_can_stay_at_its_edges_and_go_round_backwards() {
    let audio = |sound: Vec<f32>| Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: sound.into_iter().map(|x| [x, -x]).collect(),
    };
    let reader = Reader::new();
    // Nothing but 0.5, so staying at its edges it's 0.5 everywhere.
    let half = audio(vec![0.5; 40]);
    for at in [-1e300, -5.3, -0.5, 0.0, 7.25, 38.9, 39.0, 41.7, 1e12] {
        let [left, right] = reader.read_held(&half, at, 1.0);
        assert!(
            (left - 0.5).abs() < 0.01 && right == -left,
            "at {at} it's {left}"
        );
    }
    assert_eq!(reader.read_held(&half, f64::NAN, 1.0), [0.0; 2]);
    assert_eq!(reader.read_held(&audio(vec![]), 0.0, 1.0), [0.0; 2]);
    // Down through a loop, it's the same as up through the same recording turned round.
    let sound: Vec<f32> = (0..200).map(|i| (i as f32 * 12.9898).sin()).collect();
    let turned = audio(sound.iter().rev().copied().collect());
    let sound = audio(sound);
    for (from, to) in [(60, 130), (60, 61), (60, 67), (0, 200)] {
        for i in 0..3000 {
            let at = 20.0 + i as f64 * 0.17;
            let up = reader.read_round(&turned, at, 1.3, (200 - to, 200 - from));
            let down = reader.read_round(&sound, 199.0 - at, -1.3, (from, to));
            assert!((up[0] - down[0]).abs() < 1e-3, "{from} to {to}, at {at}");
        }
    }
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

#[test]
fn nothing_ticks_when_the_speed_slides() {
    // What's cut changes with the speed, and it may never change at once: that was heard as a tick 18 dB under a high tone.
    let noise = |i: u32| kit::engine::mix(5, i) as f32 / u32::MAX as f32 * 2.0 - 1.0;
    let audio = Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: (0..200).map(|i| [noise(i); 2]).collect(),
    };
    let reader = Reader::new();
    let mut speed = 0.9;
    while speed < 20.0 {
        let faster = speed * 1.0001;
        for i in 0..20 {
            let at = 60.0 + i as f64 * 3.37;
            let [a, b] = [speed, faster].map(|speed| reader.read(&audio, at, speed)[0]);
            assert!(
                (a - b).abs() < 1e-3,
                "from a speed of {speed} to {faster} it goes from {a} to {b}"
            );
        }
        speed = faster;
    }
}

#[test]
fn a_line_puts_away_what_is_tiny_and_leaves_the_rest() {
    // Shorter than a block, a little longer, and as long as several. It goes round many times.
    for longest in [1, 20, 30, 50, 200] {
        let mut line = Line::<2>::new(longest);
        for block in 0..50 {
            let x = |i: usize| {
                let size = [1e-25, 0.5, -1e-38, 1.0001e-20, 0.0, -1e-45, 3e-5][(block + i) % 7];
                Stereo {
                    left: Wide([size, 0.25]),
                    right: Wide([-0.125, size]),
                }
            };
            (0..BLOCK).for_each(|i| line.push(x(i)));
            line.settle();
            for ago in 0..BLOCK.min(longest + 1) {
                let went_in = x(BLOCK - 1 - ago);
                let wants = went_in.each(|_, x| x.map(|x| if x.abs() < 1e-20 { 0.0 } else { x }));
                assert_eq!(line.ago(ago), wants, "{longest}, {ago} ago");
            }
        }
    }
}

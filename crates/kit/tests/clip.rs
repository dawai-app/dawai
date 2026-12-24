//! Clipping, held to what it says it's for.
use kit::{Clip, Stereo, Which, Wide};
use std::f64::consts::{PI, TAU};

/// How strong this pitch is in one second of sound. A full tone is 1.
fn strength(sound: &[f32], hz: f64) -> f64 {
    let (mut a, mut b) = (0.0, 0.0);
    // Turned on by the same angle at each sample, which is far quicker than a new sine and cosine for each. Now and then
    // it starts from the right place again, so that rounding never adds up.
    let turn = hz / sound.len() as f64 * TAU;
    let (up, along) = turn.sin_cos();
    for (n, part) in sound.chunks(1000).enumerate() {
        let (mut sin, mut cos) = (n as f64 * 1000.0 * turn).sin_cos();
        for x in part {
            (a, b) = (a + *x as f64 * sin, b + *x as f64 * cos);
            (sin, cos) = (sin * along + cos * up, cos * along - sin * up);
        }
    }
    (a * a + b * b).sqrt() * 2.0 / sound.len() as f64
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-9).log10()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    Soft,
    Hard,
    Fold,
}
use How::*;
const ALL: [How; 3] = [Soft, Hard, Fold];

impl How {
    fn next<const V: usize>(self, clip: &mut Clip<V>, x: Stereo<V>) -> Stereo<V> {
        match self {
            Soft => clip.soft(x),
            Hard => clip.hard(x),
            Fold => clip.fold(x),
        }
    }

    /// The same curve, for each sample by itself.
    fn plain(self, x: f64) -> f64 {
        match self {
            Soft => {
                let u = (x / 1.875).clamp(-1.0, 1.0);
                (15.0 * u - 10.0 * u.powi(3) + 3.0 * u.powi(5)) / 8.0
            }
            Hard => x.clamp(-1.0, 1.0),
            Fold => x.sin(),
        }
    }
}

/// What comes out for this sound, the left side, once it has settled.
fn through(how: How, sound: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut clip = Clip::<1>::new();
    let out = sound.map(|x| how.next(&mut clip, Stereo::both(Wide([x]))).left.0[0]);
    out.collect()
}

/// A second of a sine, from a few samples before.
fn sine(hz: f64, rate: usize, loud: f64) -> impl Iterator<Item = f32> {
    (0..rate + 4).map(move |i| ((i as f64 * hz / rate as f64 * TAU).sin() * loud) as f32)
}

/// Something new at every sample, from -1 to 1.
fn noise(i: usize) -> f32 {
    kit::engine::mix(7, i as u32) as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// The loudest pitch below 12,000 Hz that isn't an overtone of the note, in dB beside the note.
fn wrong_note(sound: &[f32], hz: usize, rate: usize) -> f64 {
    let high = (2..200).map(|n| hz * n).filter(|high| *high > rate / 2);
    let back = high.map(|high| (high % rate).min(rate - high % rate));
    let back = back.filter(|back| *back < 12_000 && *back % hz != 0);
    let loud = back.map(|back| strength(sound, back as f64));
    db(loud.fold(0.0, f64::max) / strength(sound, hz as f64))
}

#[test]
fn high_notes_get_fewer_wrong_notes() {
    fewer_wrong_notes(&[48_000], &[12.0], &[2093]);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn high_notes_get_fewer_wrong_notes_in_full() {
    fewer_wrong_notes(&[48_000, 96_000], &[12.0, 24.0], &[1047, 2093, 4186]);
}

/// `cargo test -p kit --test clip high_notes -- --nocapture --include-ignored` shows the table.
fn fewer_wrong_notes(rates: &[usize], pushes: &[f64], notes: &[usize]) {
    for &rate in rates {
        for how in ALL {
            for &pushed in pushes {
                for &hz in notes {
                    let loud = 10f64.powf(pushed / 20.0);
                    let sound = || sine(hz as f64, rate, loud);
                    let plain = sound().map(|x| how.plain(x as f64) as f32);
                    let plain = wrong_note(&plain.skip(4).collect::<Vec<_>>(), hz, rate);
                    let ours = wrong_note(&through(how, sound())[4..], hz, rate);
                    println!(
                        "{how:?} by {pushed} dB, {hz} Hz at {rate}: plain {plain:.1}, this {ours:.1} dB"
                    );
                    // Below this it's rounding, and there's nothing to win.
                    assert!(ours < plain - 3.0 || ours < -95.0, "{how:?}: {ours:.1}");
                    if rate == 48_000 && pushed == 12.0 {
                        let most = match how {
                            // This curve isn't tanh, which the ticket's table was made with: that one has -98 at the first.
                            Soft => [-93.0, -60.0, -32.0],
                            Hard => [-55.0, -47.0, -29.0],
                            Fold => [-95.0, -94.0, -12.0],
                        };
                        let n = [1047, 2093, 4186].iter().position(|one| *one == hz);
                        assert!(ours < most[n.unwrap()], "{how:?} at {hz} Hz: {ours:.1} dB");
                    }
                }
            }
        }
    }
}

#[test]
fn a_quiet_sound_goes_through_as_it_came() {
    for rate in [48_000, 96_000] {
        for how in ALL {
            for hz in [100.0, 1000.0, 3000.0, 5000.0, 8000.0, 10_000.0] {
                let sound = through(how, sine(hz, rate, 0.05));
                let off = db(strength(&sound[4..], hz) / 0.05);
                assert!(
                    off.abs() < 0.5,
                    "{how:?}: {hz} Hz is {off:.2} dB out at {rate}"
                );
            }
        }
    }
}

#[test]
fn it_never_goes_past_the_top() {
    let sounds: [(&str, fn(usize) -> f32); 4] = [
        ("a loud tone", |i| (i as f32 * 0.31).sin() * 40.0),
        ("noise", |i| noise(i) * 5.0),
        ("jumps", |i| if i / 7 % 2 == 0 { 3.0 } else { -3.0 }),
        ("one side to the other", |i| {
            if i % 2 == 0 { 1000.0 } else { -1000.0 }
        }),
    ];
    for how in ALL {
        for (what, sound) in sounds {
            let most = through(how, (0..20_000).map(sound));
            let most = most.iter().map(|x| x.abs()).fold(0.0, f32::max);
            assert!(most <= 1.0, "{how:?} reaches {most} with {what}");
        }
        // And it does get there.
        let most = through(how, (0..2000).map(|i| (i as f32 * 0.01).sin() * 4.0));
        assert!(most.iter().any(|x| *x > 0.99), "{how:?}");
    }
}

#[test]
fn it_is_the_average_of_its_curve() {
    // Rising evenly. What comes out is the curve between the two samples before the last one, added up here in a thousand
    // small steps. The larger steps go all over the curve. The smallest go 0.03 in all, so they also start where a curve turns
    // from one part to the next, and where the soft one bends most: that's where rounding could do harm.
    for how in ALL {
        let ways = [
            (-2.6, 1e-5),
            (-1.89, 1e-5),
            (-1.01, 1e-5),
            (-0.01, 1e-5),
            (-2.6, 1e-3),
            (-2.6, 0.03),
            (-2.6, 0.7),
        ];
        for (start, each) in ways {
            let sound = |i: usize| start + i as f64 * each;
            let many = (5.2 / each).min(3000.0) as usize;
            let out = through(how, (0..many).map(|i| sound(i) as f32));
            for i in (6..many).step_by(1 + many / 100) {
                // Rising evenly, so making it brighter changes nothing.
                let (a, b) = (sound(i - 2), sound(i - 1));
                let small = (0..1000).map(|k| how.plain(a + (b - a) * (k as f64 + 0.5) / 1000.0));
                let wants = small.sum::<f64>() / 1000.0;
                let far = (out[i] as f64 - wants).abs();
                assert!(
                    far < 2e-4,
                    "{how:?} is {far} out at {a}, going up by {each}"
                );
            }
        }
    }
}

#[test]
fn a_steady_sound_is_the_curve_itself() {
    for how in ALL {
        for x in [-3.0, -1.0, -0.4, 0.0, 0.25, 0.999, 1.0, 1.5, 1.875, 20.0] {
            let out = through(how, (0..20).map(|_| x as f32));
            let wants = how.plain(x);
            let is = out[19] as f64;
            assert!(
                (is - wants).abs() < 2e-5,
                "{how:?} gives {is} for {x}, not {wants}"
            );
        }
    }
}

#[test]
fn folding_comes_back_down() {
    let at = |x: f64| through(Fold, (0..20).map(|_| x as f32))[19];
    assert!(at(PI / 2.0) > 0.9999);
    assert!(at(PI).abs() < 1e-4);
    assert!(at(PI * 1.5) < -0.9999);
}

#[test]
fn silence_stays_silence_and_down_is_the_same_as_up() {
    for how in ALL {
        assert!(
            through(how, (0..1000).map(|_| 0.0))
                .iter()
                .all(|x| *x == 0.0)
        );
        let up = through(how, (0..5000).map(|i| noise(i) * 4.0));
        let down = through(how, (0..5000).map(|i| noise(i) * -4.0));
        // Folding goes by the sine of whole turns, which rounds a little differently on either side of 0.
        let most = if how == Fold { 4e-6 } else { 0.0 };
        let apart = up.iter().zip(&down).map(|(a, b)| (a + b).abs());
        let apart = apart.fold(0.0, f32::max);
        assert!(apart <= most, "{how:?} is {apart} apart");
    }
}

#[test]
fn each_voice_and_each_side_is_its_own() {
    let sound = |v: usize, i: usize| noise(i * 16 + v) * (v as f32 + 0.5);
    for how in ALL {
        let mut all = Clip::<8>::new();
        let mut alone: Vec<Clip<1>> = (0..16).map(|_| Clip::new()).collect();
        for i in 0..1000 {
            if i == 500 {
                // One voice forgets, and the others don't notice.
                all.clear(Which(std::array::from_fn(|v| v == 3)));
                for side in [3, 11] {
                    alone[side] = Clip::new();
                }
            }
            let out = how.next(
                &mut all,
                Stereo {
                    left: Wide(std::array::from_fn(|v| sound(v, i))),
                    right: Wide(std::array::from_fn(|v| sound(v + 8, i))),
                },
            );
            for (n, clip) in alone.iter_mut().enumerate() {
                let one = how.next(clip, Stereo::both(Wide([sound(n, i)]))).left.0[0];
                let side = if n < 8 { out.left } else { out.right };
                assert_eq!(side.0[n % 8], one, "{how:?}, {n}");
            }
        }
    }
}

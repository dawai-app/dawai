//! The sine, the triangle and the square, each held to what it says it's for.
use kit::{SampleRate, Which, Wide};
use std::f64::consts::{PI, TAU};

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
    20.0 * x.max(1e-9).log10()
}

fn mean(sound: &[f32]) -> f64 {
    sound.iter().map(|x| *x as f64).sum::<f64>() / sound.len() as f64
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    Sine,
    Triangle,
    Square,
    Saw,
}
use Shape::*;

/// Any of them, with a width that only the square looks at. The saw can't be pushed.
enum Wave<const V: usize> {
    Sine(kit::Sine<V>),
    Triangle(kit::Triangle<V>),
    Square(kit::Square<V>),
    Saw(kit::Saw<V>),
}

impl<const V: usize> Wave<V> {
    fn new(shape: Shape, rate: usize) -> Self {
        let rate = SampleRate(rate as f32);
        match shape {
            Sine => Wave::Sine(kit::Sine::new(rate)),
            Triangle => Wave::Triangle(kit::Triangle::new(rate)),
            Square => Wave::Square(kit::Square::new(rate)),
            Saw => Wave::Saw(kit::Saw::new(rate)),
        }
    }

    fn begin(&mut self, which: Which<V>, turn: Wide<V>) {
        match self {
            Wave::Sine(wave) => wave.begin(which, turn),
            Wave::Triangle(wave) => wave.begin(which, turn),
            Wave::Square(wave) => wave.begin(which, turn),
            Wave::Saw(wave) => wave.begin(which, turn),
        }
    }

    fn next(&mut self, hz: f32, width: f32, ahead: f32) -> [f32; V] {
        let hz = Wide::all(hz);
        match self {
            Wave::Sine(wave) => wave.next(hz, ahead).0,
            Wave::Triangle(wave) => wave.next(hz, ahead).0,
            Wave::Square(wave) => wave.next(hz, width, ahead).0,
            Wave::Saw(wave) => wave.next(hz).0,
        }
    }
}

/// One second of it, once it has settled. `moves` gives the width and how far it's pushed, at each sample.
fn second(shape: Shape, hz: f32, rate: usize, moves: impl Fn(usize) -> [f32; 2]) -> Vec<f32> {
    let mut wave = Wave::<1>::new(shape, rate);
    let mut next = |i: usize| {
        let [width, ahead] = moves(i);
        wave.next(hz, width, ahead)[0]
    };
    (0..rate + 4).map(&mut next).skip(4).collect()
}

fn still(shape: Shape, hz: f32, rate: usize) -> Vec<f32> {
    second(shape, hz, rate, |_| [0.5, 0.0])
}

/// The loudest of what comes back below 12,000 Hz from overtones that are too high, in dB beside its lowest tone.
fn wrong_notes(shape: Shape, hz: usize, rate: usize) -> f64 {
    let sound = still(shape, hz as f32, rate);
    let lowest = strength(&sound, hz as f64);
    let high = (2..120).map(|n| hz * n).filter(|high| *high > rate / 2);
    let back = high.map(|high| (high % rate).min(rate - high % rate));
    let back = back.filter(|back| *back < 12_000 && *back % hz != 0);
    let loud = back.map(|back| db(strength(&sound, back as f64) / lowest));
    loud.fold(-200.0, f64::max)
}

#[test]
fn high_notes_have_almost_nothing_where_nothing_should_be() {
    high_notes(48_000);
}

#[test]
fn high_notes_are_as_clean_at_twice_the_rate() {
    high_notes(96_000);
}

/// `cargo test -p kit --test waves high_notes -- --nocapture` shows all the numbers.
fn high_notes(rate: usize) {
    for hz in [1047, 2093, 4186] {
        let of = |shape| wrong_notes(shape, hz, rate);
        let [sine, triangle, square, saw] = [Sine, Triangle, Square, Saw].map(of);
        println!(
            "{hz} Hz at {rate}: sine {sine:.1}, triangle {triangle:.1}, square {square:.1}, saw {saw:.1} dB"
        );
        assert!(sine < -95.0, "a sine at {hz} Hz has {sine:.1} dB");
        assert!(triangle < -80.0, "a triangle at {hz} has {triangle:.1} dB");
        assert!(square < -58.0, "a square at {hz} Hz has {square:.1} dB");
    }
}

/// How much of a pitch is left after a jump or a corner has been smoothed, by sums: what the curve over four samples takes,
/// and what looking one sample to either side gives back.
fn smoothed(hz: f64, rate: usize) -> f64 {
    let turn = PI * hz / rate as f64;
    (turn.sin() / turn).powi(4) * (4.0 - (2.0 * turn).cos()) / 3.0
}

#[test]
fn each_has_the_overtones_it_should() {
    for rate in [48_000, 96_000] {
        for hz in [220.0, 2093.0] {
            for n in 1..=5 {
                let odd = n % 2 == 1;
                let n = n as f64;
                // A square's are 1, a third, a fifth. A triangle's are those squared. A sine has none.
                let wants = [
                    (Sine, if n == 1.0 { 1.0 } else { 0.0 }),
                    (Triangle, if odd { 8.0 / (PI * n).powi(2) } else { 0.0 }),
                    (Square, if odd { 4.0 / (PI * n) } else { 0.0 }),
                ];
                for (shape, wants) in wants {
                    let is = strength(&still(shape, hz as f32, rate), hz * n);
                    let curve = if shape == Sine {
                        1.0
                    } else {
                        smoothed(hz * n, rate)
                    };
                    match wants > 0.0 {
                        true => {
                            let off = db(is / (wants * curve));
                            assert!(off.abs() < 0.05, "{shape:?} {n} is {off:.2} dB out at {hz}");
                        }
                        false => assert!(is < 1e-3, "{shape:?} has overtone {n} at {hz}: {is}"),
                    }
                }
            }
        }
    }
}

#[test]
fn they_start_together_and_a_square_is_high_first() {
    // Slow enough that a sample's difference is nothing.
    let [sine, triangle, square] = [Sine, Triangle, Square].map(|shape| {
        let sound = still(shape, 10.0, 48_000);
        [0.05, 0.25, 0.45, 0.75].map(|turn: f32| sound[(turn * 4800.0) as usize])
    });
    let near = |is: [f32; 4], wants: [f32; 4]| {
        let far = is.iter().zip(wants).map(|(a, b)| (a - b).abs());
        assert!(far.fold(0.0, f32::max) < 0.01, "{is:?} isn't {wants:?}");
    };
    near(sine, [0.309, 1.0, 0.309, -1.0]);
    near(triangle, [0.2, 1.0, 0.2, -1.0]);
    near(square, [1.0, 1.0, 1.0, -1.0]);
}

#[test]
fn none_leans_to_one_side_and_a_narrow_square_reaches_as_far_as_it_says() {
    for (rate, hz) in [
        (48_000, 100.0),
        (48_000, 1047.0),
        (96_000, 100.0),
        (96_000, 1047.0),
    ] {
        for shape in [Sine, Triangle] {
            let lean = mean(&still(shape, hz, rate));
            assert!(lean.abs() < 1e-3, "{shape:?} leans {lean} at {rate}");
        }
        for width in [0.01, 0.05, 0.3, 0.5, 0.9, 0.99] {
            let sound = second(Square, hz, rate, |_| [width, 0.0]);
            let lean = mean(&sound);
            assert!(lean.abs() < 1e-3, "at {width} it leans {lean}");
            let most = sound.iter().cloned().fold(f32::MIN, f32::max);
            let least = sound.iter().cloned().fold(f32::MAX, f32::min);
            // One corner goes up to 0.08 past its level. With under four samples between two, both do so in the same place.
            let narrow = width.min(1.0 - width) * rate as f32 / hz;
            let past = if narrow < 4.0 { 0.16 } else { 0.08 };
            assert!(most < 2.0 - 2.0 * width + past, "{most} at {width}");
            assert!(least > -2.0 * width - past, "{least} at {width}");
            // A pulse of a few samples is rounded off. A longer one is all there.
            if narrow > 6.0 {
                assert!(most > 2.0 - 2.0 * width - 0.01, "{most} at {width}");
                assert!(least < -2.0 * width + 0.01, "{least} at {width}");
            }
        }
    }
}

/// How much is left in the very highest pitches, where a click would be heard and a smooth wave has little.
fn highest(sound: &[f32]) -> f64 {
    let mut last = [0.0; 4];
    let mut all = 0.0;
    for x in sound {
        let x = *x as f64;
        let [a, b, c, d] = last;
        all += (x - 4.0 * a + 6.0 * b - 4.0 * c + d).powi(2);
        last = [x, a, b, c];
    }
    (all / sound.len() as f64).sqrt()
}

/// How much of a second of sound isn't at a multiple of this pitch, in dB beside all of it.
fn between(sound: &[f32], hz: usize) -> f64 {
    let all = sound.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / sound.len() as f64;
    let tones = (1..).map(|n| n * hz).take_while(|at| *at < sound.len() / 2);
    let right: f64 = tones
        .map(|at| strength(sound, at as f64).powi(2) / 2.0)
        .sum();
    db(((all - right - mean(sound).powi(2)).abs() / all).sqrt())
}

#[test]
fn a_squares_width_can_move_at_every_sample() {
    let hz = 261.0;
    let largest_step = |sound: &[f32]| {
        let steps = sound.windows(2).map(|x| (x[1] - x[0]).abs());
        steps.fold(0.0, f32::max)
    };
    for rate in [48_000, 96_000] {
        let width = |sweeps: f32| {
            move |i: usize| 0.5 + 0.45 * (i as f32 * sweeps / rate as f32).fract().sin_turn()
        };
        let quiet = still(Square, hz, rate);
        let slowly = second(Square, hz, rate, |i| [width(37.0)(i), 0.0]);
        let [step, most] = [&slowly, &quiet].map(|x| largest_step(x));
        assert!(
            step < most * 1.05,
            "moved slowly it jumps by {step} at {rate}"
        );
        let louder = db(highest(&slowly) / highest(&quiet));
        assert!(
            louder < 1.0,
            "moved slowly its highs are {louder:.1} dB up at {rate}"
        );

        // Four times as fast as the tone itself, an edge can stand still and then cross within one sample. There it's a
        // whole jump of 2, which comes out as 2.67 at most, and its two levels move by 0.16 as well.
        let moves = width(4.0 * hz);
        let quickly = second(Square, hz, rate, |i| [moves(i), 0.0]);
        let step = largest_step(&quickly);
        assert!(
            step < 2.67 + 0.16,
            "moved quickly it jumps by {step} at {rate}"
        );
        // All of it repeats with the tone, so what's between the tone's multiples is wrong.
        let plain: Vec<f32> = (0..rate)
            .map(|i| {
                let turn = (i as f64 * hz as f64 / rate as f64).fract() as f32;
                let width = moves(i);
                if turn < width {
                    2.0 - 2.0 * width
                } else {
                    -2.0 * width
                }
            })
            .collect();
        let [ours, plain] = [&quickly, &plain].map(|x| between(x, hz as usize));
        assert!(
            ours < plain - 15.0,
            "moved quickly it has {ours:.1} dB of wrong notes, and a plain one {plain:.1}, at {rate}"
        );
        for sound in [slowly, quickly] {
            assert!(sound.iter().all(|x| x.abs() < 2.1));
        }
    }
}

trait SinTurn {
    fn sin_turn(self) -> f32;
}
impl SinTurn for f32 {
    fn sin_turn(self) -> f32 {
        Wide([self]).sin_turn().0[0]
    }
}

/// Pushed as strongly as four turns, by a sine at 100 Hz.
fn pushed(i: usize, rate: usize) -> f32 {
    let long = rate / 100;
    4.0 * ((i % long) as f32 / long as f32).sin_turn()
}

#[test]
fn pushed_hard_each_stays_in_tune() {
    let shapes = [Sine, Triangle, Square];
    for (rate, shape) in [48_000, 96_000]
        .into_iter()
        .flat_map(|rate| shapes.map(|shape| (rate, shape)))
    {
        let hz = 233.0;
        let plain = second(shape, hz, rate, |_| [0.5, 0.0]);
        let moved = second(shape, hz, rate, |i| [0.5, pushed(i, rate)]);
        // Wherever the push is 0, it has to be where it would have been without. If its pitch had moved, it would be somewhere
        // else by the end of a second.
        let late = if shape == Sine { 0 } else { 1 };
        let at = |n: usize| n * rate / 200 + rate / 100 - 4 + late;
        let far: Vec<f32> = (0..190)
            .map(|n| (plain[at(n)] - moved[at(n)]).abs())
            .collect();
        let far = far.iter().sum::<f32>() / far.len() as f32;
        // Between two samples the push itself goes on by up to a twentieth of a turn, so an edge can be on either side.
        let allowed = match shape {
            Sine => 1e-3,
            Triangle => 0.05,
            _ => 0.25,
        };
        assert!(
            far < allowed,
            "{shape:?} is {far} away on average at {rate}"
        );
        assert!(moved.iter().all(|x| x.abs() < 1.2), "{shape:?}");
    }
}

#[test]
fn a_sine_pushed_hard_has_no_wrong_notes() {
    // Its tones are 100 Hz apart, and with four turns of push they're within 3,500 Hz of it. Rounding is all that's left above.
    let sound = second(Sine, 1001.0, 48_000, |i| [0.5, pushed(i, 48_000)]);
    let all = sound.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / 48_000.0;
    let (mut below, mut above) = (0.0, 0f64);
    for n in -100..230 {
        let hz = (1001.0 + 100.0 * n as f64).abs();
        let is = strength(&sound, hz);
        match hz < 6000.0 {
            true => below += is * is / 2.0,
            false => above = above.max(is),
        }
    }
    assert!(db(above) < -85.0, "{:.1} dB above it", db(above));
    let rest = (all - below).abs() / all;
    assert!(rest < 1e-4, "{rest} of it is somewhere else");
}

#[test]
fn one_voice_begins_and_the_others_go_on() {
    for shape in [Sine, Triangle, Square] {
        let at = |wave: &mut Wave<2>| wave.next(700.0, 0.3, 0.7);
        let (mut one, mut other) = (Wave::<2>::new(shape, 48_000), Wave::<2>::new(shape, 48_000));
        for _ in 0..100 {
            at(&mut one);
            at(&mut other);
        }
        one.begin(Which([true, false]), Wide::all(0.4));
        let mut fresh = Wave::<2>::new(shape, 48_000);
        fresh.begin(Which::ALL, Wide::all(0.4));
        // Pushed all along is the same as begun further on. So the push at its first sample isn't taken for a leap.
        let mut further = Wave::<2>::new(shape, 48_000);
        further.begin(Which::ALL, Wide::all(1.1));
        for _ in 0..100 {
            let [begun, went_on] = at(&mut one);
            assert_eq!(went_on, at(&mut other)[1], "{shape:?}");
            assert_eq!(begun, at(&mut fresh)[0], "{shape:?}");
            let plain = further.next(700.0, 0.3, 0.0)[0];
            assert!(
                (begun - plain).abs() < 1e-3,
                "{shape:?}: {begun} and {plain}"
            );
        }
    }
}

#[test]
fn eight_voices_are_eight_times_one() {
    let hz: [f32; 8] = std::array::from_fn(|v| 50.0 * 2.3f32.powi(v as i32));
    let rate = SampleRate(48_000.0);
    let (mut sine, mut triangle, mut square) = (
        kit::Sine::new(rate),
        kit::Triangle::new(rate),
        kit::Square::new(rate),
    );
    let mut alone: Vec<_> = hz
        .iter()
        .map(|_| {
            (
                kit::Sine::<1>::new(rate),
                kit::Triangle::<1>::new(rate),
                kit::Square::<1>::new(rate),
            )
        })
        .collect();
    for i in 0..2000 {
        let ahead = (i as f32 * 0.01).sin();
        let sine = sine.next(Wide(hz), ahead).0;
        let triangle = triangle.next(Wide(hz), ahead).0;
        let square = square.next(Wide(hz), 0.3, ahead).0;
        for (v, (a, b, c)) in alone.iter_mut().enumerate() {
            let hz = Wide([hz[v]]);
            assert_eq!(sine[v], a.next(hz, ahead).0[0]);
            assert_eq!(triangle[v], b.next(hz, ahead).0[0]);
            assert_eq!(square[v], c.next(hz, 0.3, ahead).0[0]);
        }
    }
}

#[test]
fn what_is_too_high_or_has_no_width_is_silent() {
    for shape in [Sine, Triangle, Square] {
        let mut wave = Wave::<1>::new(shape, 48_000);
        wave.begin(Which::ALL, Wide::all(0.3));
        assert!(
            (0..1000).all(|_| wave.next(30_000.0, 0.5, 0.0) == [0.0]),
            "{shape:?}"
        );
    }
    // Below 0 is 0, and past 1 is 1.
    for width in [0.0, 1.0, -0.5, 1.5] {
        let sound = second(Square, 440.0, 48_000, |_| [width, 0.0]);
        assert!(sound.iter().all(|x| x.abs() < 1e-5), "a width of {width}");
    }
}

#[test]
fn the_quick_sine_is_right_for_any_number_of_turns() {
    for i in -40_000..40_000 {
        let turns = i as f32 / 10_000.0;
        let is = turns.sin_turn() as f64;
        let wants = (turns as f64 * TAU).sin();
        assert!(
            (is - wants).abs() < 5e-6,
            "{is} at {turns}, and not {wants}"
        );
    }
}

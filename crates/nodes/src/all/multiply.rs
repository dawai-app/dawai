use kit::*;

node! {
    id: "multiply", name: "Multiply",
    about: "Multiplies the sound by a number that anything can move. For ring modulation, set amount to 0 % and let another sound move it by 100 %.",
    takes: [sound],
    gives: Sound,
    settings: {
        amount: Percent(-100.0..100.0) fast = 100.0, "At 100 % the sound is as it came, at 0 % it's silent, and at -100 % it's upside down.";
    }
    // At 100 there's no room to go up, so a sound that only pushes up would change nothing in the shared tests.
    test_with: { amount: 50.0 }
}

pub struct State<const V: usize>;

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            io.sound[i] = io.sound[i] * (set.amount.at(i) / 100.0);
        }
    }
}

/// A tone at this pitch, at a time in seconds.
#[cfg(test)]
fn sine(t: f64, hz: f64) -> f32 {
    (t * hz * std::f64::consts::TAU).sin() as f32
}

/// Two tones that aren't alike, one on each side.
#[cfg(test)]
fn both_sides(t: f64) -> [f32; 2] {
    [0.9 * sine(t, 1000.0), 0.4 * sine(t, 370.0)]
}

#[test]
fn amount_says_how_much_of_the_sound_comes_out_and_which_way_up() {
    let node = Try::node("multiply").stereo(both_sides);
    for (amount, by) in [(100.0, 1.0), (0.0, 0.0), (-100.0, -1.0), (50.0, 0.5)] {
        let heard = node.set("amount", amount).play(1.0);
        for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
            let [was_left, was_right] = both_sides(i as f64 / 48_000.0);
            assert_eq!(
                (*left, *right),
                (was_left * by, was_right * by),
                "{amount} % at sample {i}"
            );
        }
    }
}

#[test]
fn moved_by_a_sound_it_multiplies_the_two_at_every_sample() {
    for rate in [48_000.0, 96_000.0] {
        let node = Try::node("multiply").rate(rate).stereo(both_sides);
        let node = node.set("amount", 0.0);
        let heard = node.moves("amount", 100.0, |t| sine(t, 300.0)).play(1.0);
        for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
            let t = i as f64 / rate;
            let [was_left, was_right] = both_sides(t);
            let by = sine(t, 300.0);
            assert!(
                (left - was_left * by).abs() < 1e-6 && (right - was_right * by).abs() < 1e-6,
                "{left} and {right} at sample {i}, {rate} a second"
            );
        }
    }
}

#[test]
fn it_never_comes_out_louder_than_it_came_in() {
    let node = Try::node("multiply").sound(0.5).set("amount", 0.0);
    let node = node.moves("amount", 200.0, |t| sine(t, 300.0));
    let heard = node.play(1.0);
    assert!(heard.sound.iter().all(|x| x.abs() <= 0.5));
    // It did get all the way there, both ways.
    assert!(heard.sound.contains(&0.5) && heard.sound.contains(&-0.5));
}

#[test]
fn changes_without_a_click() {
    // A low, loud tone, so a click has nothing to hide behind. It's at its loudest at beat 1.01, on sample 24,240.
    let tone = |t: f64| ((t * 50.0).fract() as f32 * TAU).sin();
    let track = Try::node("multiply").wave(tone).set("amount", 100.0);
    let heard = track.then(1.01, "amount", -100.0).play(2.0);
    // It slides over 5 ms, so no sample is more than 0.015 from the last. A cut would jump by 2.
    let furthest = heard
        .sound
        .windows(2)
        .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()));
    assert!(furthest < 0.018, "it jumped by {furthest}");
    // It was at the tone's top, or a click could hide: halfway there, it's already far from where it was.
    let still = track.play(2.0);
    let moved = (heard.sound[24_360] - still.sound[24_360]).abs();
    assert!(moved > 0.15, "it hardly changed: {moved}");
}

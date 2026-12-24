use kit::*;

choices!(Wave: Sine, Triangle, Square);

node! {
    id: "tone", name: "Tone",
    about: "A plain tone at the pitch of the note: a sine, a triangle, or a square whose width can move. For FM, connect one tone to the phase of another.",
    takes: [notes],
    gives: Sound,
    settings: {
        wave:  Choice(Wave) = Wave::Sine, "The shape of each cycle.";
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note. Parts of a semitone work too, for a fine detune: 0.1 st is 10 cents.";
        width: Percent(5.0..95.0) fast = 50.0, "The pulse width: how much of each cycle a square is up. It changes nothing on the other two.";
        phase: Percent(-400.0..400.0) fast = 0.0, "Pushes it ahead in its cycle. 100 % is one whole cycle. Connect another tone here for FM that stays in tune.";
        level: Level(-60.0..6.0) fast = -6.0, "How loud it is.";
    }
    test_with: { wave: Wave::Square }
}

pub struct State<const V: usize> {
    sine: Sine<V>,
    triangle: Triangle<V>,
    square: Square<V>,
    /// The wave that ran last.
    wave: Wave,
    /// How far through its cycle each voice is, without what `phase` pushes it. Each wave counts this for itself, but
    /// only the chosen one runs.
    turn: Wide<V>,
    /// One sample's length in seconds.
    each: f32,
    /// Voices that haven't played since they were cleared.
    new: Which<V>,
}

impl<const V: usize> State<V> {
    /// Every voice goes to this place in its cycle, after silence.
    fn begin(&mut self, which: Which<V>, turn: Wide<V>) {
        self.sine.begin(which, turn);
        self.triangle.begin(which, turn);
        self.square.begin(which, turn);
    }

    fn next(&mut self, wave: Wave, hz: Wide<V>, width: Wide<V>, ahead: Wide<V>) -> Wide<V> {
        match wave {
            Wave::Sine => self.sine.next(hz, ahead),
            Wave::Triangle => self.triangle.next(hz, ahead),
            Wave::Square => self.square.next(hz, width, ahead),
        }
    }
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            sine: Sine::new(rate),
            triangle: Triangle::new(rate),
            square: Square::new(rate),
            wave: Wave::Sine,
            turn: Wide::ZERO,
            each: 1.0 / rate.0,
            new: Which::ALL,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            let hz = (io.note.pitch.at(i) + set.tune.at(i)).to_hz();
            let width = set.width.at(i) / 100.0;
            let ahead = set.phase.at(i) / 100.0;
            // As the waves count it.
            let step = (hz * self.each).max(1e-7).min(0.5);
            // Only the chosen wave runs, because all three would cost far more. So one that's newly chosen starts two
            // samples back and runs up to here unheard: the triangle and the square look at the two samples before.
            let wave = set.wave.at(i);
            if wave != self.wave {
                self.wave = wave;
                self.begin(Which::ALL, self.turn - step * 2.0);
                for _ in 0..2 {
                    self.next(wave, hz, width, ahead);
                }
            }
            // A note begins at the start of the cycle, so that two tones that shape each other sound the same on every
            // note. Outside a Notes box it carries on through a new note.
            if i == 0 {
                self.begin(self.new, Wide::ZERO);
                self.turn.clear(self.new);
                self.new = Which::NONE;
            }
            self.turn = (self.turn + step).fract();
            let sound = self.next(wave, hz, width, ahead);
            io.sound[i] = Stereo::both(sound * set.level.at(i));
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.new = self.new.or(which);
    }
}

/// How loud one pitch is in this: a full sine gives 1.
#[cfg(test)]
fn at(sound: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, x) in sound.iter().enumerate() {
        let turn = n as f64 * hz / 48_000.0 * f64::from(TAU);
        re += f64::from(*x) * turn.cos();
        im += f64::from(*x) * turn.sin();
    }
    2.0 * f64::hypot(re, im) / sound.len() as f64
}

/// One second of a sine at A2, 220 Hz, with another sine at the same pitch connected to `phase`. It's a whole number of
/// cycles.
#[cfg(test)]
fn shaped_by_itself(amount: f32) -> Vec<f32> {
    let sine = |t: f64| (t * 220.0 * f64::from(TAU)).sin() as f32;
    let tone = Try::node("tone").set("wave", Wave::Sine);
    let tone = tone.note(57.0, 8.0).moves("phase", amount, sine);
    tone.play(2.2).sound[4_800..52_800].to_vec()
}

#[test]
fn plays_the_note_with_each_wave_and_tune_moves_it() {
    for wave in [Wave::Sine, Wave::Triangle, Wave::Square] {
        let hz = |tone: Try| tone.set("wave", wave).play(1.0).hz(0.0, 1.0);
        let tone = Try::node("tone");
        assert_near(hz(tone.note(69.0, 4.0)) / 440.0, 1.0);
        assert_near(hz(tone.note(69.0, 4.0).set("tune", 12.0)) / 880.0, 1.0);
        assert_near(hz(tone.note(45.0, 4.0).set("tune", 7.0)) / 164.81, 1.0);
        assert_near(hz(tone.note(69.0, 4.0).rate(96_000.0)) / 440.0, 1.0);
        assert_near(
            hz(tone.note(69.0, 4.0).set("tune", -12.0).rate(96_000.0)) / 220.0,
            1.0,
        );
    }
}

#[test]
fn each_wave_starts_at_the_start_of_its_cycle() {
    // An eighth, three eighths, five eighths and seven eighths of the way through the first cycle of 220 Hz.
    let want = [
        (Wave::Sine, [0.707, 0.707, -0.707, -0.707], 0),
        (Wave::Triangle, [0.5, 0.5, -0.5, -0.5], 1),
        (Wave::Square, [1.0, 1.0, -1.0, -1.0], 1),
    ];
    for (wave, want, late) in want {
        let tone = Try::node("tone").set("wave", wave).set("level", 0.0);
        let heard = tone.note(57.0, 4.0).play(0.02).sound;
        for (eighth, want) in [1, 3, 5, 7].into_iter().zip(want) {
            let sample = (eighth as f64 * 48_000.0 / 220.0 / 8.0).round() as usize - 1 + late;
            let x: f32 = heard[sample];
            assert!(
                (x - want).abs() < 0.05,
                "{x}, not {want}, at sample {sample}"
            );
        }
    }
}

#[test]
fn phase_is_in_whole_cycles() {
    let tone = Try::node("tone").set("wave", Wave::Sine).set("level", 0.0);
    let first = |phase: f32| tone.set("phase", phase).play(0.01).sound[0];
    assert_near(first(25.0), 1.0);
    assert_near(first(-25.0), -1.0);
    assert_near(first(100.0), first(0.0));
    assert_near(first(-300.0), first(0.0));
}

#[test]
fn a_sine_at_its_own_pitch_on_phase_leaves_the_pitch_where_it_was() {
    for amount in [5.0, 25.0, 100.0] {
        let sound = shaped_by_itself(amount);
        let all = sound.iter().map(|x| f64::from(x * x)).sum::<f64>() / sound.len() as f64;
        let level = sound.iter().map(|x| f64::from(*x)).sum::<f64>() / sound.len() as f64;
        // Everything in it is a whole number of times 220 Hz. Off pitch, it wouldn't be.
        let of_220: f64 = (1..=40)
            .map(|n| at(&sound, 220.0 * n as f64).powi(2) / 2.0)
            .sum();
        let part = (of_220 + level * level) / all;
        assert!(part > 0.999, "only {part} of it at ±{amount} %");
    }
}

#[test]
fn wherever_the_push_is_0_it_is_where_it_would_be_without() {
    // A sine at the note's own 220 Hz is 0 every 1,200 samples. It stands an eighth of a cycle on all along, so that the
    // samples looked at are away from the square's edges and the triangle's corners.
    let sine = |t: f64| (t * 220.0 * f64::from(TAU)).sin() as f32;
    for (wave, late) in [(Wave::Sine, 0), (Wave::Triangle, 1), (Wave::Square, 1)] {
        let tone = Try::node("tone").set("wave", wave).set("phase", 12.0);
        let tone = tone.set("level", 0.0).note(57.0, 8.0);
        let plain = tone.play(2.0).sound;
        for amount in [25.0, 100.0] {
            let pushed = tone.moves("phase", amount, sine).play(2.0).sound;
            for n in (1..40).map(|k| k * 1200 + late) {
                let (x, want) = (pushed[n], plain[n]);
                assert!(
                    (x - want).abs() < 0.01,
                    "{wave:?} at ±{amount} %: {x}, not {want}, at sample {n}"
                );
            }
        }
    }
}

#[test]
fn moved_a_little_it_adds_pitches_a_sine_has_not() {
    assert!(at(&shaped_by_itself(0.0), 440.0) < 0.001);
    assert!(at(&shaped_by_itself(5.0), 440.0) > 0.05);
}

#[test]
fn width_is_how_much_of_each_cycle_a_square_is_up() {
    for (width, up) in [(25.0, 0.25), (75.0, 0.75), (5.0, 0.05)] {
        let square = Try::node("tone").set("width", width).set("level", 0.0);
        let sound = square.note(57.0, 8.0).play(2.0).sound;
        // Halfway between its top and its bottom, which move so that it stays 0 on average.
        let middle = 1.0 - 2.0 * up;
        // Its first cycle, well away from the two edges.
        let cycle = 48_000.0 / 220.0;
        let flat = |part: f32| sound[(part * cycle) as usize];
        assert_near(flat(up / 2.0), 2.0 - 2.0 * up);
        assert_near(flat((1.0 + up) / 2.0), -2.0 * up);
        let part = sound.iter().filter(|x| **x > middle).count() as f32 / sound.len() as f32;
        assert_near(part, up);
    }
}

#[test]
fn width_changes_nothing_on_a_sine_or_a_triangle() {
    for wave in [Wave::Sine, Wave::Triangle] {
        let tone = Try::node("tone").set("wave", wave);
        let sound = |width: f32| tone.set("width", width).play(0.5).sound;
        assert_eq!(sound(5.0), sound(95.0));
    }
}

#[test]
fn a_fast_sound_moves_width_at_every_sample() {
    let sway = |t: f64| (t * 1000.0 * f64::from(TAU)).sin() as f32;
    let tone = Try::node("tone").set("level", 0.0).note(57.0, 8.0);
    let heard = tone.moves("width", 40.0, sway).play(0.5).sound;
    let mut square: Square<1> = Square::new(SampleRate(48_000.0));
    for (n, x) in heard.iter().enumerate() {
        let width = (50.0 + 40.0 * sway(n as f64 / 48_000.0)) / 100.0;
        let want = square.next(Wide::all(57.0).to_hz(), width, 0.0).0[0];
        assert!((x - want).abs() < 1e-4, "{x}, not {want}, at sample {n}");
    }
}

#[test]
fn a_changed_wave_is_as_if_it_had_been_chosen_all_along() {
    let tone = Try::node("tone").set("width", 30.0).set("phase", 20.0);
    let waves = [
        (Wave::Sine, Wave::Triangle),
        (Wave::Sine, Wave::Square),
        (Wave::Square, Wave::Sine),
    ];
    for (from, to) in waves {
        // The first is where a block begins, and the second is within one.
        for beat in [1.0, 1.003] {
            let tone = tone.set("wave", from);
            let heard = tone.then(beat, "wave", to).play(1.5).sound;
            let before = tone.play(1.5).sound;
            let after = tone.set("wave", to).play(1.5).sound;
            let changed = heard.iter().zip(&before).position(|(a, b)| a != b);
            let changed = changed.expect("the wave never changed");
            assert!((24_000..24_100).contains(&changed), "changed at {changed}");
            for n in changed..heard.len() {
                let (x, want) = (heard[n], after[n]);
                assert!(
                    (x - want).abs() < 1e-3,
                    "{from:?} to {to:?} at {beat}: {x}, not {want}, at sample {n}"
                );
            }
        }
    }
}

/// `Try` starts every node fresh, so this runs it as the engine would.
#[test]
fn every_note_in_a_box_is_the_same_and_outside_one_it_carries_on() {
    use kit::engine::{Given, Runner};
    let def = kit::describe::find("tone").unwrap();
    for wave in 0..3 {
        let given: Vec<Given<1>> = def
            .settings
            .iter()
            .map(|s| {
                let x = if s.id == "wave" { wave as f32 } else { s.start };
                Given::still(s.gets(Wide::all(x)))
            })
            .collect();
        // Each block with its own luck, and whether a note begins in it.
        let play = |tone: &mut dyn Runner<1>, new: bool, luck: f32| {
            let mut sound = vec![];
            for block in 0..20 {
                let mut io = Io::quiet();
                io.note.pitch = Value::sliding(Wide::all(57.0), Wide::all(57.0));
                io.note.luck = Wide::all(luck);
                if new && block == 0 {
                    io.started = Which::ALL;
                }
                tone.play(&given, &[], &mut io);
                sound.extend(io.sound.iter().map(|s| s.left.0[0]));
            }
            sound
        };

        let mut boxed = (def.one)(SampleRate(48_000.0));
        boxed.clear_voices(Which::ALL);
        let first = play(&mut *boxed, true, 0.2);
        boxed.clear_voices(Which::ALL);
        let second = play(&mut *boxed, true, 0.7);
        assert_eq!(first, second, "wave {wave}: not the same note twice");

        let mut outside = (def.one)(SampleRate(48_000.0));
        let mut through = play(&mut *outside, true, 0.2);
        through.extend(play(&mut *outside, true, 0.7));
        let mut unbroken = (def.one)(SampleRate(48_000.0));
        let mut one_note = play(&mut *unbroken, true, 0.2);
        one_note.extend(play(&mut *unbroken, false, 0.2));
        assert_eq!(through, one_note, "wave {wave}: the new note moved it");
        assert_ne!(through[..640], through[640..]);
    }
}

use kit::*;

choices!(Wave: Sine, Triangle, Square);

node! {
    id: "tone", name: "Tone",
    about: "A plain tone at the pitch of the note: a sine, a triangle or a square. One can shape another for FM.",
    takes: [notes],
    gives: Sound,
    settings: {
        wave:  Choice(Wave) = Wave::Sine, "The shape of each cycle.";
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note.";
        width: Percent(5.0..95.0) fast = 50.0, "How much of each cycle a square is up. It changes nothing on the other two.";
        phase: Percent(-400.0..400.0) fast = 0.0, "Pushes it ahead in its cycle. 100 % is one whole cycle. Connect another tone here for FM that stays in tune.";
        level: Level(-60.0..6.0) fast = -6.0, "How loud it is.";
    }
    test_with: { wave: Wave::Square }
}

pub struct State<const V: usize> {
    sine: Sine<V>,
    triangle: Triangle<V>,
    square: Square<V>,
    /// Voices that haven't played since they were cleared.
    new: Which<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            sine: Sine::new(rate),
            triangle: Triangle::new(rate),
            square: Square::new(rate),
            new: Which::ALL,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Each note begins at the start of the cycle, so that two tones that shape each other sound the same on every
        // note. Outside a Notes box it carries on through a new note.
        self.sine.begin(self.new, 0.0);
        self.triangle.begin(self.new, 0.0);
        self.square.begin(self.new, 0.0);
        self.new = Which::NONE;
        for i in 0..BLOCK {
            let hz = (io.note.pitch.at(i) + set.tune.at(i)).to_hz();
            let ahead = set.phase.at(i) / 100.0;
            // Only the chosen wave runs, so the other two cost nothing.
            let wave = match set.wave.at(i) {
                Wave::Sine => self.sine.next(hz, ahead),
                Wave::Triangle => self.triangle.next(hz, ahead),
                Wave::Square => self.square.next(hz, set.width.at(i) / 100.0, ahead),
            };
            io.sound[i] = Stereo::both(wave * set.level.at(i));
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
    let sine = |t: f64| (t * 220.0 * std::f64::consts::TAU).sin() as f32;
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
fn moving_width_does_not_click() {
    // A low square, A1 at 55 Hz, is flat for most of the time. So a step anywhere but at its two edges shows.
    let sway = |t: f64| (t * 20.0 * std::f64::consts::TAU).sin() as f32;
    let square = Try::node("tone").note(33.0, 8.0);
    let sound = square.moves("width", 20.0, sway).play(2.0).sound;
    let steps = sound.windows(2).filter(|w| (w[1] - w[0]).abs() > 0.005);
    let steps = steps.count();
    // At most 8 samples at each of the two edges of 55 cycles.
    assert!(steps <= 880, "{steps} steps in a second");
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

/// The strongest pitch that isn't one of the tone's own, in dB beside the tone's own pitch. The tone is moved by a few
/// Hz so that it goes round a whole number of times in the 4,096 samples looked at, and each pitch stands alone.
#[cfg(test)]
fn strongest_wrong_pitch(wave: Wave, bin: usize) -> f64 {
    const LONG: usize = 4096;
    let hz = bin as f64 * 48_000.0 / LONG as f64;
    let key = 69.0 + 12.0 * (hz / 440.0).log2();
    let tone = Try::node("tone").set("wave", wave);
    let heard = tone.note(key as f32, 8.0).play(0.25).sound;
    let turns: Vec<_> = (0..LONG)
        .map(|n| (n as f64 / LONG as f64 * f64::from(TAU)).sin_cos())
        .collect();
    let loud = |pitch: usize| {
        let (mut re, mut im) = (0.0, 0.0);
        for (n, x) in heard[1000..1000 + LONG].iter().enumerate() {
            let (sin, cos) = turns[n * pitch % LONG];
            re += f64::from(*x) * cos;
            im += f64::from(*x) * sin;
        }
        f64::hypot(re, im)
    };
    let wrong = (1..LONG / 2).filter(|pitch| pitch % bin != 0).map(loud);
    20.0 * (wrong.fold(0.0, f64::max) / loud(bin)).log10()
}

#[test]
fn high_notes_hold_next_to_no_wrong_pitches() {
    // 2,098 and 4,184 Hz. The limits are a little over what was measured.
    for (wave, limits) in [
        (Wave::Sine, [-90.0, -90.0]),
        (Wave::Triangle, [-90.0, -90.0]),
        (Wave::Square, [-90.0, -90.0]),
    ] {
        for (bin, limit) in [179, 357].into_iter().zip(limits) {
            let wrong = strongest_wrong_pitch(wave, bin);
            assert!(wrong < limit, "{wrong} dB at bin {bin}");
        }
    }
}

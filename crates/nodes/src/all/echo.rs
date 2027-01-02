use kit::*;

choices!(Motion: Slide, Fade);

node! {
    id: "echo", name: "Echo",
    about: "Repeats the sound again and again, in time with the song. A delay counted in beats.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    settings: {
        time:     Beats(0.03125..4.0) fast = 0.75,   "How long after the sound each repeat comes.";
        feedback: Percent(0.0..120.0)      = 50.0,   "How much of each repeat comes back in the next. At 100 % they go on and on, and over 100 % they grow until it howls.";
        tone:     Hz(200.0..20000.0)       = 5000.0, "Takes the highs off, so each repeat is duller than the last. At the top it does nothing.";
        sides as "Ping-pong": Percent(0.0..100.0) = 0.0, "How far repeats go to the side: the first to the left, the next to the right, and so on.";
        motion as "Time change": Choice(Motion) = Motion::Slide, "What happens when the time is turned. Slide bends the pitch, as tape does. Fade keeps it. When the tempo moves, both bend a little, to stay on the beat.";
        mix:      Percent(0.0..100.0)      = 30.0,   "How much of the echo is heard, against the sound as it came.";
    }
    // With a short time the first echo is there while the shared tests are still moving `sides`.
    test_with: { time: 0.25 }
}

/// The longest `time`, in beats.
const LONGEST: f32 = 4.0;
/// With Slide, this share of the way still to go is gone in each beat.
const PULL: f64 = 8.0;
/// The most it moves in a beat, in beats. So the pitch bends down a fifth or up a fourth at most.
const MOST: f64 = 1.0 / 3.0;
/// With Fade, how long it takes to go from one time to the next.
const FADE_MS: f32 = 40.0;
/// What's below this many Hz is taken off each time round. Without it a loop could stick at one value, which is silence.
const LOW_CUT: f32 = 5.0;
/// Going round, it's a hair quieter each time, so that at 100 % nothing swells by itself.
const ROUND: f32 = 0.9999;
/// Over the last of `tone`'s range its filter is faded out.
const TOP: f32 = 20_000.0;
const FADES_FROM: f32 = 16_000.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    passed: Passed<V>,
    /// The first, third and fifth repeats are read from one, and the others from the other. So they can go to two sides.
    lines: [Line<V>; 2],
    filters: [Filter<V>; 2],
    /// What the low cut has followed, for each line and side.
    lows: [[Wide<V>; 2]; 2],
    /// How many beats back it plays. 0 before the first block. It runs once, so this and what's below are the same for
    /// every voice.
    now: f64,
    /// With Fade, where it's going, and how far it has come, from 0 to 1.
    next: Option<f64>,
    turned: f32,
    /// How many beats since the last fade began.
    waited: f32,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        let passed = Passed::new(rate, LONGEST);
        let lines = [(); 2].map(|_| Line::new(passed.longest()));
        State {
            rate,
            passed,
            lines,
            filters: [(); 2].map(|_| Filter::new()),
            lows: [[Wide::ZERO; 2]; 2],
            now: 0.0,
            next: None,
            turned: 0.0,
            waited: 1e9,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        self.passed.next(io);
        if self.now == 0.0 {
            self.now = f64::from(set.time.at(0).0[0]);
        }
        // How many beats a sample lasts, at the tempo these repeats are played at.
        let ago = self.passed.ago(Wide::all(self.now as f32), 0);
        let samples = ago.whole[0] as f64 + f64::from(ago.part.0[0]);
        let each = if samples > 0.0 {
            self.now / samples
        } else {
            0.0
        };

        let rate = self.rate;
        let cut = rate.glide(Wide::all((1000.0 / TAU) / LOW_CUT));
        let at = |hz: Wide<V>| {
            let shut = ((TOP - hz) / (TOP - FADES_FROM)).max(0.0).min(1.0);
            (Edge::new(rate, hz, Wide::all(0.5f32.sqrt())), shut)
        };
        let turns = set.tone.at(0) != set.tone.end();
        let mut tone = at(set.tone.end());
        let step = 1.0 / rate.samples(FADE_MS) as f32;
        let motion = set.motion.end();

        for i in 0..BLOCK {
            // Where to play from.
            self.waited += each as f32;
            let time = f64::from(set.time.at(i).0[0]);
            if let Some(next) = self.next {
                self.turned += step;
                if self.turned >= 1.0 {
                    self.now = next;
                    self.next = None;
                }
            } else {
                match motion {
                    Motion::Slide => {
                        self.now += each * ((time - self.now) * PULL).clamp(-MOST, MOST);
                        if (time - self.now).abs() < 1e-6 {
                            self.now = time;
                        }
                    }
                    Motion::Fade => {
                        // The wait keeps a time that moves all the while from fluttering.
                        let long_enough = f64::from(self.waited) > self.now.min(1.0);
                        if (time - self.now).abs() > 1e-5 && long_enough {
                            self.next = Some(time);
                            self.turned = 0.0;
                            self.waited = 0.0;
                        }
                    }
                }
            }

            // Both are read before anything goes in.
            let mut heard = self.read(self.now, i);
            if let Some(next) = self.next {
                let to = self.turned * self.turned * (3.0 - 2.0 * self.turned);
                let there = self.read(next, i);
                for (here, there) in heard.iter_mut().zip(there) {
                    *here = *here + (there + *here * -1.0) * to;
                }
            }

            // Take the highs off.
            if turns {
                tone = at(set.tone.at(i));
            }
            for (sound, filter) in heard.iter_mut().zip(&mut self.filters) {
                let low = filter.next(*sound, &tone.0).low;
                *sound = *sound + (low + *sound * -1.0) * tone.1;
            }

            // What goes round.
            let feedback = set.feedback.at(i) * (ROUND / 100.0);
            let mut round = heard;
            for (sound, lows) in round.iter_mut().zip(&mut self.lows) {
                *sound = sound.each(|side, x| {
                    let x = number(x);
                    let low = lows[side] + (x - lows[side]) * cut;
                    lows[side] = unless_tiny(low, 1e-20);
                    (x - low) * feedback
                });
            }
            let [odd, even] = round;
            let [odd, even] = together(odd, even);

            let came = io.sound[i];
            self.lines[0].push(came.each(|_, x| number(x)) + even);
            self.lines[1].push(odd);

            // To the sides.
            let [odd, even] = heard;
            let side = set.sides.at(i) / 100.0;
            let stays = 1.0 - side;
            let goes = side * 0.5f32.sqrt();
            let echo = Stereo {
                left: odd.left * stays + (odd.left + odd.right) * goes + even.left * stays,
                right: even.right * stays + (even.left + even.right) * goes + odd.right * stays,
            };

            let share = set.mix.at(i) / 400.0;
            io.sound[i] = came * (0.25 - share).sin_turn() + echo * share.sin_turn();
        }
        for filter in &mut self.filters {
            filter.settle();
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for line in &mut self.lines {
            line.clear(which);
        }
        for filter in &mut self.filters {
            filter.clear(which);
        }
        for low in self.lows.iter_mut().flatten() {
            low.clear(which);
        }
    }
}

impl<const V: usize> State<V> {
    /// What was put into each line so many beats before sample `i` of this block.
    fn read(&mut self, beats: f64, i: usize) -> [Stereo<V>; 2] {
        let mut ago = self.passed.ago(Wide::all(beats as f32), i);
        // The newest in a line is still the sample before this one.
        for whole in &mut ago.whole {
            *whole = whole.saturating_sub(1);
        }
        [self.lines[0].back(&ago), self.lines[1].back(&ago)]
    }
}

/// What isn't a number, or is endless, is 0. Otherwise it would go round for good.
fn number<const V: usize>(x: Wide<V>) -> Wide<V> {
    x.map(|x| if x.is_finite() { x } else { 0.0 })
}

/// Exactly 0 once it's this small. Fading for ever would take a processor many times as long.
fn unless_tiny<const V: usize>(x: Wide<V>, tiny: f32) -> Wide<V> {
    x.abs().below(tiny).pick(0.0, x)
}

/// Delay's limit, for the two lines at once: together they're no louder than its one. Up to +12 dB it changes nothing,
/// and it never gets past +18.
fn together<const V: usize>(odd: Stereo<V>, even: Stereo<V>) -> [Stereo<V>; 2] {
    let less = |one: Wide<V>, other: Wide<V>| {
        let over = ((one.abs() + other.abs()) / 4.0).max(1.0);
        (2.0 - 1.0 / over) / over
    };
    let (left, right) = (less(odd.left, even.left), less(odd.right, even.right));
    [odd, even].map(|sound| Stereo {
        left: unless_tiny(sound.left * left, 1e-9),
        right: unless_tiny(sound.right * right, 1e-9),
    })
}

/// Samples in a second, where a test says nothing else.
#[cfg(test)]
const RATE: f64 = 48_000.0;

/// An echo alone, with nothing taken off.
#[cfg(test)]
fn wet() -> Try {
    let echo = Try::node("echo").set("mix", 100.0).set("tone", 20_000.0);
    echo.set("time", 0.75)
}

/// One sample of full level, this many samples in.
#[cfg(test)]
fn click(at: usize) -> impl Fn(f64) -> f32 + Send + Sync + 'static {
    move |t| ((t * RATE).round() == at as f64) as u8 as f32
}

/// Something like noise, from -1 to 1, and the same every time.
#[cfg(test)]
fn hiss(t: f64) -> f32 {
    let x = (t * RATE).round() as u32;
    let x = (x ^ (x >> 7)).wrapping_mul(0x9E37_79B9);
    let x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32 * 2.0 - 1.0
}

#[cfg(test)]
fn tone(t: f64, hz: f64) -> f32 {
    (t * hz * f64::from(TAU)).sin() as f32
}

#[cfg(test)]
fn loudest(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| x.abs().max(most))
}

#[test]
fn every_repeat_lands_on_its_beat() {
    // 0.75 beats at 120 are 18,000 samples.
    let heard = wet().wave(click(100)).play(2.5);
    for (n, level) in [(1, 1.0), (2, 0.5), (3, 0.25)] {
        let x = heard.sound[100 + n * 18_000];
        assert!((x / level - 1.0).abs() < 0.02, "repeat {n} is {x}");
    }

    // The tempo moves from beat 4: over four beats, and then in one step.
    let slow = wet().bpm(126.0);
    let first = |beats: f64| beats * 60.0 / 126.0 * RATE;
    let glide = |beat: f64| first(4.0) + (-7.5 * (beat - 4.0) / 126.0).ln_1p() * 60.0 / -7.5 * RATE;
    let step = |beat: f64| first(4.0) + (beat - 4.0) * 60.0 / 96.0 * RATE;
    let at = first(3.6).round() as usize;
    let cases: [(Try, &dyn Fn(f64) -> f64); 2] = [
        (slow.bpm_to(4.0, 96.0, 8.0), &glide),
        (slow.bpm_to(4.0, 96.0, 4.0), &step),
    ];
    for (track, sample) in cases {
        let heard = track.wave(click(at)).play(6.5);
        for beat in [4.35, 5.1, 5.85] {
            let wanted = sample(beat) as usize;
            let near = &heard.sound[wanted - 2_000..wanted + 2_000];
            let most = loudest(near);
            let found = near.iter().position(|x| x.abs() == most).unwrap() + wanted - 2_000;
            assert!(
                most > 0.1 && found.abs_diff(wanted) <= 48,
                "beat {beat}: {most} at {found}, not {wanted}"
            );
        }
    }
}

#[test]
fn turning_the_time_or_the_tempo_neither_clicks_nor_cuts() {
    for motion in [0.0, 1.0] {
        let track = wet().set("motion", motion);
        let turned = track.then(4.0, "time", 0.3).then(8.0, "time", 0.75);
        let moving = turned.bpm_to(10.0, 90.0, 10.0).bpm_to(12.0, 120.0, 16.0);
        let heard = moving.wave(|t| 0.5 * tone(t, 60.0)).play(18.0);
        for side in [&heard.sound, &heard.right] {
            let jumps = side.windows(2).map(|w| (w[1] - w[0]).abs());
            let most = jumps.fold(0.0f32, f32::max);
            assert!(most < 0.02, "motion {motion}: it jumped by {most}");
        }

        let dragged = track.moves("time", 2.0, |t| tone(t, 2.0));
        let heard = dragged.wave(hiss).play(12.0);
        for (n, part) in heard.sound[48_000..].chunks_exact(2_400).enumerate() {
            assert!(loudest(part) > 0.05, "motion {motion}: silent at {n}");
        }
    }
}

#[test]
fn slide_bends_the_pitch_and_fade_keeps_it() {
    let track = wet().set("feedback", 0.0).wave(|t| tone(t, 500.0));
    let near = |is: f32, hz: f32| assert!((is - hz).abs() < 3.0, "{is} Hz, not {hz}");

    let longer = track.set("time", 0.25).then(4.0, "time", 1.0).play(9.0);
    near(longer.hz(4.5, 6.0), 333.3);
    near(longer.hz(7.5, 9.0), 500.0);
    let shorter = track.set("time", 1.0).then(4.0, "time", 0.25).play(6.0);
    near(shorter.hz(4.5, 5.5), 666.7);

    for (from, to) in [(0.25, 1.0), (1.0, 0.25)] {
        let fades = track.set("motion", 1.0).set("time", from);
        near(fades.then(4.0, "time", to).play(8.0).hz(4.2, 8.0), 500.0);
    }
}

#[test]
fn with_sides_up_the_repeats_take_turns() {
    let heard = wet().set("sides", 100.0).wave(click(100)).play(2.0);
    let (first, second) = (100 + 18_000, 100 + 36_000);
    assert!(heard.sound[first] > 1.0 && heard.right[first].abs() < 1e-6);
    assert!(heard.right[second] > 0.5 && heard.sound[second].abs() < 1e-6);
}

#[test]
fn as_it_starts_its_about_as_loud_as_what_came_in() {
    let heard = Try::node("echo").set("time", 0.75).wave(hiss).play(8.0);
    let db = 20.0 * (heard.loud(4.0, 8.0) / (1.0f32 / 3.0).sqrt()).log10();
    assert!(db.abs() < 1.5, "{db} dB");
}

/// Noise for a second into a howl, ten seconds of it, and then turned down.
#[test]
fn a_howl_stays_in_bounds_and_comes_back() {
    let second = RATE as usize;
    for (time, sides, under) in [
        (0.03125, 100.0, 13.0),
        (0.25, 100.0, 13.0),
        (0.03125, 0.0, 9.0),
        (0.25, 0.0, 9.0),
    ] {
        let echo = Try::node("echo").set("mix", 100.0).set("sides", sides);
        let echo = echo.set("time", time).set("feedback", 50.0);
        let howl = echo.set("feedback", 120.0).then(20.0, "feedback", 50.0);
        let into = howl.wave(move |t| {
            let noise = if t < 1.0 { hiss(t) } else { 0.0 };
            noise + click(16 * second)(t)
        });
        let heard = into.play(34.0);
        for (n, part) in heard.sound[..10 * second].chunks(second).enumerate() {
            let most = loudest(part);
            assert!(most < under, "{time}, sides {sides}: {most} in second {n}");
            assert!(n == 0 || most > 0.5, "{time}: {most} in second {n}");
        }
        assert!(loudest(&heard.right[..10 * second]) < under);
        assert!(loudest(&heard.sound[15 * second..16 * second]) < 0.001);
        let new = echo.wave(click(16 * second)).play(34.0);
        for i in 16 * second..17 * second {
            let off = (heard.sound[i] - new.sound[i]).abs();
            assert!(off < 0.001, "{time}: {off} off at {i}");
        }
    }
}

#[test]
fn a_steady_sound_cant_stick_in_it() {
    let echo = Try::node("echo").set("mix", 100.0).set("time", 0.03125);
    let howl = echo.set("feedback", 120.0).then(2.0, "feedback", 90.0);
    let heard = howl.wave(|t| if t < 1.0 { 1.0 } else { 0.0 }).play(8.0);
    for side in [&heard.sound, &heard.right] {
        assert!(loudest(&side[3 * RATE as usize..]) < 0.001);
    }
}

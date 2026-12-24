use kit::*;

node! {
    id: "pluck", name: "Pluck",
    about: "A plucked string, such as a guitar, a harp or a plucked bass.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:       Semitones(-48.0..48.0) fast = 0.0,    "Moves the pitch away from the note.";
        decay:      Ms(50.0..20000.0)           = 2000.0, "How long the string rings.";
        brightness: Percent(0.0..100.0)         = 50.0,   "How much high sound the pluck has. A harder note is brighter too.";
        position:   Percent(5.0..50.0)          = 20.0,   "Where along the string it's plucked. 50 % is the middle, which sounds hollow. Near the end is thin and twangy.";
        level:      Level(-60.0..6.0) fast      = -6.0,   "How loud it is.";
    }
}

/// The string can't be tuned outside these, in Hz.
const LOWEST: f32 = 20.0;
const HIGHEST: f32 = 5_000.0;
/// What goes round loses what's above this much more quickly, as on a real string.
const DULLS_ABOVE: f32 = 5_000.0;
/// What the pluck puts in: a ramp over one trip along the string, which is what a real pluck leaves on it, and some noise.
const RAMP: f32 = 0.17;
const NOISE: f32 = 0.068;
/// How far through its ring it is before it's plucked for the first time.
const NEVER: f64 = 2.0;
/// 60 dB, as the power of e: `decay` is how long it takes to get that much quieter.
const FALL: f32 = 6.907_755;

pub struct State<const V: usize> {
    rate: SampleRate,
    /// The string: what has gone round it.
    line: Line<V>,
    /// How far the filter that dulls what goes round has followed it.
    lows: Wide<V>,
    /// The same for the filter that dulls the pluck, and how much of the way it goes in a sample.
    soft: Wide<V>,
    share: Wide<V>,
    /// At the end of the last block: how the filter in the loop is set, how much is left after one trip, and how many
    /// samples late that filter makes it.
    pole: Wide<V>,
    gain: Wide<V>,
    lag: Wide<V>,
    /// Samples of the pluck so far, and how many it lasts.
    plucked: [f32; V],
    pluck: [f32; V],
    /// How much of the pluck goes in: less than all of it for a note that was begun partway through.
    strength: [f32; V],
    /// How far through its ring it is: 1 when it has ended.
    done: [f64; V],
    /// Voices that have nothing from the last block to slide from.
    new: Which<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            line: Line::new(rate.samples(1000.0 / LOWEST) + 1),
            lows: Wide::ZERO,
            soft: Wide::ZERO,
            share: Wide::ZERO,
            pole: Wide::ZERO,
            gain: Wide::ZERO,
            lag: Wide::ZERO,
            plucked: [0.0; V],
            pluck: [0.0; V],
            strength: [0.0; V],
            done: [NEVER; V],
            new: Which::ALL,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let rate = self.rate.0;
        let hz = |pitch: Wide<V>| pitch.to_hz().max(LOWEST).min(HIGHEST);

        // How the loop has to be by the end of this block, for the pitch it has then.
        let ring_ms = set.decay.end();
        let end = hz(io.note.pitch.at(BLOCK - 1) + set.tune.at(BLOCK - 1));
        let top = (-TAU * DULLS_ABOVE / rate).exp();
        let (mut pole, mut gain, mut lag) = (Wide::ZERO, Wide::ZERO, Wide::ZERO);
        for v in 0..V {
            let turn = TAU * end.0[v] / rate;
            // One trip takes one cycle, so this is what may be lost on each.
            let lost = FALL * 1000.0 / (end.0[v] * ring_ms.0[v]);
            let half = (turn / 2.0).sin();
            // The filter may take no more from the note itself than that, or a high note would die too soon. So it does
            // as much as that allows, and what it takes is given back.
            let most = (2.0 * lost).exp_m1() / (4.0 * half * half);
            let a = (2.0 * most / (2.0 * most + 1.0 + (4.0 * most + 1.0).sqrt())).min(top);
            let kept = (1.0 - a) / ((1.0 - a) * (1.0 - a) + 4.0 * a * half * half).sqrt();
            pole.0[v] = a;
            gain.0[v] = ((-lost).exp() / kept).min(1.0);
            lag.0[v] = (a * turn.sin()).atan2(1.0 - a * turn.cos()) / turn;
        }
        let from_pole = self.new.pick(pole, self.pole);
        let from_gain = self.new.pick(gain, self.gain);
        let from_lag = self.new.pick(lag, self.lag);
        (self.pole, self.gain, self.lag) = (pole, gain, lag);
        self.new = Which::NONE;

        for v in 0..V {
            if io.started.0[v] {
                // A song that starts partway through a note has the string as quiet as it would be by then.
                let since_ms = io.note.since[v] * 1000.0;
                self.done[v] = (since_ms / f64::from(ring_ms.0[v])).min(1.0);
                self.strength[v] = (-FALL * self.done[v] as f32).exp();
                self.plucked[v] = 0.0;
                let pitch = io.note.pitch.at(0).0[v] + set.tune.at(0).0[v];
                let first = Wide::<V>::all(pitch).to_hz().0[v];
                self.pluck[v] = rate / first.max(LOWEST).min(HIGHEST);
                // A harder note is brighter. How much louder it is, is the Notes box's to say.
                let bright = set.brightness.at(0).0[v] / 100.0;
                let octaves = bright * 5.0 + (io.note.velocity.0[v] - 0.8) * 3.0;
                let corner = (500.0 * octaves.exp2()).max(1.5 * first).min(18_000.0);
                self.share.0[v] = 1.0 - (-TAU * corner / rate).exp();
                self.soft.0[v] = 0.0;
            }
        }

        for i in 0..BLOCK {
            let gone = (i + 1) as f32 / BLOCK as f32;
            let slide = |from: Wide<V>, to: Wide<V>| from + (to - from) * gone;
            let a = slide(from_pole, pole);
            let pitch = io.note.pitch.at(i) + set.tune.at(i);
            let period = Wide::all(rate) / hz(pitch);
            // The newest in the line is still the sample before this one.
            let distance = period - slide(from_lag, lag);
            let late = self.line.finely(distance - 1.0).left;

            let noise = io.noise();
            let mut put = Wide::ZERO;
            // While it's being plucked nothing goes round, as under the finger of someone plucking it again.
            let mut plucking = Which::NONE;
            for v in 0..V {
                if self.plucked[v] < self.pluck[v] && self.done[v] < 1.0 {
                    let along = self.plucked[v] / self.pluck[v];
                    let pluck = RAMP * (1.0 - 2.0 * along) + NOISE * noise.0[v];
                    put.0[v] = self.strength[v] * pluck;
                    self.plucked[v] += 1.0;
                    plucking.0[v] = true;
                }
            }
            self.soft = self.soft + (put - self.soft) * self.share;
            self.soft = self.soft.abs().below(1e-9).pick(0.0, self.soft);
            self.lows = late + (self.lows - late) * a;
            self.lows = self.lows.abs().below(1e-9).pick(0.0, self.lows);
            let round = plucking.pick(0.0, self.lows * slide(from_gain, gain));
            let string = self.soft + round;
            self.line.push(Stereo::both(string));

            // What's plucked at a place along the string lacks what stands still there. A copy from that far along the
            // cycle, taken away, does the same.
            let at = period * set.position.at(i) / 100.0;
            let out = string - self.line.between(at).left;

            // The last tenth of its ring fades to nothing, so that it can end.
            let mut fade = Wide::ZERO;
            for v in 0..V {
                if self.done[v] < 1.0 {
                    fade.0[v] = ((1.0 - self.done[v]) as f32 * 10.0).min(1.0);
                    self.done[v] += 1000.0 / (f64::from(ring_ms.0[v]) * f64::from(rate));
                    // A hair short of the end is the end, or rounding would leave one more sample.
                    if self.done[v] > 1.0 - 1e-9 {
                        self.done[v] = 1.0;
                    }
                }
            }
            io.sound[i] = Stereo::both(out * fade * set.level.at(i));
        }

        for v in 0..V {
            io.finished.0[v] = self.done[v] == 1.0;
        }
        // Every pluck dies by itself.
        io.will_finish = Which::ALL;
    }

    fn clear(&mut self, which: Which<V>) {
        for v in 0..V {
            if which.0[v] {
                self.done[v] = NEVER;
                self.plucked[v] = 0.0;
                self.pluck[v] = 0.0;
            }
        }
        self.line.clear(which);
        self.lows.clear(which);
        self.soft.clear(which);
        self.new = self.new.or(which);
    }
}

/// How loud one pitch is in this, between two times in seconds, at 48,000 samples a second.
#[cfg(test)]
fn strength(sound: &[f32], hz: f64, from: f64, to: f64) -> f64 {
    let part = &sound[(from * 48_000.0) as usize..(to * 48_000.0) as usize];
    let (sin, cos) = (hz / 48_000.0 * f64::from(TAU)).sin_cos();
    // It turns by as much at each sample. It fades in and out, so that the harmonics beside it don't count.
    let (mut x, mut y) = (1.0, 0.0);
    let (mut across, mut up) = (0.0, 0.0);
    let (fade_sin, fade_cos) = (f64::from(TAU) / part.len() as f64).sin_cos();
    let (mut c, mut s) = (1.0, 0.0);
    for sample in part {
        let sample = f64::from(*sample) * (1.0 - c);
        across += sample * x;
        up += sample * y;
        (x, y) = (x * cos - y * sin, x * sin + y * cos);
        (c, s) = (c * fade_cos - s * fade_sin, c * fade_sin + s * fade_cos);
    }
    2.0 * f64::hypot(across, up) / part.len() as f64
}

#[cfg(test)]
fn key_hz(key: f32) -> f64 {
    440.0 * ((f64::from(key) - 69.0) / 12.0).exp2()
}

#[test]
fn it_is_in_tune_from_c2_to_c7() {
    for key in [36.0, 48.0, 60.0, 72.0, 84.0, 96.0] {
        let pluck = Try::node("pluck")
            .alone()
            .note(key, 8.0)
            .set("decay", 4000.0);
        let sound = pluck.play(2.2).sound;
        // The strongest of the pitches near the note, a hundredth of a semitone apart.
        let found = |cents: i32| strength(&sound, key_hz(key + cents as f32 / 100.0), 0.1, 1.1);
        let best = (-30..=30).max_by(|a, b| found(*a).total_cmp(&found(*b)));
        let cents = best.unwrap();
        assert!(cents.abs() <= 5, "key {key} is {cents} hundredths out");
    }
}

#[test]
fn decay_is_how_long_it_rings_low_and_high() {
    for (key, decay) in [(36.0, 1000.0), (60.0, 4000.0), (96.0, 1000.0)] {
        let pluck = Try::node("pluck")
            .alone()
            .note(key, 32.0)
            .set("decay", decay);
        let heard = pluck.play(f64::from(decay) / 500.0 + 0.2);
        let seconds = f64::from(decay) / 1000.0;
        let at = |part: f64| {
            let from = part * seconds;
            strength(&heard.sound, key_hz(key), from, from + 0.2 * seconds)
        };
        // Half of its ring apart is 30 dB.
        let fell = 20.0 * (at(0.1) / at(0.6)).log10();
        assert!((fell - 30.0).abs() < 2.0, "key {key} fell {fell} dB");
        let finished = heard.finished.expect("it never ends") as f64 / 48_000.0;
        assert!((finished - seconds).abs() < 0.01, "ended at {finished} s");
        assert!(
            heard.sound[(seconds * 48_000.0) as usize + 1..]
                .iter()
                .all(|x| *x == 0.0)
        );
    }
}

#[test]
fn it_stays_under_full_level_at_its_loudest() {
    for (key, position) in [(24.0, 50.0), (60.0, 5.0), (60.0, 50.0), (108.0, 30.0)] {
        for which in 0..4 {
            let pluck = Try::node("pluck").note(key, 4.0).random(which);
            let worst = pluck
                .set("level", 6.0)
                .set("brightness", 100.0)
                .set("decay", 20000.0)
                .set("position", position);
            for (what, pluck) in [("as it starts", pluck), ("at its worst", worst)] {
                let peak = pluck
                    .play(1.0)
                    .sound
                    .iter()
                    .fold(0f32, |m, x| m.max(x.abs()));
                assert!(peak < 1.0 && peak > 0.02, "key {key} {what}: {peak}");
            }
        }
    }
}

#[test]
fn turning_tune_or_decay_while_it_rings_never_clicks() {
    let pluck = Try::node("pluck")
        .alone()
        .note(45.0, 8.0)
        .set("brightness", 0.0);
    // The largest bend once the pluck itself is over.
    let bend = |pluck: &Try| {
        let sound = pluck.play(3.0).sound;
        let bends = sound[24_000..]
            .windows(3)
            .map(|w| (w[2] - 2.0 * w[1] + w[0]).abs());
        bends.fold(0f32, f32::max)
    };
    let steady = bend(&pluck);
    for (id, to) in [
        ("tune", 2.0),
        ("tune", -2.0),
        ("decay", 50.0),
        ("decay", 20000.0),
    ] {
        let turned = bend(&pluck.then(1.5, id, to));
        assert!(
            turned < 1.5 * steady,
            "{id} to {to}: {turned}, against {steady}"
        );
    }
}

/// `Try` plays every note as hard, and can't say how far into one it is, so this runs it as the engine would.
#[cfg(test)]
fn by_hand(velocity: f32, since: f64) -> Vec<f32> {
    use kit::engine::Given;
    let def = kit::describe::find("pluck").unwrap();
    let still = |s: &kit::describe::Setting| {
        let x = if s.id == "decay" { 20000.0 } else { s.start };
        Given::still(s.gets(Wide::all(x)))
    };
    let given: Vec<Given<1>> = def.settings.iter().map(still).collect();
    let mut pluck = (def.one)(SampleRate(48_000.0));
    let mut heard = vec![];
    for block in 0..300 {
        let mut io = Io::quiet();
        io.note.pitch = Value::sliding(Wide::all(48.0), Wide::all(48.0));
        io.note.velocity = Wide::all(velocity);
        io.note.since = [since];
        if block == 0 {
            io.started = Which::ALL;
        }
        pluck.play(&given, &[], &mut io);
        heard.extend(io.sound.iter().map(|s| s.left.0[0]));
    }
    heard
}

#[test]
fn a_harder_note_is_brighter() {
    // How much the sound bends, for how loud it is: more, the more highs there are.
    let bright = |velocity: f32| {
        let sound = by_hand(velocity, 0.0);
        let bends = sound.windows(3).map(|w| (w[2] - 2.0 * w[1] + w[0]).powi(2));
        bends.sum::<f32>() / sound.iter().map(|x| x * x).sum::<f32>()
    };
    let (soft, hard) = (bright(0.3), bright(1.0));
    assert!(hard > 1.5 * soft, "soft {soft}, hard {hard}");
}

#[test]
fn a_note_begun_partway_is_as_quiet_as_it_would_be_by_then() {
    let loud = |since: f64| {
        let sound = by_hand(0.8, since);
        sound.iter().map(|x| x * x).sum::<f32>().sqrt()
    };
    // Halfway through its ring it's 30 dB down.
    let down = 20.0 * (loud(10.0) / loud(0.0)).log10();
    assert!((down + 30.0).abs() < 0.5, "{down} dB");
}

/// It's fed by itself as it rings, so it's held to never getting louder than it began.
#[test]
fn it_never_grows_louder_by_itself() {
    let loudest = |sound: &[f32]| sound.iter().fold(0f32, |most, x| most.max(x.abs()));
    for (key, rate) in [
        (12.0, 48_000.0),
        (45.0, 44_100.0),
        (84.0, 48_000.0),
        (127.0, 96_000.0),
    ] {
        for (brightness, position) in [(0.0, 50.0), (100.0, 5.0), (100.0, 50.0)] {
            let pluck = Try::node("pluck").alone().note(key, 16.0).rate(rate);
            let pluck = pluck
                .set("decay", 20000.0)
                .set("brightness", brightness)
                .set("position", position);
            // Also with its pitch on the move all the while.
            let moving = pluck.moves("tune", 12.0, |t| (t * 7.0 * f64::from(TAU)).sin() as f32);
            for (what, pluck) in [("still", pluck), ("moving", moving)] {
                let sound = pluck.play(12.0).sound;
                let second = rate as usize;
                let began = loudest(&sound[..second]);
                for (n, later) in sound.chunks(second).enumerate().skip(1) {
                    let most = loudest(later);
                    assert!(
                        most <= began,
                        "key {key}, {what}, {brightness} {position}: {most} in second {n}, {began} in the first"
                    );
                }
            }
        }
    }
}

use kit::*;

node! {
    id: "gate", name: "Gate",
    about: "Lets the sound through only while it, or its trigger, is loud.",
    takes: [sound, trigger],
    gives: Sound,
    settings: {
        threshold: Db(-60.0..0.0)   = -30.0, "How loud it must be to open.";
        attack:    Ms(0.1..200.0)   = 1.0,   "How long it takes to open.";
        hold:      Ms(0.1..2000.0)  = 50.0,  "How long it stays open after the sound drops.";
        release:   Ms(5.0..2000.0)  = 100.0, "How long it then takes to shut.";
    }
    shows: {
        shut: Percent(0.0..100.0), "How far it's shut now.";
    }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    /// How far it's open: 0 is shut and 1 is open.
    open: Wide<V>,
    /// How many more samples it holds for.
    holding: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            open: Wide::ZERO,
            holding: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let rate = self.rate;
        let samples = |ms: Wide<V>| ms.map(|ms| rate.samples(ms) as f32);
        // Straight lines, so that it's all the way open or shut after exactly the time that's set.
        let rise = 1.0 / samples(set.attack.end());
        let fall = 1.0 / samples(set.release.end());
        let hold = samples(set.hold.end());
        for i in 0..BLOCK {
            // With nothing connected to `trigger`, it listens to its own sound.
            let heard = io.trigger.map_or(io.sound[i], |t| t[i]).loudest();
            let loud = heard.above(set.threshold.at(i).from_db());
            self.holding = loud.pick(hold, (self.holding - 1.0).max(0.0));
            let opening = loud.or(self.holding.above(0.0));
            self.open = opening.pick((self.open + rise).min(1.0), (self.open - fall).max(0.0));
            io.sound[i] = io.sound[i] * self.open;
        }
        io.show(Shows::shut, (1.0 - self.open) * 100.0);
    }

    fn clear(&mut self, which: Which<V>) {
        self.open.clear(which);
        self.holding.clear(which);
    }
}

#[test]
fn opens_from_its_trigger_or_else_its_own_sound() {
    let gate = Try::node("gate");
    let (loud, quiet) = (gate.sound(0.5), gate.sound(0.02)); // 0.02 is -34 dB
    assert_near(loud.level(), 0.5);
    assert_near(loud.play(1.0).shown[0], 0.0);
    assert_eq!(quiet.level(), 0.0); // silent, not only quiet
    assert_near(quiet.play(1.0).shown[0], 100.0);
    // With a trigger, only the trigger counts.
    assert_near(quiet.trigger(0.5).level(), 0.02);
    assert_eq!(loud.trigger(0.02).level(), 0.0);
}

#[test]
fn stays_open_for_hold_then_shuts_over_release() {
    // Loud for half a second, then below the threshold.
    let heard = Try::node("gate")
        .set("hold", 100.0)
        .set("release", 200.0)
        .wave(|t| if t < 0.5 { 0.5 } else { 0.02 })
        .play(2.0)
        .sound;
    let open = |ms: usize| heard[24_000 + 48 * ms] / 0.02;
    assert_near(open(1), 1.0);
    assert_near(open(99), 1.0); // still held
    assert_near(open(150), 0.75); // a quarter of the way through `release`
    assert_near(open(250), 0.25);
    assert_eq!(open(301), 0.0);
}

#[test]
fn attack_is_how_long_it_takes_to_open() {
    let heard = Try::node("gate")
        .set("attack", 100.0)
        .sound(0.5)
        .play(1.0)
        .sound;
    assert_near(heard[48 * 25] / 0.5, 0.25);
    assert_near(heard[48 * 101] / 0.5, 1.0);
}

#[test]
fn follows_the_rhythm_of_its_trigger() {
    // A hit on the trigger at the start of each beat, a tenth of a second long, against a sound that never changes.
    let heard = Try::node("gate")
        .sound(0.5)
        .trigger_wave(|t| if t % 0.5 < 0.1 { 0.5 } else { 0.0 })
        .play(6.0)
        .sound;
    for beat in 0..6 {
        let at = |ms: usize| heard[24_000 * beat + 48 * ms];
        assert_near(at(50), 0.5); // the hit
        assert_near(at(140), 0.5); // held
        assert_eq!(at(350), 0.0); // shut until the next one
    }
}

use kit::*;

node! {
    id: "follow", name: "Follow",
    about: "Gives how loud its trigger is, to move anything with. A filter can open with the drums, or one sound can shape another.",
    takes: [trigger],
    gives: Control(fast),
    settings: {
        gain:    Db(0.0..48.0)         = 0.0,   "Turns up what it hears, so that a quiet sound moves things as far as a loud one.";
        attack:  Ms(0.1..500.0)        = 5.0,   "How quickly it rises.";
        release: Ms(5.0..5000.0)       = 150.0, "How quickly it falls.";
        depth:   Percent(0.0..100.0)   = 100.0, "How much of the movement comes through.";
    }
}

/// Below this it's put to 0, before it gets so small that it's slow to work with.
const NOTHING: f32 = 1e-6;

pub struct State<const V: usize> {
    rate: SampleRate,
    /// How loud it says the trigger is, from 0 to 1.
    now: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            now: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let rises = self.rate.glide(set.attack.end());
        let falls = self.rate.glide(set.release.end());
        for i in 0..BLOCK {
            // With nothing connected to `trigger`, it hears nothing.
            let heard = io.trigger.map_or(Wide::ZERO, |trigger| {
                (trigger[i].loudest() * set.gain.at(i).from_db()).min(1.0)
            });
            let speed = heard.above(self.now).pick(rises, falls);
            self.now = self.now + (heard - self.now) * speed;
            // Only when what it hears has gone too: a slow rise to a quiet sound starts with steps smaller than this.
            self.now = self.now.max(heard).above(NOTHING).pick(self.now, 0.0);
            io.controls[i] = self.now * (set.depth.at(i) / 100.0);
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.now.clear(which);
    }
}

#[test]
fn a_steady_level_comes_out_as_high_as_it_is_and_never_over_1() {
    let follow = Try::node("follow").trigger(0.5);
    for (gain, want) in [(0.0, 0.5), (6.0206, 1.0), (48.0, 1.0)] {
        let heard = follow.set("gain", gain).play(1.0).control;
        assert_near(*heard.last().unwrap(), want);
        assert!(heard.iter().all(|x| *x <= 1.0), "over 1 with {gain} dB");
    }
}

#[test]
fn attack_and_release_take_the_time_they_say() {
    for rate in [48_000.0, 96_000.0] {
        // Full level for a second, then silence.
        let follow = Try::node("follow").rate(rate);
        let follow = follow.trigger_wave(|t| if t < 1.0 { 1.0 } else { 0.0 });
        let follow = follow.set("attack", 100.0).set("release", 200.0);
        let heard = follow.play(3.0).control;
        let at = |seconds: f64| heard[(seconds * rate) as usize - 1];
        assert_near(at(0.1), 0.632);
        assert_near(at(1.2), 0.368);
    }
}

#[test]
fn it_moves_at_every_sample() {
    // Half a millisecond into a rise of 1 ms, in the middle of a block.
    let heard = Try::node("follow").trigger(1.0).set("attack", 1.0);
    assert_near(heard.play(0.01).control[23], 0.393);
}

#[test]
fn a_new_note_starts_it_from_0() {
    // The shared rule for a used voice plays it without a trigger, so it can't see this.
    let follow = Try::node("follow").trigger(1.0).note(57.0, 1.0);
    let new = follow.play(1.0).control;
    assert_eq!(follow.reused(0.5).play(1.0).control, new);
}

#[test]
fn a_quiet_sound_gets_there_however_slowly_it_rises() {
    let follow = Try::node("follow").trigger(0.001).set("attack", 500.0);
    let last = *follow.play(8.0).control.last().unwrap();
    assert!((last - 0.001).abs() < 0.000_05, "{last}");
}

#[test]
fn with_silence_it_ends_at_exactly_0() {
    let follow = Try::node("follow").set("release", 5.0);
    let follow = follow.trigger_wave(|t| if t < 0.1 { 1.0 } else { 0.0 });
    let heard = follow.play(1.0).control;
    assert_eq!(*heard.last().unwrap(), 0.0);
}

#[test]
fn with_nothing_on_its_trigger_it_gives_0() {
    let heard = Try::node("follow").set("gain", 48.0).play(0.5).control;
    assert!(heard.iter().all(|x| *x == 0.0));
}

#[test]
fn depth_says_how_much_comes_through() {
    let follow = Try::node("follow").trigger(0.8).set("depth", 50.0);
    assert_near(*follow.play(1.0).control.last().unwrap(), 0.4);
}

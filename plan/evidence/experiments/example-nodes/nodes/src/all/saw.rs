use kit::*;

node! {
    id: "saw", name: "Saw",
    about: "A bright, buzzing tone at the pitch of the note.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-48.0..48.0) fast = 0.0, "Moves the pitch away from the note.";
        level: Level(-60.0..6.0) fast = -6.0, "How loud it is.";
    }
}

pub struct State<const V: usize> {
    rate: f32,
    phase: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State { rate: rate.0, phase: Wide::ZERO }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        self.phase = io.started.pick(io.note.luck, self.phase);
        for i in 0..BLOCK {
            let step = (io.note.pitch.at(i) + set.tune.at(i)).to_hz() / self.rate;
            self.phase = (self.phase + step).fract();
            let x = self.phase * 2.0 - 1.0 + soften(self.phase, step);
            io.sound[i] = Stereo::both(x * set.level.at(i));
        }
    }
}

/// Rounds off the jump in each cycle, so high notes don't ring harshly.
fn soften<const V: usize>(phase: Wide<V>, step: Wide<V>) -> Wide<V> {
    let after = 1.0 - (phase / step).min(1.0);
    let before = 1.0 - ((1.0 - phase) / step).min(1.0);
    after * after - before * before
}

#[test]
fn plays_the_note() {
    let saw = Try::node("saw");
    assert_near(saw.note(69.0, 4.0).play(2.0).hz(0.0, 2.0) / 440.0, 1.0);
    assert_near(saw.note(69.0, 4.0).set("tune", 12.0).play(2.0).hz(0.0, 2.0) / 880.0, 1.0);
}

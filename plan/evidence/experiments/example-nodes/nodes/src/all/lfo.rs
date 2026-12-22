use kit::*;

choices!(Shape: Sine, Triangle, Saw, Square);

node! {
    id: "lfo", name: "LFO",
    about: "Moves a setting up and down in a repeating shape.",
    takes: [],
    gives: Control,
    settings: {
        shape: Choice(Shape) = Shape::Sine, "The shape of each cycle.";
        cycle: Beats(0.0625..64.0) = 4.0, "How long one cycle lasts.";
        start: Percent(0.0..100.0) = 0.0, "How far into the cycle it begins.";
    }
}

/// What it remembers between blocks.
struct State<const V: usize> {
    phase: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings = Settings<V>;

    fn new(_: SampleRate) -> Self {
        State { phase: Wide::ZERO }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Normally carry on from where it was, so changing `cycle` never makes it jump.
        // After a start or a jump, work it out from the beat, so it lines up with the music.
        let cycle = set.cycle.end();
        let carry_on = self.phase + io.beats / cycle;
        let line_up = io.age / cycle;
        self.phase = io.started.pick(line_up, carry_on).fract();

        let x = (self.phase + set.start.end() / 100.0).fract();
        io.control = match set.shape {
            Shape::Sine => (x * TAU).sin(),
            Shape::Triangle => 1.0 - ((x + 0.25).fract() - 0.5).abs() * 4.0,
            Shape::Saw => x * 2.0 - 1.0,
            Shape::Square => x.below(0.5).pick(Wide::ONE, -Wide::ONE),
        };
    }
}

#[test]
fn lines_up_with_the_beat() {
    let lfo = Try::node("lfo").set("cycle", 4.0);
    assert_near(lfo.control_at_beat(1.0), 1.0); // a quarter of the way: the top
    assert_near(lfo.control_at_beat(3.0), -1.0); // three quarters: the bottom
    assert_near(lfo.jump_to(101.0).control_at_beat(101.0), 1.0); // the same after a jump
}

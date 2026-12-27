use kit::*;

choices!(Shape: Sine, Triangle, Saw, Square);

node! {
    id: "lfo", name: "LFO",
    about: "Moves a setting up and down in a repeating shape, such as a wobble. In a Notes box it starts again with each note. On a track it goes on, the same for every note.",
    takes: [],
    gives: Control,
    settings: {
        shape: Choice(Shape) = Shape::Sine, "The wave: the shape of each cycle.";
        cycle as "Rate": Beats(0.0625..64.0) = 4.0, "How long one cycle lasts. For a slower movement, draw a curve along the song. A Free LFO can go slower too, but begins again when the song starts or loops.";
        start: Percent(0.0..100.0) = 0.0, "How far into the cycle it begins.";
        depth: Percent(0.0..100.0) = 100.0, "How much of the movement comes through.";
    }
}

/// What it remembers between blocks.
pub struct State<const V: usize> {
    turning: Turning<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State {
            turning: Turning::new(),
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Worked out from the beat, so it never drifts. Changing `cycle` doesn't make it jump.
        let turn = self.turning.turn(io, set.cycle.end());
        let x = (turn + set.start.end() / 100.0).fract();
        let shape = match set.shape.end() {
            Shape::Sine => (x * TAU).sin(),
            Shape::Triangle => 1.0 - ((x + 0.25).fract() - 0.5).abs() * 4.0,
            Shape::Saw => x * 2.0 - 1.0,
            Shape::Square => x.below(0.5).pick(Wide::ONE, -Wide::ONE),
        };
        io.control = shape * set.depth.end() / 100.0;
    }

    /// A new note begins on a voice that played another one.
    fn clear(&mut self, which: Which<V>) {
        self.turning.clear(which);
    }
}

#[test]
fn lines_up_with_the_beat() {
    let lfo = Try::node("lfo").set("cycle", 4.0);
    assert_near(lfo.control_at_beat(1.0), 1.0); // a quarter of the way: the top
    assert_near(lfo.control_at_beat(3.0), -1.0); // three quarters: the bottom
    assert_near(lfo.jump_to(1_000_001.0).control_at_beat(1_000_003.0), -1.0); // as exact after days of music
}

#[test]
fn never_drifts_or_jumps() {
    let lfo = Try::node("lfo").set("cycle", 4.0);
    let long = lfo.play(120.0).control; // a minute, played all the way through
    assert_near(*long.last().unwrap(), 0.0); // where it's steepest, so 3 ms out would show
    let changed = lfo.then(5.0, "cycle", 1.5).play(12.0).control;
    assert!(changed.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
}

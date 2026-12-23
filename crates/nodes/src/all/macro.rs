use kit::*;

node! {
    id: "macro", name: "Macro",
    about: "One knob that can move anything, other macros too.",
    takes: [],
    gives: Control,
    runs: Once,
    settings: {
        value: Percent(0.0..100.0) = 0.0, "Where the knob is. At 0 it moves nothing.";
    }
}

pub struct State<const V: usize>;

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        io.control = set.value.end() / 100.0;
    }
}

#[test]
fn gives_as_much_as_its_knob_says() {
    let knob = Try::node("macro");
    for (value, gives) in [(0.0, 0.0), (25.0, 0.25), (100.0, 1.0)] {
        assert_eq!(knob.set("value", value).control_at_beat(1.0), gives);
    }
}

#[test]
fn a_macro_moves_a_macro_that_moves_an_lfo() {
    let energy = Try::node("macro").set("value", 80.0).control_at_beat(1.0);
    let dirt = Try::node("macro").set("value", 10.0);
    let dirt = dirt.moves("value", 50.0, move |_| energy);
    let dirt = dirt.control_at_beat(1.0);
    assert_near(dirt, 0.5); // 10 %, and 80 % of 50 %
    let lfo = Try::node("lfo").set("depth", 0.0);
    let lfo = lfo.moves("depth", 100.0, move |_| dirt);
    assert_near(lfo.control_at_beat(1.0), 0.5); // the LFO is at its top there
}

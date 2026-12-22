use sdk::*;
node!(Macro, "macro", "Macro", Signal, "One knob that moves many things, including other macros.", { value: Ratio(0.0 .. 1.0) = 0.0, "The knob."; });
struct Macro<const L: usize>;
impl<const L: usize> Macro<L> { fn new(_: f32) -> Self { Self } }
impl<const L: usize> Dsp<L> for Macro<L> { fn run(&mut self, io: Io<L>) { *io.signal = io.p[0].0; } }

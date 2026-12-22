use sdk::*;
node!(Lfo, "lfo", "LFO", Signal, "A repeating wave.", { rate: Hz(0.02 .. 40.0) = 1.0, "Speed."; });
struct Lfo<const L: usize> { sr: f32, ph: f32 }
impl<const L: usize> Lfo<L> { fn new(sr: f32) -> Self { Self { sr, ph: 0.0 } } }
impl<const L: usize> Dsp<L> for Lfo<L> {
    fn run(&mut self, io: Io<L>) { self.ph = (self.ph + io.p[0].0[0] * B as f32 / self.sr).fract(); *io.signal = [(self.ph * std::f32::consts::TAU).sin(); L]; }
}

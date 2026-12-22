use sdk::*;
node!(Saw, "saw", "Saw", Audio, "A steady saw, added to its input.", { freq: Hz(20.0 .. 8000.0) = 110.0, "Pitch."; level: Ratio(0.0 .. 1.0) = 0.2, "Loudness."; });
struct Saw<const L: usize> { sr: f32, ph: [f32; L] }
impl<const L: usize> Saw<L> { fn new(sr: f32) -> Self { Self { sr, ph: [0.0; L] } } }
impl<const L: usize> Dsp<L> for Saw<L> {
    fn run(&mut self, io: Io<L>) {
        let (f, g) = (io.p[P::freq as usize], io.p[P::level as usize]);
        for (i, fr) in io.audio.iter_mut().enumerate() { for l in 0..L { self.ph[l] = (self.ph[l] + (f.0[l] + f.1[l] * i as f32) / self.sr).fract(); fr[l] += (2.0 * self.ph[l] - 1.0) * (g.0[l] + g.1[l] * i as f32); } }
    }
}

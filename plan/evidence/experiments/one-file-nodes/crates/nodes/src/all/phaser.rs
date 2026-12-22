use sdk::*;

node!(Phaser, "phaser", "Phaser", Audio, "Notches that sweep through the sound.", {
    rate:     Hz(0.02 .. 8.0)       = 0.4, "How fast the notches sweep.";
    centre:   Hz(100.0 .. 6000.0)   = 800.0, "Middle of the sweep.";
    depth:    Ratio(0.0 .. 1.0)     = 0.6, "How far it sweeps, up to two octaves each way.";
    feedback: Signed(-0.95 .. 0.95) = 0.3, "Sharper notches; negative moves them.";
    mix:      Ratio(0.0 .. 1.0)     = 0.5, "Dry to wet.";
});

struct Phaser<const L: usize> { sr: f32, phase: f32, z: [[f32; L]; 6], last: [f32; L] }

impl<const L: usize> Phaser<L> { fn new(sr: f32) -> Self { Self { sr, phase: 0.0, z: [[0.0; L]; 6], last: [0.0; L] } } }

impl<const L: usize> Dsp<L> for Phaser<L> {
    fn run(&mut self, io: Io<L>) {
        let p = |q: P| io.p[q as usize].0;
        self.phase = (self.phase + p(P::rate)[0] * B as f32 / self.sr).fract();
        let mut a = [0.0; L];
        for l in 0..L {
            let sweep = (std::f32::consts::TAU * (self.phase + 0.25 * (l % 2) as f32)).sin();
            let hz = (p(P::centre)[l] * (2.0 * p(P::depth)[l] * sweep).exp2()).min(self.sr * 0.45);
            let t = (std::f32::consts::PI * hz / self.sr).tan();
            a[l] = (t - 1.0) / (t + 1.0);
        }
        for frame in io.audio.iter_mut() {
            for l in 0..L {
                let mut x = frame[l] + self.last[l] * p(P::feedback)[l];
                for z in &mut self.z { let y = a[l] * x + z[l]; z[l] = x - a[l] * y; x = y; }
                self.last[l] = x;
                frame[l] += (x - frame[l]) * p(P::mix)[l];
            }
        }
    }
}

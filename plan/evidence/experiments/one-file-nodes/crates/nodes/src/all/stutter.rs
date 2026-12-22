use sdk::*;

node!(Stutter, "stutter", "Stutter", Audio, "Catches a slice and repeats it in time.", {
    slice:  Beats(0.03125 .. 1.0) = 0.25, "Length of the repeated slice.";
    hold:   Ratio(0.0 .. 1.0)     = 0.0, "Above half: catch and repeat. Below: pass through.";
    decay:  Ratio(0.0 .. 1.0)     = 0.0, "Each repeat gets quieter.";
    mix:    Ratio(0.0 .. 1.0)     = 1.0, "Dry to wet.";
});

const MAX: usize = 48_000 * 4;
struct Stutter<const L: usize> { sr: f32, buf: Vec<[f32; L]>, len: usize, pos: usize, on: bool, fade: f32 }

impl<const L: usize> Stutter<L> { fn new(sr: f32) -> Self { Self { sr, buf: vec![[0.0; L]; MAX], len: 1, pos: 0, on: false, fade: 0.0 } } }

impl<const L: usize> Dsp<L> for Stutter<L> {
    fn run(&mut self, io: Io<L>) {
        let p = |q: P| io.p[q as usize].0;
        let want = p(P::hold)[0] > 0.5;
        if want && !self.on { self.pos = 0; self.len = ((p(P::slice)[0] * 60.0 / io.cx.bpm * self.sr) as usize).clamp(64, MAX); }
        self.on = want;
        for frame in io.audio.iter_mut() {
            self.fade += ((want as u8 as f32) - self.fade) * 0.01858; // short ramp
            let (turn, at) = (self.pos / self.len, self.pos % self.len);
            if want && turn == 0 { self.buf[at] = *frame; }
            let edge = (at.min(self.len - 1 - at) as f32 / 48.0).min(1.0);
            let gain = (1.0 - p(P::decay)[0]).powi(turn.min(64) as i32) * if turn == 0 { 1.0 } else { edge };
            for l in 0..L { let wet = self.buf[at][l] * gain; frame[l] += (wet - frame[l]) * self.fade * p(P::mix)[l]; }
            self.pos += 1;
        }
    }
}

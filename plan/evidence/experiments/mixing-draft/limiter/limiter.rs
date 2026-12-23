use kit::*;

node! {
    id: "limiter", name: "Limiter",
    about: "Stops the sound going over a ceiling. It looks ahead, so the sound comes out a little late.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    delays: 3.0 ms,
    settings: {
        push:    Db(-12.0..24.0) = 0.0,  "Turns the sound up into the ceiling, or down away from it.";
        ceiling: Db(-24.0..0.0)  = -1.0, "The loudest it can get.";
        release: Ms(5.0..1000.0) = 80.0, "How quickly it lets go.";
    }
    shows: {
        turned_down: Db, "How far it's turning down now.";
    }
    test_with: { push: 12.0 }
}

/// How many samples either side it takes to see a peak between two samples.
const SIDE: usize = 6;

pub struct State<const V: usize> {
    rate: SampleRate,
    ahead: usize,
    line: Line<V>,
    /// The lowest gain needed in each of the last few blocks.
    lows: Box<[Wide<V>]>,
    /// The gain before it's smoothed, for the stretch it's averaged over.
    recent: Box<[Wide<V>]>,
    at: usize,
    gain: Wide<V>,
    between: [[f32; 2 * SIDE]; 3],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        let ahead = rate.samples(3.0);
        let between = std::array::from_fn(|p| {
            let w: [f32; 2 * SIDE] = std::array::from_fn(|k| {
                let t = k as f32 - (SIDE as f32 - 1.0) - (p + 1) as f32 / 4.0;
                let x = std::f32::consts::PI * t;
                x.sin() / x * (0.5 + 0.5 * (x / SIDE as f32).cos())
            });
            let sum: f32 = w.iter().sum();
            w.map(|x| x / sum)
        });
        State { rate, ahead, line: Line::new(ahead + 2 * SIDE), lows: vec![Wide::ONE; ahead.div_ceil(BLOCK) + 1].into(), recent: vec![Wide::ONE; ahead - SIDE].into(), at: 0, gain: Wide::ONE, between }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let up = self.rate.glide(set.release.end());
        let held = self.lows.iter().fold(Wide::ONE, |a, b| a.under(*b).pick(a, *b));
        let mut low = Wide::ONE;
        let mut sum = self.recent.iter().fold(Wide::ZERO, |a, b| a + *b);
        let share = 1.0 / self.recent.len() as f32;
        for i in 0..BLOCK {
            self.line.push(io.sound[i] * set.push.at(i).from_db());
            // The loudest at this sample and in the three places before the next one.
            let mut peak = self.line.ago(SIDE).loudest();
            for w in &self.between {
                let mut x = Stereo::SILENCE;
                for (k, w) in w.iter().enumerate() { x = x + self.line.ago(2 * SIDE - 1 - k) * Wide::all(*w); }
                let l = x.loudest(); peak = l.above(peak).pick(l, peak);
            }
            let need = (set.ceiling.at(i).from_db() / peak.max(1e-6)).min(1.0);
            low = need.under(low).pick(need, low);
            let goal = held.under(low).pick(held, low);
            let slow = self.gain + (1.0 - self.gain) * up;
            self.gain = goal.under(slow).pick(goal, slow);
            sum = sum + self.gain - self.recent[self.at];
            self.recent[self.at] = self.gain;
            self.at = (self.at + 1) % self.recent.len();
            io.sound[i] = self.line.ago(self.ahead) * (sum * share);
        }
        self.lows.rotate_left(1);
        *self.lows.last_mut().unwrap() = low;
        io.show(Shows::turned_down, -(sum * share).to_db());
    }
}

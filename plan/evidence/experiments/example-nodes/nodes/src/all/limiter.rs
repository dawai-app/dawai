use kit::*;

node! {
    id: "limiter", name: "Limiter",
    about: "Stops the sound going over a ceiling. It looks ahead, so the sound comes out a little late.",
    takes: [sound],
    gives: Sound,
    runs: Once,
    delays: 3.0 ms,
    settings: {
        push:    Db(0.0..24.0)   = 0.0,  "Turns the sound up into the ceiling.";
        ceiling: Db(-24.0..0.0)  = -1.0, "The loudest it can get.";
        release: Ms(5.0..1000.0) = 80.0, "How quickly it lets go.";
    }
    shows: {
        turned_down: Db, "How far it's turning down now.";
    }
    test_with: { push: 12.0 }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    ahead: usize,
    line: Line<V>,
    gain: Wide<V>,
    /// How far down it has to be, and for how many more samples.
    goal: Wide<V>,
    wait: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        let ahead = rate.samples(3.0);
        State { rate, ahead, line: Line::new(ahead), gain: Wide::ONE, goal: Wide::ONE, wait: Wide::ZERO }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let up = self.rate.glide(set.release.end());
        let down = Wide::all(6.0 / self.ahead as f32);
        for i in 0..BLOCK {
            let x = io.sound[i] * set.push.at(i).from_db();
            let top = set.ceiling.at(i).from_db();
            let need = (top / x.loudest().max(1e-6)).min(1.0);
            let new_goal = need.under(self.goal).or(self.wait.below(0.5));
            self.goal = new_goal.pick(need, self.goal);
            self.wait = new_goal.pick(Wide::all(self.ahead as f32 + 1.0), self.wait - 1.0);
            // Down in time for the loud moment to come out, and up slowly.
            let speed = self.goal.under(self.gain).pick(down, up);
            self.gain = self.gain + (self.goal - self.gain) * speed;
            self.line.push(x);
            let late = self.line.ago(self.ahead);
            // Whatever happens, never over.
            let safe = (top / late.loudest().max(1e-6)).min(1.0);
            self.gain = safe.under(self.gain).pick(safe, self.gain);
            io.sound[i] = late * self.gain;
        }
        io.show(Shows::turned_down, -self.gain.to_db());
    }
}

#[test]
fn never_goes_over_and_is_as_late_as_it_says() {
    let click = |t: f64| if (t * 48000.0).round() == 1000.0 { 0.5 } else { 0.0 };
    let heard = Try::node("limiter").set("push", 0.0).wave(click).play(0.5).sound;
    assert_eq!(heard.iter().position(|x| *x > 0.1), Some(1000 + 144)); // 3 ms at 48 kHz
    let bursts = |t: f64| (t * 90.0 * 6.283185).sin() as f32 * if t % 0.5 < 0.1 { 1.0 } else { 0.1 };
    let loud = Try::node("limiter").wave(bursts).play(4.0).sound;
    assert!(loud.iter().all(|x| x.abs() <= 0.8914)); // -1 dB
}

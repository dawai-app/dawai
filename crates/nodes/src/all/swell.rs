use kit::*;

node! {
    id: "swell", name: "Swell",
    about: "Each time its trigger hits, the sound starts from silence and rises to full. With a kick on another track as its trigger, that's pumping in a shape of your own.",
    takes: [sound, trigger],
    gives: Sound,
    settings: {
        time:      Ms(1.0..4000.0)     = 250.0, "How long it takes to rise back to full after a hit.";
        depth:     Percent(0.0..100.0) = 100.0, "How far down each hit takes it. At 100 % it starts from silence.";
        threshold: Db(-60.0..0.0)      = -30.0, "How loud its trigger must be to count as a hit. If hits are missed because the one before still rings, raise it.";
    }
}

/// How long the trigger has to be quiet before it can hit again, so that a low sound's own wave doesn't count.
const QUIET_MS: f32 = 20.0;
/// How long it takes to get down when it's hit. Any quicker would click.
const DROP_MS: f32 = 2.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    /// How far down it is: 0 is full, and 1 is as far as a hit takes it.
    down: Wide<V>,
    /// Which voices are still on their way down.
    dropping: Which<V>,
    /// How many more samples the trigger has to stay quiet before it can hit again.
    holding: Wide<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            down: Wide::ZERO,
            dropping: Which::NONE,
            holding: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let rate = self.rate;
        let quiet = rate.samples(QUIET_MS) as f32;
        let drop = 1.0 / rate.samples(DROP_MS) as f32;
        // A straight line, so that it's full again after exactly the time that's set.
        let rise = set
            .time
            .end()
            .map(|ms| 1.0 / rate.samples(ms).max(1) as f32);
        // Where the song jumps to, a hit counts at once.
        if io.jumped {
            self.holding = Wide::ZERO;
        }
        for i in 0..BLOCK {
            // With nothing connected to `trigger`, it listens to its own sound.
            let heard = io.trigger.map_or(io.sound[i], |t| t[i]).loudest();
            let loud = heard.above(set.threshold.at(i).from_db());
            let was_quiet = self.holding.below(0.5);
            self.dropping = self.dropping.or(loud.and(was_quiet));
            self.holding = loud.pick(quiet, (self.holding - 1.0).max(0.0));
            self.down = self
                .dropping
                .pick((self.down + drop).min(1.0), (self.down - rise).max(0.0));
            // A hair short of the bottom is the bottom, or rounding would make it a sample late.
            self.dropping = self.dropping.and(self.down.below(0.999));
            io.sound[i] = io.sound[i] * (1.0 - self.down * (set.depth.at(i) / 100.0));
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.down.clear(which);
        self.holding.clear(which);
        for v in 0..V {
            self.dropping.0[v] &= !which.0[v];
        }
    }
}

/// A steady sound, hit at these times, in seconds. Each hit lasts 10 ms.
#[cfg(test)]
fn hit_at(times: &'static [f64]) -> Try {
    let hits = move |t: f64| {
        let on = times.iter().any(|at| (*at..*at + 0.01).contains(&t));
        if on { 0.5 } else { 0.0 }
    };
    Try::node("swell").sound(0.8).trigger_wave(hits)
}

#[test]
fn each_hit_starts_it_from_silence_and_it_is_full_after_time() {
    for rate in [48_000.0, 96_000.0] {
        let swell = hit_at(&[0.1, 0.6]).set("time", 200.0).rate(rate);
        let heard = swell.play(2.0).sound;
        let at = |ms: f64| heard[(ms * rate / 1000.0).round() as usize];
        for hit in [100.0, 600.0] {
            assert_near(at(hit - 1.0), 0.8); // untouched until it's hit
            assert_near(at(hit + 1.0), 0.4); // on its way down, without a step
            assert_near(at(hit + 2.0), 0.0);
            assert_near(at(hit + 102.0), 0.4); // half way up a straight line
            assert_near(at(hit + 203.0), 0.8);
        }
    }
}

#[test]
fn depth_is_how_far_down_a_hit_takes_it() {
    let swell = hit_at(&[0.1]).set("time", 200.0).set("depth", 25.0);
    let heard = swell.play(1.0).sound;
    assert_near(heard[48 * 102], 0.6);
    let none = hit_at(&[0.1]).set("depth", 0.0).play(1.0).sound;
    assert!(none.iter().all(|x| *x == 0.8));
}

#[test]
fn a_long_low_note_on_its_trigger_is_one_hit() {
    let low = |t: f64| (t * 60.0 * f64::from(TAU)).cos() as f32;
    let swell = Try::node("swell").sound(0.8).set("time", 100.0);
    let heard = swell.trigger_wave(low).play(2.0).sound;
    assert!(heard[48 * 110..].iter().all(|x| *x == 0.8));
}

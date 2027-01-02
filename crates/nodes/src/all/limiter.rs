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
        turned_down: Db(0.0..24.0), "How far it's turning down now.";
    }
    test_with: { push: 12.0 }
}

/// How long it stays down after a peak before it lets go. A low note peaks twice in each cycle, and letting go in between
/// would bend its shape, which is heard as distortion. This reaches from one peak to the next down to about 42 Hz.
const HOLD_MS: f32 = 9.0;

/// How far it turns down is kept as a cut: 0 is not at all, and 1 is all the way to silence.
pub struct State<const V: usize> {
    rate: SampleRate,
    /// How many samples late the sound is, and that much of it.
    late: usize,
    line: Line<V>,
    peaks: Peaks<V>,
    /// The deepest cut that's needed anywhere in what it can see.
    deepest: Deepest<V>,
    /// The cut before it's smoothed, now and for the stretch it's averaged over.
    cut: Wide<V>,
    recent: Box<[Wide<V>]>,
    at: usize,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        let late = rate.samples(3.0);
        // A peak is known a few samples late, and the average has to have got there by the time it comes out.
        let ahead = late - Peaks::<V>::LATE;
        State {
            rate,
            late,
            line: Line::new(late),
            peaks: Peaks::new(),
            deepest: Deepest::new(ahead + rate.samples(HOLD_MS)),
            cut: Wide::ZERO,
            recent: vec![Wide::ZERO; ahead].into(),
            at: 0,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            io.sound[i] = io.sound[i] * set.push.at(i).from_db();
        }
        let peaks = self.peaks.next(&io.sound);
        let stays = 1.0 - self.rate.glide(set.release.end());
        // Added up again in every block, so that rounding never builds up.
        let mut sum = self.recent.iter().fold(Wide::ZERO, |sum, cut| sum + *cut);
        let share = 1.0 / self.recent.len() as f32;
        for i in 0..BLOCK {
            let need = 1.0 - set.ceiling.at(i).from_db() / peaks[i].max(1e-6);
            let deepest = self.deepest.next(need.max(0.0));
            // Down at once and slowly back.
            self.cut = deepest.max(self.cut * stays);
            sum = sum + self.cut - self.recent[self.at];
            self.recent[self.at] = self.cut;
            self.at = (self.at + 1) % self.recent.len();
            // The average goes down evenly over the time it looks ahead, which is far smoother than all at once.
            self.line.push(io.sound[i]);
            io.sound[i] = self.line.ago(self.late) * (1.0 - (sum * share).max(0.0));
        }
        self.cut = self.cut.unless_tiny();
        io.show(Shows::turned_down, -(1.0 - sum * share).to_db());
    }
}

/// The largest of the last so many numbers, with as little work however many that is. They're taken in rounds: the
/// largest so far in this round, and what was the largest from each place on in the one before.
struct Deepest<const V: usize> {
    round: Box<[Wide<V>]>,
    at: usize,
    so_far: Wide<V>,
}

impl<const V: usize> Deepest<V> {
    fn new(many: usize) -> Self {
        Deepest {
            round: vec![Wide::ZERO; many].into(),
            at: 0,
            so_far: Wide::ZERO,
        }
    }

    fn next(&mut self, x: Wide<V>) -> Wide<V> {
        self.so_far = self.so_far.max(x);
        self.round[self.at] = x;
        self.at += 1;
        if self.at < self.round.len() {
            return self.so_far.max(self.round[self.at]);
        }
        let all = self.so_far;
        for i in (1..self.round.len()).rev() {
            self.round[i - 1] = self.round[i - 1].max(self.round[i]);
        }
        (self.at, self.so_far) = (0, Wide::ZERO);
        all
    }
}

#[test]
fn is_late_by_exactly_what_it_says_and_leaves_the_rest_alone() {
    for (rate, late) in [(48_000.0, 144), (96_000.0, 288), (44_100.0, 132)] {
        // Never near the ceiling, and different at every sample.
        let sound = move |t: f64| ((t * 3000.0).sin() * 0.4 + (t * 700.0).cos() * 0.3) as f32;
        let limiter = Try::node("limiter").rate(rate).set("push", 0.0);
        let heard = limiter.wave(sound).play(1.0).sound;
        assert!(heard[..late].iter().all(|x| *x == 0.0));
        for i in late..heard.len() {
            assert_eq!(heard[i], sound((i - late) as f64 / rate));
        }
    }
}

#[test]
fn nothing_goes_over_the_ceiling_and_it_lets_go() {
    // 12 dB too loud for a quarter of a second, and then quiet.
    let loud = |t: f64| if t < 0.25 { 2.0 } else { 0.1 };
    let tone = move |t: f64| (t * 440.0 * TAU as f64).sin() as f32 * loud(t);
    let limiter = Try::node("limiter").set("push", 6.0).set("ceiling", -6.0);
    let heard = limiter.set("release", 50.0).wave(tone).play(2.0);
    let loudest = |part: &[f32]| part.iter().fold(0f32, |most, x| most.max(x.abs()));
    let near = loudest(&heard.sound[..12_000]) / 10f32.powf(-6.0 / 20.0);
    assert!((0.95..1.001).contains(&near), "{near}");
    // Long after, it's back to what `push` alone makes of it.
    assert_near(
        loudest(&heard.sound[40_000..]),
        0.1 * 10f32.powf(6.0 / 20.0),
    );
    assert!(heard.shown[0] < 0.1);
}

#[test]
fn a_low_note_that_is_pushed_hard_keeps_its_shape() {
    // 50 Hz and 11 dB too loud. If it let go between the tops, the sides of the tone would swell.
    let tone = |t: f64| (t * 50.0 * TAU as f64).sin() as f32 * 0.9;
    let heard = Try::node("limiter").wave(tone).play(4.0).sound;
    let ceiling = 10f32.powf(-1.0 / 20.0);
    for i in 48_000..heard.len() {
        let wants = ceiling * tone((i - 144) as f64 / 48_000.0) / 0.9;
        assert!((heard[i] - wants).abs() < 1e-3);
    }
}

#[test]
fn either_side_alone_can_turn_it_down_and_both_go_together() {
    let tone = |t: f64| (t * 440.0 * TAU as f64).sin() as f32;
    let limiter = Try::node("limiter").set("push", 0.0);
    let loudest = |part: &[f32]| part.iter().fold(0f32, |most, x| most.max(x.abs()));
    for sides in [[2.0, 0.2], [0.2, 2.0]] {
        let heard = limiter
            .stereo(move |t| sides.map(|side| side * tone(t)))
            .play(2.0);
        let [left, right] = [&heard.sound, &heard.right].map(|side| loudest(&side[24_000..]));
        assert_near(left.max(right), 10f32.powf(-1.0 / 20.0));
        assert_near(left.min(right) / left.max(right), 0.1); // so nothing moves to one side
    }
}

#[test]
fn release_is_how_quickly_it_lets_go() {
    // Far too loud for a quarter of a second, and then a steady quiet level that shows how far it's still turned down.
    let limiter = Try::node("limiter").set("push", 0.0);
    let limiter = limiter.wave(|t| if t < 0.25 { 2.0 } else { 0.1 });
    for ms in [50, 100] {
        let heard = limiter.set("release", ms as f32).play(2.0).sound;
        let cut = |sample: usize| 1.0 - heard[sample] / 0.1;
        // About a third of it is left each time that `release` goes by.
        assert_near(cut(13_500 + 48 * ms) / cut(13_500), 0.368);
    }
}

use kit::*;

node! {
    id: "phaser", name: "Phaser",
    about: "Takes narrow dips out of a sound. Moving them makes it sweep and swirl.",
    takes: [sound],
    gives: Sound,
    settings: {
        centre:   Hz(50.0..10000.0) fast   = 800.0, "The middle of the dips. Connect an LFO here to sweep them.";
        dips as "Notches": Count(1.0..6.0) = 2.0, "How many pitches it takes away.";
        feedback: Percent(-90.0..90.0)     = 0.0,   "How much goes round again. Above 0 % it rings between the dips, and below 0 % the dips get narrow.";
        mix:      Percent(0.0..100.0)      = 100.0, "How much of it is heard, against the sound as it came.";
    }
}

/// How long a filter takes to join or leave, when `dips` changes. At once, it would click.
const TURN_MS: f32 = 5.0;
/// The soonest the sound with dips is turned all the way up, when `feedback` changes. What still rings is up to ten times
/// as loud as what came in, and only being turned down hides it. At once, going from 90 % to 0 was 10 dB louder.
const RISE_MS: f32 = 200.0;
const FILTERS: usize = 6;

pub struct State<const V: usize> {
    rate: SampleRate,
    filters: [Filter<V>; FILTERS],
    /// How much of each filter is heard, from 0 to 1. Below 0 for a voice that hasn't begun.
    share: [Wide<V>; FILTERS],
    /// What the sound with dips was multiplied by at the end of the last block. Below 0 for a voice that hasn't begun.
    gain: Wide<V>,
}

/// Changes nothing up to 12 dB over full level, and holds what's louder. A `centre` that moves very fast can feed the
/// ringing.
fn limit<const V: usize>(y: Stereo<V>) -> Stereo<V> {
    y.each(|_, x| {
        let m = (x.abs() * 0.25).max(1.0);
        x * ((2.0 - 1.0 / m) / m)
    })
}

/// What the sum of the sound and its turned copy is multiplied by. Between keeping the lows as loud as they came and
/// keeping noise as loud: `((1 - feedback) / 2)` to the power of 0.75.
fn loudness<const V: usize>(feedback: Wide<V>) -> Wide<V> {
    ((1.0 - feedback / 100.0) / 2.0).map(|x| (x * x.sqrt()).sqrt())
}

impl<const V: usize> State<V> {
    /// What the filters are about to give, when `f` of it goes round with what `came` in.
    ///
    /// It has to be this sample's own output. Sent round a sample late, it rang between the dips that feedback below 0 %
    /// should only narrow, up to 20 dB louder than what came in. A filter's output is so much of its input, plus what it
    /// remembers. So the filters are tried with silence for the one, and a new one with 1 for the other.
    fn ahead(&self, came: Stereo<V>, f: Wide<V>, edge: &Edge<V>) -> Stereo<V> {
        let one = Filter::new()
            .next(Stereo::both(Wide::all(1.0)), edge)
            .band
            .left;
        let mut direct = Wide::all(1.0);
        let mut remembered = Stereo::SILENCE;
        for (filter, share) in self.filters.iter().zip(&self.share) {
            // One that nothing is heard of changes neither.
            if share.above(0.0).any() {
                let by = *share * -4.0;
                let bands = filter.clone().next(remembered, edge);
                remembered = remembered + bands.band * by;
                direct = direct * (1.0 + one * by);
            }
        }
        (came * direct + remembered) * (1.0 / (1.0 - f * direct))
    }
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            filters: [(); FILTERS].map(|_| Filter::new()),
            share: [Wide::all(-1.0); FILTERS],
            gain: Wide::all(-1.0),
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let turn = 1000.0 / (TURN_MS * self.rate.0);
        let from = self
            .gain
            .below(0.0)
            .pick(loudness(set.feedback.at(0)), self.gain);
        let rise = BLOCK as f32 * 1000.0 / (RISE_MS * self.rate.0);
        let to = loudness(set.feedback.at(BLOCK - 1)).min(from + rise);
        self.gain = to;
        for i in 0..BLOCK {
            let edge = Edge::new(self.rate, set.centre.at(i), Wide::all(0.5));
            let came = io.sound[i];
            let dips = set.dips.at(i);
            for (k, share) in self.share.iter_mut().enumerate() {
                let wanted = dips.above(k as f32 + 0.5).pick(1.0, 0.0);
                let near = *share + (wanted - *share).max(-turn).min(turn);
                *share = share.below(0.0).pick(wanted, near);
            }
            let f = set.feedback.at(i) / 100.0;
            // With nothing going round, there's nothing to work out ahead.
            let u = if f.abs().above(0.0).any() {
                came + limit(self.ahead(came, f, &edge)) * f
            } else {
                came
            };
            let mut y = u;
            for (filter, share) in self.filters.iter_mut().zip(&self.share) {
                // Twice the band over the peak taken away leaves it as loud at every pitch, only turned in its cycle.
                let bands = filter.next(y, &edge);
                y = y + bands.band * (*share * -4.0);
            }

            let gain = from + (to - from) * ((i + 1) as f32 / BLOCK as f32);
            let mix = set.mix.at(i) / 100.0;
            io.sound[i] = came * (1.0 - mix) + (u + y) * (gain * mix);
        }
        for filter in &mut self.filters {
            filter.settle();
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for filter in &mut self.filters {
            filter.clear(which);
        }
        for share in &mut self.share {
            *share = which.pick(-1.0, *share);
        }
        self.gain = which.pick(-1.0, self.gain);
    }
}

/// How much louder a tone of this pitch comes out, once the filters have settled.
#[cfg(test)]
fn gain(phaser: &Try, hz: f64) -> f32 {
    let tone = phaser.wave(move |t| (t * hz * TAU as f64).sin() as f32);
    tone.play(4.0).loud(3.0, 4.0) / 0.5f32.sqrt()
}

#[cfg(test)]
fn noise(t: f64) -> f32 {
    let random = kit::engine::mix((t * 48_000.0).round() as u32, 1);
    (f64::from(random) / f64::from(u32::MAX) * 2.0 - 1.0) as f32 * 0.25
}

#[test]
fn the_dips_are_where_they_should_be_and_move_with_the_centre() {
    for octaves in [1.0, 2.0] {
        let phaser = Try::node("phaser").set("centre", 1000.0 * octaves as f32);
        for hz in [414.0, 2414.0] {
            let heard = gain(&phaser, hz * octaves);
            assert!(heard < 0.056, "{} Hz: {heard} times", hz * octaves);
        }
        let middle = gain(&phaser, 1000.0 * octaves);
        assert!(middle > 1.0, "the middle: {middle} times");
    }
}

#[test]
fn it_never_runs_away() {
    let came = |t: f64| if t < 5.0 { noise(t) } else { 0.0 };
    // 50 Hz to 10,000 Hz is 91.7 semitones, around 707 Hz.
    let phaser = Try::node("phaser").alone().wave(came);
    let phaser = phaser.set("dips", 6.0).set("centre", 707.1);
    let phaser = phaser.moves("centre", 45.86, |t| (t * 2000.0 * TAU as f64).sin() as f32);
    for feedback in [90.0, -90.0] {
        let heard = phaser.set("feedback", feedback).play(12.1).sound;
        let (playing, after) = heard.split_at(6 * 48_000);
        // What isn't a number isn't under 16 either.
        assert!(playing.iter().all(|x| x.abs() < 16.0), "it ran away");
        assert!(
            playing[..240_000].iter().any(|x| x.abs() > 0.1),
            "nothing was heard"
        );
        assert!(
            after.iter().all(|x| x.abs() < 0.001),
            "it still rings a second later"
        );
    }
}

#[test]
fn it_is_about_as_loud_as_what_came_in() {
    let low = |t: f64| (t * 110.0 * TAU as f64).sin() as f32 * 0.25;
    for (name, came) in [("noise", noise as fn(f64) -> f32), ("110 Hz", low)] {
        let phaser = Try::node("phaser").wave(came);
        let [out, was] = [100.0, 0.0].map(|mix| phaser.set("mix", mix).play(8.0).loud(1.0, 8.0));
        let db = 20.0 * (out / was).log10();
        assert!(db.abs() < 2.0, "{name}: {db} dB");
    }
}

/// What goes round a sample late made noise at -90 % come out 12 dB louder.
#[test]
fn feedback_does_not_make_it_much_louder() {
    for (dips, feedback) in [(2.0, 90.0), (6.0, 90.0), (2.0, -90.0), (6.0, -90.0)] {
        let phaser = Try::node("phaser")
            .set("dips", dips)
            .set("feedback", feedback);
        let [out, was] =
            [100.0, 0.0].map(|mix| phaser.wave(noise).set("mix", mix).play(4.0).loud(1.0, 4.0));
        assert!(
            out < was * 1.15,
            "{dips} dips, {feedback} %: {} times",
            out / was
        );
        // Between the dips that -90 % narrows, nothing is louder than it came.
        for hz in [800.0, 4823.0, 19_674.0] {
            let heard = gain(&phaser, hz);
            assert!(
                feedback > 0.0 || heard < 1.1,
                "{dips} dips, {hz} Hz: {heard} times"
            );
        }
    }
}

#[test]
fn changing_dips_does_not_click() {
    let tone = |t: f64| (t * 60.0 * TAU as f64).sin() as f32 * 0.5;
    let phaser = Try::node("phaser").wave(tone).set("dips", 1.0);
    let heard = phaser.then(1.0, "dips", 6.0).play(2.0).sound;
    for (i, pair) in heard.windows(2).enumerate().skip(2400) {
        let step = (pair[1] - pair[0]).abs();
        assert!(step < 0.02, "sample {i}: a step of {step}");
    }
}

#[test]
fn less_feedback_does_not_let_the_ringing_out() {
    let ringing = |t: f64| (t * 200.0 * TAU as f64).sin() as f32 * 0.25;
    let phaser = Try::node("phaser").set("centre", 200.0).wave(ringing);
    let phaser = phaser.set("feedback", 90.0);
    for feedback in [0.0, -90.0] {
        let heard = phaser.then(2.0, "feedback", feedback).play(4.0).sound;
        let [before, after] = [&heard[36_000..47_000], &heard[47_000..]]
            .map(|part| part.iter().fold(0.0f32, |top, x| top.max(x.abs())));
        assert!(
            after < before * 1.15,
            "to {feedback} %: from {before} to {after}"
        );
    }
}

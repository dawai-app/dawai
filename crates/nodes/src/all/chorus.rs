use kit::*;

node! {
    id: "chorus", name: "Chorus",
    about: "Adds a slightly detuned copy that sways, so that one sound is thicker and wider, like several.",
    takes: [sound],
    gives: Sound,
    settings: {
        time:     Ms(1.0..30.0)         = 12.0, "How late the second copy of the sound is, on average.";
        cycle:    Beats(0.0625..64.0)   = 4.0,  "How long it takes to sway once.";
        depth:    Percent(0.0..100.0)   = 50.0, "How far it sways. At 0 % it stands still.";
        feedback: Percent(-90.0..90.0)  = 0.0,  "How much goes round again. It makes the sound ring. With a short time, that's a flanger.";
        mix:      Percent(0.0..100.0)   = 50.0, "How much of the copy is heard, against the sound as it came.";
    }
}

/// The longest `time`, in ms, and how much longer the sway can make it.
const LONGEST_MS: f32 = 30.0;
const SWAY: f32 = 0.9;
/// How far the distance moves in one sample at most, so nothing clicks.
const MOVES: f32 = 0.5;
/// The soonest the copy is turned all the way up again when `feedback` is turned down. What still rings is up to ten
/// times as loud as what came in, and only being turned down hides it.
const RISE_MS: f32 = 200.0;
/// From what the copy is multiplied by at 90 % to what it is at 0 %: `1 / √(1 - 0.9²)`.
const RISE: f32 = 2.294;

pub struct State<const V: usize> {
    rate: SampleRate,
    line: Line<V>,
    turning: Turning<V>,
    /// How many samples back each side reads. 0 for a voice that's new.
    distance: [Wide<V>; 2],
    /// Where each side was heading at the end of the last block.
    end: [Wide<V>; 2],
    /// What `feedback` had the copy multiplied by at the last sample. Below 0 for a voice that hasn't begun.
    gain: Wide<V>,
    /// The most `gain` is multiplied by from one sample to the next.
    climb: f32,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            line: Line::new(rate.samples(LONGEST_MS * (1.0 + SWAY)) + 8),
            turning: Turning::new(),
            distance: [Wide::ZERO; 2],
            end: [Wide::ZERO; 2],
            gain: Wide::all(-1.0),
            climb: RISE.powf(1.0 / rate.samples(RISE_MS) as f32),
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // Where each side reads at the end of this block. The right is a quarter of a cycle ahead of the left.
        let turn = self.turning.turn(io, set.cycle.end());
        let middle = set.time.end() * (self.rate.0 / 1000.0);
        let sway = set.depth.end() * (SWAY / 100.0);
        let to = [turn, turn + 0.25].map(|turn| middle * (1.0 + sway * turn.sin_turn()));
        let new = self.distance[0].below(1.0);
        let from = [0, 1].map(|side| new.pick(to[side], self.end[side]));
        self.end = to;

        for i in 0..BLOCK {
            let gone = (i + 1) as f32 / BLOCK as f32;
            for side in 0..2 {
                let want = from[side] + (to[side] - from[side]) * gone;
                let now = self.distance[side]
                    .below(1.0)
                    .pick(want, self.distance[side]);
                self.distance[side] = now + (want - now).max(-MOVES).min(MOVES);
            }
            // The newest in the line is still the sample before this one.
            let [left, right] = self.distance;
            let late = Stereo {
                left: self.line.between(left - 1.0).left,
                right: self.line.between(right - 1.0).right,
            };

            let came = io.sound[i];
            let feedback = set.feedback.at(i) / 100.0;
            let round = late.each(|_, x| unless_tiny(limit(x) * feedback));
            self.line.push(came.each(|_, x| number(x)) + round);

            // As loud as what came in, whatever `mix` and `feedback` are. With `mix` at 0 it's exactly what came in.
            let mix = set.mix.at(i) / 100.0;
            let dry = 1.0 - mix;
            let norm = 1.0 / (dry * dry + mix * mix).map(f32::sqrt);
            // Down at once, and up again gently, or what still rings from before would come out far louder.
            let gain = (1.0 - feedback * feedback).map(f32::sqrt);
            let near = gain.min(self.gain * self.climb);
            self.gain = self.gain.below(0.0).pick(gain, near);
            let wet = mix * self.gain;
            io.sound[i] = (came * dry + late * wet) * norm;
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.line.clear(which);
        self.turning.clear(which);
        for distance in &mut self.distance {
            distance.clear(which);
        }
        self.gain = which.pick(-1.0, self.gain);
    }
}

/// What isn't a number, or is endless, is 0. Otherwise it would go round for good.
fn number<const V: usize>(x: Wide<V>) -> Wide<V> {
    x.map(|x| if x.is_finite() { x } else { 0.0 })
}

/// Exactly 0 once it's this small. Fading for ever would take a processor many times as long.
fn unless_tiny<const V: usize>(x: Wide<V>) -> Wide<V> {
    x.abs().below(1e-9).pick(0.0, x)
}

/// Up to 4 (+12 dB) it's as it was. Above that it bends, and never gets past 8.
fn limit<const V: usize>(x: Wide<V>) -> Wide<V> {
    let over = (x.abs() / 4.0).max(1.0);
    x * ((2.0 - 1.0 / over) / over)
}

/// Samples in a second, where a test says nothing else.
#[cfg(test)]
const RATE: f64 = 48_000.0;

/// Something like noise, from -1 to 1, and the same every time.
#[cfg(test)]
fn hiss(t: f64) -> f32 {
    let x = (t * RATE).round() as u32;
    let x = (x ^ (x >> 7)).wrapping_mul(0x9E37_79B9);
    let x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32 * 2.0 - 1.0
}

#[cfg(test)]
fn loudest(sound: &[f32]) -> f32 {
    sound.iter().fold(0.0, |most, x| x.abs().max(most))
}

#[test]
fn it_sways_on_the_beat() {
    // A click at beat 1, where it's furthest, and at beat 3, where it's nearest.
    for (beat, ms) in [(1.0, 17.4), (3.0, 6.6)] {
        let at = (beat * 24_000.0) as usize;
        let click = move |t: f64| ((t * RATE).round() == at as f64) as u8 as f32;
        let heard = Try::node("chorus").set("mix", 100.0).wave(click).play(4.0);
        let after = &heard.sound[at..at + 2_000];
        let most = loudest(after);
        let found = after.iter().position(|x| x.abs() == most).unwrap();
        let off = found as f64 / 48.0 - ms;
        assert!(most > 0.3 && off.abs() < 0.2, "beat {beat}: {found} later");
    }
}

#[test]
fn its_wide_and_as_loud_as_what_came_in() {
    let heard = Try::node("chorus").wave(hiss).play(8.0);
    assert!(
        heard
            .sound
            .iter()
            .zip(&heard.right)
            .any(|(l, r)| (l - r).abs() > 0.1)
    );
    for side in [&heard.sound, &heard.right] {
        let rms = (side.iter().map(|x| x * x).sum::<f32>() / side.len() as f32).sqrt();
        let db = 20.0 * (rms / (1.0f32 / 3.0).sqrt()).log10();
        assert!(db.abs() < 1.5, "{db} dB");
    }
}

#[test]
fn turning_it_doesnt_click() {
    let tone = |t: f64| 0.5 * (t * 60.0 * f64::from(TAU)).sin() as f32;
    for (id, low, high) in [
        ("time", 1.0, 30.0),
        ("depth", 0.0, 100.0),
        ("cycle", 0.0625, 64.0),
        ("mix", 0.0, 100.0),
    ] {
        let track = Try::node("chorus").set(id, low).wave(tone);
        let heard = track.then(2.0, id, high).then(4.0, id, low).play(6.0);
        for side in [&heard.sound, &heard.right] {
            let jumps = side.windows(2).map(|w| (w[1] - w[0]).abs());
            let most = jumps.fold(0.0f32, f32::max);
            assert!(most < 0.02, "{id}: it jumped by {most}");
        }
    }
}

#[test]
fn it_never_runs_away() {
    let noise = |t: f64| if t < 5.0 { 0.25 * hiss(t) } else { 0.0 };
    for feedback in [90.0, -90.0] {
        let track = Try::node("chorus").set("feedback", feedback).wave(noise);
        let heard = track.play(15.0);
        for side in [&heard.sound, &heard.right] {
            assert!(loudest(side) < 16.0);
            assert!(loudest(&side[7 * RATE as usize..]) < 0.001);
        }
    }
}

#[test]
fn less_feedback_does_not_let_the_ringing_out() {
    // Tones that ring at these times when the copy stands still, so that what goes round is at its loudest.
    for (ms, hz) in [(30.0, 200.0), (2.0, 500.0)] {
        for depth in [0.0, 50.0] {
            let tone = move |t: f64| 0.25 * (t * hz * f64::from(TAU)).sin() as f32;
            let track = Try::node("chorus").set("time", ms).set("depth", depth);
            let track = track.set("mix", 100.0).set("feedback", 90.0).wave(tone);
            for feedback in [0.0, -90.0] {
                // At 2 s, where the sway is at its middle.
                let heard = track.then(4.0, "feedback", feedback).play(5.0);
                for side in [&heard.sound, &heard.right] {
                    let before = loudest(&side[72_000..96_000]);
                    // The 100 ms in which what rang comes out. Later the sway alone makes it louder and quieter.
                    let after = loudest(&side[96_000..100_800]);
                    assert!(
                        after < before * 1.2,
                        "{ms} ms, depth {depth}, to {feedback} %: from {before} to {after}"
                    );
                }
            }
        }
    }
}

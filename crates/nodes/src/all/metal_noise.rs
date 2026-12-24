use kit::*;

node! {
    id: "metal_noise", name: "Metal noise",
    about: "Ringing metal for hi-hats, cymbals and cowbells. In its Notes box, set until to The end, or a short note cuts it off.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:  Semitones(-24.0..24.0)   = 0.0,    "Moves the metal's own pitches up or down. Which note is played makes no difference.";
        tone:  Hz(200.0..16000.0)       = 7000.0, "Takes away what's below this. High is a thin hat, low is a cowbell or a gong.";
        decay: Ms(5.0..5000.0)          = 60.0,   "How long it rings. 60 ms is a closed hat, 400 ms an open one, 2 s a cymbal.";
        level: Level(-60.0..6.0) fast   = -6.0,   "How loud it is.";
    }
}

/// The six pitches of an old drum machine's metal, in Hz. No two fit together.
const PITCHES: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];
/// What each square's share of the note's `luck` is, so that every hit begins them somewhere else.
const SHARES: [f32; 6] = [1.0, 3.0, 7.0, 11.0, 17.0, 23.0];
/// How strong it's made, whatever `tone` has left of it, before the fade and `level`. Its peaks are sharp: at 0.25 a hit
/// at the starting values passed full level by 2 dB.
const STRENGTH: f32 = 0.125;
/// How quickly what was left of the last hit goes, when a new one cuts it off. Only outside a Notes box, where one voice
/// plays every hit.
const CUT_MS: f32 = 1.0;
/// `done` for a voice that has had no note yet.
const NEVER: f64 = 2.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    /// What's left of the last hit one sample on, as a share of what was left.
    cuts: f32,
    squares: [Square<V>; 6],
    highs: [Filter<V>; 2],
    /// How far through its ringing it is: 1 when it has ended.
    done: [f64; V],
    /// What the sound was turned up by at the end of the last block. Below 0 for a hit that hasn't begun.
    gain: Wide<V>,
    /// The sound as it last went out, before `level`.
    last: Wide<V>,
    /// What was left of the last hit when this one came. It dies away instead of stopping dead, which would click.
    left: Wide<V>,
}

/// What to turn the sound up by, so that `tone` changes its colour and hardly how loud it is. What the two filters leave
/// of six full squares is near the square root of this, by sums.
fn gain<const V: usize>(tune: Wide<V>, tone: Wide<V>) -> Wide<V> {
    let pitches: f32 = PITCHES.iter().sum();
    let left = (tune / 12.0).pow2() * (0.4 * pitches) / tone * (0.78 - tone / 26_000.0);
    STRENGTH / left.map(f32::sqrt)
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            cuts: 1.0 - rate.glide(Wide::<1>::all(CUT_MS)).0[0],
            squares: [(); 6].map(|_| Square::new(rate)),
            highs: [Filter::new(), Filter::new()],
            done: [NEVER; V],
            gain: Wide::all(-1.0),
            last: Wide::ZERO,
            left: Wide::ZERO,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        // A hit begins the six tones where the note's luck says, and nothing is remembered of the one before. The note's
        // pitch, length and strength aren't looked at.
        for (square, share) in self.squares.iter_mut().zip(SHARES) {
            square.begin(io.started, (io.note.luck * share).fract());
        }
        for high in &mut self.highs {
            high.clear(io.started);
        }
        self.left = io.started.pick(self.last, self.left);
        self.gain = io.started.pick(-1.0, self.gain);
        for v in 0..V {
            if io.started.0[v] {
                let since_ms = io.note.since[v] * 1000.0;
                self.done[v] = (since_ms / f64::from(set.decay.at(0).0[v])).min(1.0);
            }
        }

        let from = self
            .gain
            .below(0.0)
            .pick(gain(set.tune.at(0), set.tone.at(0)), self.gain);
        let to = gain(set.tune.at(BLOCK - 1), set.tone.at(BLOCK - 1));
        self.gain = to;

        let a_second = f64::from(self.rate.0);
        let flat = Wide::all(0.5f32.sqrt());
        for i in 0..BLOCK {
            let moved = (set.tune.at(i) / 12.0).pow2();
            let mut metal = Wide::ZERO;
            for (square, hz) in self.squares.iter_mut().zip(PITCHES) {
                metal = metal + square.next(moved * hz, 0.5, 0.0);
            }
            let edge = Edge::new(self.rate, set.tone.at(i), flat);
            let mut high = Stereo::both(metal);
            for filter in &mut self.highs {
                high = filter.next(high, &edge).high;
            }
            // It dies away quickly at first and then ever more gently, and gets to nothing exactly at the end.
            let decay = set.decay.at(i);
            let mut ring = Wide::ZERO;
            for v in 0..V {
                if self.done[v] < 1.0 {
                    let to_go = (1.0 - self.done[v]) as f32;
                    ring.0[v] = to_go * to_go;
                    self.done[v] += 1000.0 / (f64::from(decay.0[v]) * a_second);
                    // A hair short of the end is the end, or rounding would leave one more sample.
                    if self.done[v] > 1.0 - 1e-9 {
                        self.done[v] = 1.0;
                    }
                }
            }
            let gain = from + (to - from) * ((i + 1) as f32 / BLOCK as f32);
            self.last = high.left * gain * ring + self.left;
            io.sound[i] = Stereo::both(self.last * set.level.at(i));
            // Put to 0 once there's nothing to hear of it, before it gets so small that it's slow to work with.
            self.left = self.left.abs().above(1e-6).pick(self.left * self.cuts, 0.0);
        }
        for v in 0..V {
            io.finished.0[v] = self.done[v] == 1.0;
        }
        // Every hit ends by itself, so a Notes box that plays to the end of the sound plays all of it.
        io.will_finish = Which::ALL;
    }

    fn clear(&mut self, which: Which<V>) {
        for v in 0..V {
            if which.0[v] {
                self.done[v] = NEVER;
            }
        }
        for square in &mut self.squares {
            square.begin(which, 0.0);
        }
        for high in &mut self.highs {
            high.clear(which);
        }
        self.gain = which.pick(-1.0, self.gain);
        self.last.clear(which);
        self.left.clear(which);
    }
}

/// How much of this pitch is in the sound: a full tone is 1.
#[cfg(test)]
fn of(sound: &[f32], hz: f64) -> f64 {
    let (mut sin, mut cos) = (0.0, 0.0);
    for (i, x) in sound.iter().enumerate() {
        let turn = i as f64 / 48_000.0 * hz * f64::from(TAU);
        sin += f64::from(*x) * turn.sin();
        cos += f64::from(*x) * turn.cos();
    }
    (sin * sin + cos * cos).sqrt() * 2.0 / sound.len() as f64
}

#[test]
fn it_ends_when_decay_says() {
    for rate in [48_000.0, 96_000.0] {
        for decay in [60.0, 2000.0] {
            let metal = Try::node("metal_noise").rate(rate).set("level", 0.0);
            let heard = metal.set("decay", decay).play(5.0);
            let end = (f64::from(decay) * rate / 1000.0) as usize;
            let (before, after) = heard.sound.split_at(end);
            assert!(
                after.iter().all(|x| *x == 0.0),
                "not silent after {decay} ms"
            );
            let last = &before[end - end / 20..];
            assert!(last.iter().any(|x| *x != 0.0), "silent before {decay} ms");
            assert!(last.iter().all(|x| x.abs() <= 0.005), "it stops dead");
            let finished = heard.finished.expect("it never said it had finished");
            assert!(
                (end - BLOCK..=end).contains(&finished),
                "{finished}, not {end}"
            );
            assert!(heard.will_finish, "it didn't say it would finish");
        }
    }
}

#[test]
fn it_is_the_six_pitches_and_only_tune_moves_them() {
    let metal = Try::node("metal_noise")
        .set("tone", 200.0)
        .set("decay", 5000.0);
    for tune in [0.0, 12.0] {
        let tuned = metal.set("tune", tune);
        let sound = tuned.play(4.0).sound;
        let moved = if tune == 0.0 { 1.0 } else { 2.0 };
        // Where there's none of the six, nor anything a square adds to one.
        let between = [250.0, 450.0, 700.0]
            .map(|hz| of(&sound, hz * moved))
            .into_iter()
            .fold(0.0, f64::max);
        for hz in PITCHES {
            let there = of(&sound, f64::from(hz) * moved);
            assert!(
                there > 5.0 * between,
                "tune {tune}, {hz} Hz: {there}, against {between}"
            );
        }
        assert_eq!(tuned.note(96.0, 4.0).play(4.0).sound, sound, "another key");
    }
}

#[test]
fn tone_changes_the_colour_and_hardly_how_loud() {
    let metal = Try::node("metal_noise").set("decay", 5000.0);
    let loud = [1000.0, 3000.0, 7000.0, 12_000.0]
        .map(|tone| metal.set("tone", tone).play(4.0).loud(0.0, 4.0));
    let most = loud.iter().copied().fold(0.0, f32::max);
    let least = loud.iter().copied().fold(f32::MAX, f32::min);
    assert!(most / least < 1.41, "more than 3 dB apart: {loud:?}");
    let hit = Try::node("metal_noise").play(1.0).sound;
    let peak = hit.iter().fold(0f32, |most, x| most.max(x.abs()));
    assert!((0.05..1.0).contains(&peak), "{peak}");
}

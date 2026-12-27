use kit::*;

node! {
    id: "fm", name: "FM pair",
    about: "Two tones, one shaping the other: from a plain sine to bright, hollow and metallic.",
    takes: [notes],
    gives: Sound,
    settings: {
        tune:       Semitones(-48.0..48.0) fast = 0.0,   "Moves the pitch away from the note.";
        ratio:      Ratio(0.25..16.0)           = 2.0,   "How many times the note's pitch the second tone has. Whole numbers ring in tune with the note, and others sound like metal.";
        fine:       Semitones(-1.0..1.0)        = 0.0,   "Moves the second tone a little away from that.";
        bite as "FM amount": Percent(0.0..100.0) fast = 40.0, "How strongly the second tone shapes the first. At 0 % it's a plain sine.";
        bite_decay as "FM decay": Ms(1.0..20000.0) = 600.0, "How long the second tone takes to stop shaping the first, after the note begins.";
        level:      Level(-60.0..6.0) fast      = -6.0,  "How loud it is.";
    }
}

/// The highest the pitches it adds are let go, so that very high notes stay free of wrong ones.
const HIGHEST: f32 = 18_000.0;
/// How long the bite takes at least to come in, so that a new note outside a Notes box doesn't click.
const RISE_MS: f32 = 1.0;
/// `done` for a voice that has had no note yet.
const NEVER: f64 = 2.0;

pub struct State<const V: usize> {
    rate: SampleRate,
    first: Sine<V>,
    second: Sine<V>,
    /// How far through `bite_decay` each voice is: 1 when the bite is gone.
    done: [f64; V],
    /// What's left of the bite, as it was at the last sample.
    left: Wide<V>,
    /// Voices that haven't played since they were cleared.
    new: Which<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            first: Sine::new(rate),
            second: Sine::new(rate),
            done: [NEVER; V],
            left: Wide::ZERO,
            new: Which::ALL,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        self.first.begin(self.new, 0.0);
        self.second.begin(self.new, 0.0);
        let decay = set.bite_decay.end();
        for v in 0..V {
            if io.started.0[v] {
                let since_ms = io.note.since[v] * 1000.0;
                self.done[v] = (since_ms / f64::from(decay.0[v])).min(1.0);
            }
        }
        // How many times the first tone's pitch the second has.
        let times = set.ratio.end() * (set.fine.end() / 12.0).pow2();
        let a_second = f64::from(self.rate.0);
        let rise = 1.0 / self.rate.samples(RISE_MS) as f32;
        for i in 0..BLOCK {
            let hz = (io.note.pitch.at(i) + set.tune.at(i)).to_hz();
            let second_hz = hz * times;

            let mut want = Wide::ZERO;
            for v in 0..V {
                if self.done[v] < 1.0 {
                    let to_go = (1.0 - self.done[v]) as f32;
                    want.0[v] = to_go * to_go;
                    self.done[v] += 1000.0 / (f64::from(decay.0[v]) * a_second);
                    // A hair short of the end is the end, or rounding would leave one more sample.
                    if self.done[v] > 1.0 - 1e-9 {
                        self.done[v] = 1.0;
                    }
                }
            }
            // It comes in over `RISE_MS`, except on a new voice, which is there at once.
            self.left = want.min(self.left + rise);
            if i == 0 {
                self.left = self.new.pick(want, self.left);
                self.new = Which::NONE;
            }

            // In whole cycles. The highest pitch this adds that can be heard well stays under `HIGHEST`.
            let room = ((HIGHEST - hz) / second_hz - 1.0) * (1.0 / TAU);
            let push = (set.bite.at(i) / 100.0 * self.left).min(room.max(0.0));
            let shape = self.second.next(second_hz, 0.0) * push;
            io.sound[i] = Stereo::both(self.first.next(hz, shape) * set.level.at(i));
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for v in 0..V {
            if which.0[v] {
                self.done[v] = NEVER;
            }
        }
        self.left.clear(which);
        self.new = self.new.or(which);
    }
}

/// How loud one pitch is in this: a full sine gives 1.
#[cfg(test)]
fn at(sound: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (n, x) in sound.iter().enumerate() {
        let turn = n as f64 * hz / 48_000.0 * f64::from(TAU);
        re += f64::from(*x) * turn.cos();
        im += f64::from(*x) * turn.sin();
    }
    2.0 * f64::hypot(re, im) / sound.len() as f64
}

/// A tenth of a second of a note with all its bite, which hardly fades in that time, and how much of its strength is at
/// its pitch, at whole multiples of it, or standing still.
#[cfg(test)]
fn in_tune(key: f32, hz: f64, ratio: f32) -> f64 {
    let fm = Try::node("fm").set("ratio", ratio).set("bite", 100.0);
    let fm = fm.set("bite_decay", 20000.0).note(key, 8.0);
    let sound = fm.play(0.2).sound;
    let all = sound.iter().map(|x| f64::from(x * x)).sum::<f64>() / sound.len() as f64;
    let still = sound.iter().map(|x| f64::from(*x)).sum::<f64>() / sound.len() as f64;
    let multiples = (1..)
        .map(|n| hz * f64::from(n))
        .take_while(|f| *f < 24_000.0);
    let there: f64 = multiples.map(|f| at(&sound, f).powi(2) / 2.0).sum();
    (there + still * still) / all
}

#[test]
fn its_in_tune_however_strong_the_bite() {
    let part = in_tune(57.0, 220.0, 1.0);
    assert!(part > 0.999, "only {part} of it");
}

#[test]
fn very_high_notes_have_hardly_any_wrong_pitches() {
    // C8.
    let part = in_tune(108.0, 4_186.009, 2.0);
    let db = 10.0 * (1.0 - part).max(1e-12).log10();
    assert!(db < -30.0, "the wrong ones are at {db} dB");
}

#[test]
fn the_bite_is_gone_when_bite_decay_says() {
    let fm = Try::node("fm").set("bite_decay", 400.0).note(57.0, 8.0);
    let heard = fm.play(1.2).sound;
    let plain = fm.set("bite", 0.0).play(1.2).sound;
    let off = |from: usize| {
        let both = heard[from..].iter().zip(&plain[from..]).take(2_400);
        both.fold(0.0f32, |most, (a, b)| most.max((a - b).abs()))
    };
    // 400 ms and 200 ms.
    assert!(off(19_200) < 0.001, "{} is left", off(19_200));
    assert!(off(9_600) > 0.01, "gone too soon");
}

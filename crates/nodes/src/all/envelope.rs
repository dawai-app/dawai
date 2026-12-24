use kit::*;

node! {
    id: "envelope", name: "Envelope",
    about: "Rises and falls with each note. At its top, a setting has moved as far as its connection says.",
    takes: [notes],
    gives: Control(fast),
    settings: {
        attack:  Ms(0.1..10000.0)    = 5.0,   "How long it takes to rise.";
        decay:   Ms(1.0..20000.0)    = 300.0, "How long it would then take to fall all the way. On a level you hear less of it: the first 20 dB go in about a sixth of this time.";
        sustain: Percent(0.0..100.0) = 0.0,   "Where it stops falling until the note is let go.";
        release: Ms(1.0..20000.0)    = 200.0, "How long it takes to fall from the top once the note is let go.";
        depth:   Percent(0.0..100.0) = 100.0, "How much of the movement comes through. To make one source silent until it's played, set its level to off and connect this to it: by +48 dB, it reaches -12 dB.";
    }
    test_with: { sustain: 50.0 }
}

/// How far below the end a fall aims. It falls quickly and then ever more gently, as a struck string does, but gets there.
const BEYOND: f32 = 0.05;
/// How many times `glide`'s time that takes, from 1 to 0: ln((1 + BEYOND) / BEYOND).
const FALLS_IN: f32 = 3.044_522_5;

pub struct State<const V: usize> {
    rate: SampleRate,
    now: Wide<V>,
    rising: Which<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            now: Wide::ZERO,
            rising: Which::NONE,
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let held = io.note.held;
        let rise = 1000.0 / (set.attack.end() * self.rate.0);
        let falls = held.pick(set.decay.end(), set.release.end());
        let fall = self.rate.glide(falls / FALLS_IN);
        // Outside a Notes box, a new note rises from wherever the last one left it.
        self.rising = self.rising.or(io.started).and(held);
        for v in (0..V).filter(|v| io.started.0[*v] && io.note.since[*v] > 0.0) {
            // It begins partway through its note, so it starts where it would be by then.
            let gone = (io.note.since[v] * 1000.0) as f32 - set.attack.end().0[v];
            self.rising.0[v] &= gone < 0.0;
            self.now.0[v] = if gone < 0.0 {
                1.0 + gone / set.attack.end().0[v]
            } else {
                let rest = set.sustain.at(0).0[v] / 100.0;
                let left = (-gone * FALLS_IN / set.decay.end().0[v]).exp();
                (rest - BEYOND + (1.0 - rest + BEYOND) * left).max(rest)
            };
        }
        for i in 0..BLOCK {
            let rest = held.pick(set.sustain.at(i) / 100.0, 0.0);
            let falling = self.now + (rest - BEYOND - self.now) * fall;
            self.now = self
                .rising
                .pick((self.now + rise).min(1.0), falling.max(rest));
            self.rising = self.rising.and(self.now.below(1.0));
            io.controls[i] = self.now * (set.depth.at(i) / 100.0);
        }
    }

    /// Every note starts a rise, so only where it rises from has to be forgotten.
    fn clear(&mut self, which: Which<V>) {
        self.now.clear(which);
    }
}

#[test]
fn a_short_attack_is_exact() {
    let envelope = Try::node("envelope").note(60.0, 2.0);
    let heard = envelope.set("attack", 1.0).play(4.0).control;
    assert_near(heard[23], 0.5); // half a millisecond in, inside the first block
    assert_near(heard[46], 47.0 / 48.0);
    assert_near(heard[47], 1.0);
    assert_near(heard[47_000], 0.5); // held
    assert_eq!(*heard.last().unwrap(), 0.0); // let go
}

#[test]
fn decay_and_release_end_when_they_say() {
    for rate in [48_000.0, 96_000.0] {
        let envelope = Try::node("envelope").rate(rate).set("sustain", 0.0);
        let envelope = envelope.set("attack", 1.0);
        let at = |heard: &[f32], ms: f64| heard[(ms * rate / 1000.0) as usize];
        // Held: 1 ms up, then 400 ms down.
        let held = envelope
            .set("decay", 400.0)
            .note(60.0, 4.0)
            .play(2.0)
            .control;
        assert!(at(&held, 395.0) > 0.0);
        assert!(
            (0.1..0.35).contains(&at(&held, 200.0)),
            "it falls quickly at first"
        );
        assert_eq!(at(&held, 403.0), 0.0);
        // At the top until it's let go after half a second, then 100 ms down.
        let let_go = envelope.set("sustain", 100.0).set("release", 100.0);
        let let_go = let_go.note(60.0, 1.0).play(2.0).control;
        assert_eq!(at(&let_go, 499.0), 1.0);
        assert!(at(&let_go, 596.0) > 0.0);
        assert_eq!(at(&let_go, 602.0), 0.0);
    }
}

#[test]
fn a_note_let_go_while_it_rises_falls_from_there() {
    // Let go after a quarter of its second of attack.
    let envelope = Try::node("envelope").set("attack", 1000.0).note(60.0, 0.5);
    let heard = envelope.play(1.0).control;
    assert_near(heard[11_999], 0.25);
    assert!(heard[12_500] < 0.25);
    assert_eq!(heard[23_900], 0.0);
}

#[test]
fn partway_through_a_note_it_is_where_it_would_be() {
    let envelope = Try::node("envelope").note(60.0, 5.0);
    let envelope = envelope.set("attack", 200.0).set("decay", 900.0);
    let envelope = envelope.set("sustain", 30.0);
    let whole = envelope.play(6.1).control;
    // While it rises, at the top, while it falls and once it rests. A beat is 24,000 samples.
    for beats in [0.1, 0.4, 0.6, 1.5, 3.0] {
        let rest = envelope.partway(beats).play(6.0 - beats).control;
        let from = (beats * 24_000.0) as usize;
        for (i, x) in rest.iter().enumerate().step_by(7) {
            // Rounding can put the block it's let go in one further on.
            let within = if from + i < 120_000 { 1e-3 } else { 4e-3 };
            if (from + i).abs_diff(120_000) > 32 {
                let wants = whole[from + i];
                assert!(
                    (x - wants).abs() < within,
                    "{beats} beats in, at {i}: {x}, not {wants}"
                );
            }
        }
    }
}

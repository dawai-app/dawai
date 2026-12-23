use kit::*;

node! {
    id: "envelope", name: "Envelope",
    about: "Rises and falls with each note.",
    takes: [notes],
    gives: Control(fast),
    settings: {
        attack:  Ms(0.1..10000.0)    = 5.0,   "How long it takes to rise.";
        decay:   Ms(1.0..20000.0)    = 300.0, "How long it takes to fall while the note is held.";
        sustain: Percent(0.0..100.0) = 0.0,   "Where it stays until the note is let go.";
        release: Ms(1.0..20000.0)    = 200.0, "How long it takes to fall once the note is let go.";
        depth:   Percent(0.0..100.0) = 100.0, "How much of the movement comes through.";
    }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    now: Wide<V>,
    rising: Which<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State { rate, now: Wide::ZERO, rising: Which::NONE }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let up = 1000.0 / (set.attack.end() * self.rate.0);
        // Three of these glides very nearly arrive, so a decay of 300 ms sounds like 300 ms.
        let decay = self.rate.glide(set.decay.end() / 3.0);
        let release = self.rate.glide(set.release.end() / 3.0);
        let depth = set.depth.end() / 100.0;
        self.rising = self.rising.or(io.started).and(io.note.held);
        for i in 0..BLOCK {
            let rest = io.note.held.pick(set.sustain.at(i) / 100.0, Wide::ZERO);
            let fall = self.now + (rest - self.now) * io.note.held.pick(decay, release);
            self.now = self.rising.pick((self.now + up).min(1.0), fall);
            self.rising = self.rising.and(self.now.below(1.0));
            io.controls[i] = self.now * depth;
        }
    }

    fn clear(&mut self, which: Which<V>) {
        self.now.clear(which);
    }
}

#[test]
fn a_short_attack_is_exact() {
    let e = Try::node("envelope").set("attack", 1.0).set("sustain", 50.0).note(60.0, 2.0);
    let h = e.play(4.0);
    assert_near(h.control[23], 0.5); // half a millisecond in, inside the first block
    assert_near(h.control[47], 1.0);
    assert_near(h.control[47_000], 0.5); // held
    assert_near(*h.control.last().unwrap(), 0.0); // let go
}

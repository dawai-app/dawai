use kit::*;

choices!(Kind: Low, Band, High);

node! {
    id: "filter", name: "Filter",
    about: "Takes away the highs or the lows, and can ring at the edge.",
    takes: [sound],
    gives: Sound,
    settings: {
        kind:      Choice(Kind) = Kind::Low, "What it lets through.";
        cutoff:    Hz(20.0..20000.0) fast = 1000.0, "Where it starts to act.";
        resonance: Percent(0.0..100.0) = 10.0, "How much it rings at the cutoff.";
    }
}

pub struct State<const V: usize> {
    rate: f32,
    /// Two memories each, for left and right.
    a: [Wide<V>; 2],
    b: [Wide<V>; 2],
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State { rate: rate.0, a: [Wide::ZERO; 2], b: [Wide::ZERO; 2] }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let kind = set.kind.end();
        for i in 0..BLOCK {
            let g = (set.cutoff.at(i) / self.rate).min(0.49).map(|x| (x * PI).tan());
            let k = 2.0 - set.resonance.at(i) * 0.0195;
            let d = 1.0 / (g * (g + k) + 1.0);
            io.sound[i] = io.sound[i].each(|side, x| {
                let high = (x - (g + k) * self.a[side] - self.b[side]) * d;
                let band = g * high + self.a[side];
                let low = g * band + self.b[side];
                self.a[side] = g * high + band;
                self.b[side] = g * band + low;
                match kind {
                    Kind::Low => low,
                    Kind::Band => band * k,
                    Kind::High => high,
                }
            });
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for memory in self.a.iter_mut().chain(&mut self.b) {
            memory.clear(which);
        }
    }
}

#[test]
fn lets_lows_through_and_stops_highs() {
    let tone = |hz: f64| Try::node("filter").wave(move |t| (t * hz * 6.283185).sin() as f32).play(1.0).loud(0.5, 1.0);
    assert!((tone(100.0) - 0.707).abs() < 0.02);
    assert!(tone(8000.0) < 0.02);
}

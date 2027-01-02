use kit::*;

choices!(Kind: Low, Band, High);

node! {
    id: "filter", name: "Filter",
    about: "Takes away the highs, so a sound gets darker, warmer or muffled, or the lows, so it gets thinner. It can ring at the edge.",
    takes: [sound],
    gives: Sound,
    settings: {
        kind:      Choice(Kind) = Kind::Low, "What it lets through. Low is a lowpass, High a highpass, Band a bandpass.";
        cutoff:    Hz(20.0..20000.0) fast = 1000.0, "Where it starts to act.";
        resonance: Percent(0.0..100.0) fast = 10.0, "How much it rings at the cutoff. At 10 % there's no peak yet.";
    }
}

pub struct State<const V: usize> {
    rate: SampleRate,
    filter: Filter<V>,
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            filter: Filter::new(),
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            // Every 20 % doubles the peak: from a half, through as flat as can be at 10 %, to 16 times (24 dB).
            let peak = (set.resonance.at(i) / 20.0 - 1.0).pow2();
            let edge = Edge::new(self.rate, set.cutoff.at(i), peak);
            let bands = self.filter.next(io.sound[i], &edge);
            io.sound[i] = match set.kind.at(i) {
                Kind::Low => bands.low,
                // As it came at the cutoff, whatever the resonance. That only makes it narrower.
                Kind::Band => bands.band * (1.0 / peak),
                Kind::High => bands.high,
            };
        }
        self.filter.settle();
    }

    fn clear(&mut self, which: Which<V>) {
        self.filter.clear(which);
    }
}

/// How much louder a tone of this pitch comes out, once the filter has settled.
#[cfg(test)]
fn gain(filter: &Try, hz: f64) -> f32 {
    let tone = filter.wave(move |t| (t * hz * TAU as f64).sin() as f32);
    tone.play(4.0).loud(3.0, 4.0) / 0.5f32.sqrt()
}

#[test]
fn the_cutoff_is_where_it_says() {
    for rate in [48_000.0, 96_000.0] {
        for cutoff in [40.0, 1000.0, 15_000.0] {
            let filter = Try::node("filter").rate(rate).set("cutoff", cutoff);
            let [low, band, high] =
                [Kind::Low, Kind::Band, Kind::High].map(|k| filter.set("kind", k));
            let at = cutoff as f64;
            // At 10 % there's no peak, and it's 3 dB down right there.
            assert_near(gain(&low, at), 0.5f32.sqrt());
            assert_near(gain(&high, at), 0.5f32.sqrt());
            assert_near(gain(&band, at), 1.0);
        }
    }
}

#[test]
fn each_kind_lets_through_what_it_says() {
    let filter = Try::node("filter");
    let [low, band, high] = [Kind::Low, Kind::Band, Kind::High].map(|k| filter.set("kind", k));
    // Four octaves away it's 48 dB down, and the band 24 dB.
    let each = |hz| [&low, &band, &high].map(|kind| gain(kind, hz));
    let [l, b, h] = each(62.5);
    assert!(
        (l - 1.0).abs() < 0.01 && b < 0.1 && h < 0.005,
        "{l} {b} {h}"
    );
    let [l, b, h] = each(12_000.0);
    assert!(
        l < 0.005 && b < 0.1 && (h - 1.0).abs() < 0.01,
        "{l} {b} {h}"
    );
}

#[test]
fn resonance_peaks_at_the_cutoff_by_as_much_as_it_says() {
    let filter = Try::node("filter").set("cutoff", 500.0);
    assert_near(gain(&filter.set("resonance", 100.0), 500.0) / 16.0, 1.0);
    assert_near(gain(&filter.set("resonance", 50.0), 500.0) / 2.8284, 1.0);
    // It changes nothing far below.
    assert_near(gain(&filter.set("resonance", 100.0), 30.0), 1.0);
}

/// The peak goes all the way down and up twice in each cycle of the cutoff, which is where it could feed the ringing most.
#[test]
fn a_sound_that_moves_resonance_never_makes_it_run_away() {
    let noise = |t: f64| {
        let random = kit::engine::mix((t * 48_000.0).round() as u32, 1);
        let from_minus_1 = f64::from(random) / f64::from(u32::MAX) * 2.0 - 1.0;
        if t < 5.0 {
            from_minus_1 as f32 * 0.25
        } else {
            0.0
        }
    };
    let filter = Try::node("filter").alone().wave(noise);
    let filter = filter.set("resonance", 50.0);
    let filter = filter.moves("resonance", 50.0, |t| {
        (t * 2000.0 * TAU as f64).sin() as f32
    });
    for kind in [Kind::Low, Kind::Band, Kind::High] {
        let heard = filter.set("kind", kind).play(12.1).sound;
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
fn its_kind_changes_on_the_exact_sample() {
    let filter = Try::node("filter")
        .set("cutoff", 200.0)
        .set("kind", Kind::High);
    let filter = filter.wave(|t| (t * 1000.0 * TAU as f64).sin() as f32);
    let on = 24_010; // inside a block, and away from where the tone is 0
    let changed = filter
        .then(on as f64 / 24_000.0, "kind", Kind::Low)
        .play(2.0)
        .sound;
    let [high, low] = [&filter, &filter.set("kind", Kind::Low)].map(|kind| kind.play(2.0).sound);
    assert_eq!(changed[..on], high[..on]);
    assert_eq!(changed[on..], low[on..]);
}

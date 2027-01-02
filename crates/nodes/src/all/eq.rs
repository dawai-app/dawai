use kit::*;

node! {
    id: "eq", name: "EQ",
    about: "An equalizer: cuts or boosts parts of a sound, from bass to treble. A new one changes nothing.",
    takes: [sound],
    gives: Sound,
    settings: {
        low_cut:        Hz(20.0..1000.0)    = 20.0,   "Takes away what's below this. At 20 Hz it does nothing.";
        low:            Db(-15.0..15.0)     = 0.0,    "Turns the lows up or down: everything below low_at.";
        low_at:         Hz(20.0..1000.0)    = 100.0,  "Where the lows end. Right there it's half as many dB.";
        low_mid:        Db(-15.0..15.0)     = 0.0,    "Turns up or down what's around low_mid_at.";
        low_mid_at:     Hz(20.0..20000.0)   = 400.0,  "The middle of what low_mid moves.";
        low_mid_width:  Semitones(1.0..48.0) = 12.0,  "How wide that is, from where it's half as many dB on one side to the other. 12 is an octave.";
        high_mid:       Db(-15.0..15.0)     = 0.0,    "Turns up or down what's around high_mid_at.";
        high_mid_at:    Hz(20.0..20000.0)   = 2500.0, "The middle of what high_mid moves.";
        high_mid_width: Semitones(1.0..48.0) = 12.0,  "How wide that is, from where it's half as many dB on one side to the other. 12 is an octave.";
        high:           Db(-15.0..15.0)     = 0.0,    "Turns the highs up or down: everything above high_at.";
        high_at:        Hz(1000.0..20000.0) = 8000.0, "Where the highs begin. Right there it's half as many dB.";
    }
    // At 0 dB the other settings of a band have nothing to move.
    test_with: { low: 6.0, low_mid: 6.0, high_mid: 6.0, high: 6.0 }
}

/// The peak of a filter that's as flat as can be: the square root of a half.
fn flat_peak() -> f32 {
    0.5f32.sqrt()
}

pub struct State<const V: usize> {
    rate: SampleRate,
    /// The low cut, and the four bands.
    filters: [Filter<V>; 5],
    /// How much of the low cut is mixed in. Below 0 for a voice that hasn't begun.
    share: Wide<V>,
}

/// One band at one sample: where it splits, and how much of the middle and of the end is added.
struct Band<const V: usize> {
    edge: Edge<V>,
    middle: Wide<V>,
    end: Wide<V>,
}

/// Around a pitch.
fn bell<const V: usize>(rate: SampleRate, hz: Wide<V>, db: Wide<V>, width: Wide<V>) -> Band<V> {
    let half = (width / 24.0).pow2();
    let peak = (db * 0.5).from_db() / (half - 1.0 / half);
    Band {
        edge: Edge::new(rate, hz, peak),
        middle: (db.from_db() - 1.0) / peak,
        end: Wide::ZERO,
    }
}

/// Everything to one side of a pitch. `side` is -0.25 for the lows and 0.25 for the highs: that moves the edge so that
/// it's half as many dB at `hz`, and a cut undoes a boost.
fn shelf<const V: usize>(rate: SampleRate, hz: Wide<V>, db: Wide<V>, side: f32) -> Band<V> {
    let turn = TAU / 2.0 / rate.0;
    // At a low sample rate the highest settings are past half of it, where the tangent comes round again.
    let at = (hz * turn).min(0.49 * PI).map(f32::tan);
    let edge = (at * (db * side).from_db()).map(f32::atan) / turn;
    Band {
        edge: Edge::new(rate, edge, Wide::all(flat_peak())),
        middle: ((db * 0.5).from_db() - 1.0) / flat_peak(),
        end: db.from_db() - 1.0,
    }
}

/// One band over a block. While nothing moves it, it's worked out once. `end` picks the lows or the highs.
fn pass<const V: usize>(
    sound: &mut Sound<V>,
    filter: &mut Filter<V>,
    moves: bool,
    band: impl Fn(usize) -> Band<V>,
    end: impl Fn(&Bands<V>) -> Stereo<V>,
) {
    let mut now = band(BLOCK - 1);
    for (i, sound) in sound.iter_mut().enumerate() {
        if moves {
            now = band(i);
        }
        let bands = filter.next(*sound, &now.edge);
        *sound = *sound + bands.band * now.middle + end(&bands) * now.end;
    }
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(rate: SampleRate) -> Self {
        State {
            rate,
            filters: [(); 5].map(|_| Filter::new()),
            share: Wide::all(-1.0),
        }
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        let rate = self.rate;
        let [cut, low, low_mid, high_mid, high] = &mut self.filters;

        // The low cut fades in over its first 5 Hz, so at 20 Hz the sound comes out exactly as it went in. A knob passes those
        // in a few samples, which clicks, so the fade takes at least 5 ms.
        let at = |hz: Wide<V>| {
            let wanted = ((hz - 20.0) / 5.0).max(0.0).min(1.0);
            (Edge::new(rate, hz, Wide::all(flat_peak())), wanted)
        };
        let step = 1.0 / rate.samples(5.0) as f32;
        let moves = set.low_cut.at(0) != set.low_cut.end();
        let mut now = at(set.low_cut.end());
        let begins = self.share.below(0.0);
        self.share = begins.pick(at(set.low_cut.at(0)).1, self.share);
        for i in 0..BLOCK {
            if moves {
                now = at(set.low_cut.at(i));
            }
            self.share += (now.1 - self.share).max(-step).min(step);
            let x = io.sound[i];
            let high = cut.next(x, &now.0).high;
            io.sound[i] = x + (high + x * -1.0) * self.share;
        }

        let still = |x: Wide<V>, end: Wide<V>| x == end;
        pass(
            &mut io.sound,
            low,
            !(still(set.low.at(0), set.low.end()) && still(set.low_at.at(0), set.low_at.end())),
            |i| shelf(rate, set.low_at.at(i), set.low.at(i), -0.25),
            |bands| bands.low,
        );
        pass(
            &mut io.sound,
            low_mid,
            !(still(set.low_mid.at(0), set.low_mid.end())
                && still(set.low_mid_at.at(0), set.low_mid_at.end())
                && still(set.low_mid_width.at(0), set.low_mid_width.end())),
            |i| {
                let (hz, db) = (set.low_mid_at.at(i), set.low_mid.at(i));
                bell(rate, hz, db, set.low_mid_width.at(i))
            },
            |bands| bands.low,
        );
        pass(
            &mut io.sound,
            high_mid,
            !(still(set.high_mid.at(0), set.high_mid.end())
                && still(set.high_mid_at.at(0), set.high_mid_at.end())
                && still(set.high_mid_width.at(0), set.high_mid_width.end())),
            |i| {
                let (hz, db) = (set.high_mid_at.at(i), set.high_mid.at(i));
                bell(rate, hz, db, set.high_mid_width.at(i))
            },
            |bands| bands.low,
        );
        pass(
            &mut io.sound,
            high,
            !(still(set.high.at(0), set.high.end()) && still(set.high_at.at(0), set.high_at.end())),
            |i| shelf(rate, set.high_at.at(i), set.high.at(i), 0.25),
            |bands| bands.high,
        );
        for filter in &mut self.filters {
            filter.settle();
        }
    }

    fn clear(&mut self, which: Which<V>) {
        for filter in &mut self.filters {
            filter.clear(which);
        }
        self.share = which.pick(-1.0, self.share);
    }
}

/// An EQ with every band at 0 dB.
#[cfg(test)]
fn flat() -> Try {
    let eq = Try::node("eq").set("low", 0.0).set("low_mid", 0.0);
    eq.set("high_mid", 0.0).set("high", 0.0)
}

#[cfg(test)]
fn turn(t: f64, hz: f64) -> f32 {
    (t * hz * f64::from(TAU)).sin() as f32
}

/// How many dB louder a tone of this pitch comes out, once the filters have settled.
#[cfg(test)]
fn gain(eq: &Try, hz: f64) -> f32 {
    let tone = eq.wave(move |t| turn(t, hz));
    20.0 * (tone.play(4.0).loud(3.0, 4.0) / 0.5f32.sqrt()).log10()
}

#[cfg(test)]
fn is_near(eq: &Try, hz: f64, db: f32) {
    let is = gain(eq, hz);
    assert!((is - db).abs() < 0.1, "at {hz} Hz it's {is} dB, not {db}");
}

#[test]
fn a_new_one_changes_nothing() {
    let came = |t: f64| [turn(t, 300.0), turn(t, 4_700.0)];
    let heard = flat().stereo(came).play(1.0);
    for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
        assert_eq!([*left, *right], came(i as f64 / 48_000.0), "{i}");
    }
}

#[test]
fn each_band_does_what_it_says() {
    let lows = flat().set("low", 12.0);
    is_near(&lows, 100.0, 6.0);
    is_near(&lows, 3_200.0, 0.0);
    for rate in [48_000.0, 96_000.0] {
        let highs = flat().rate(rate).set("high", 12.0);
        is_near(&highs, 8_000.0, 6.0);
        is_near(&highs, 250.0, 0.0);
    }
    for (id, hz, far) in [("low_mid", 400.0, 12_800.0), ("high_mid", 2_500.0, 78.125)] {
        let bell = flat().set(id, 12.0);
        is_near(&bell, hz, 12.0);
        // It's an octave wide, so half an octave to either side. High up a digital filter is a little off there: at 3.5 kHz
        // and 48,000 samples a second it's 5.86 dB.
        for side in [hz * 2f64.sqrt(), hz / 2f64.sqrt()] {
            let is = gain(&bell, side);
            assert!((is - 6.0).abs() < 0.2, "at {side} Hz it's {is} dB, not 6");
        }
        is_near(&bell, far, 0.0);
    }
}

#[test]
fn a_cut_undoes_a_boost() {
    let noise = |t: f64| {
        let n = (t * 48_000.0).round() as u32;
        let x = n.wrapping_mul(2_654_435_761).wrapping_add(12_345);
        let x = (x ^ (x >> 15)).wrapping_mul(2_246_822_519);
        (x ^ (x >> 13)) as f32 / u32::MAX as f32 * 0.5 - 0.25
    };
    let at = |db: f32| {
        let eq = flat().set("low", db).set("low_mid", db);
        eq.set("high_mid", db).set("high", db)
    };
    let boosted = at(10.0).wave(noise).play(2.0).sound;
    let back = at(-10.0).wave(move |t| {
        let i = (t * 48_000.0).round() as usize;
        boosted.get(i).copied().unwrap_or(0.0)
    });
    for (i, out) in back.play(2.0).sound.iter().enumerate() {
        let came = noise(i as f64 / 48_000.0);
        assert!((out - came).abs() < 0.001, "sample {i}: {out}, not {came}");
    }
}

#[test]
fn the_low_cut_is_where_it_says() {
    let cut = flat().set("low_cut", 200.0);
    is_near(&cut, 200.0, -3.01);
    let low = gain(&cut, 50.0);
    assert!((low + 24.0).abs() < 0.5, "at 50 Hz it's {low} dB");
}

#[test]
fn changes_without_a_click() {
    let track = flat().wave(|t| 0.25 * turn(t, 50.0));
    let turned = track.then(1.01, "low", 12.0).then(2.0, "low_cut", 200.0);
    let heard = turned.play(3.0);
    let furthest = heard
        .sound
        .windows(2)
        .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()));
    assert!(furthest < 0.012, "it jumped by {furthest}");
}

/// The window draws the EQ's curve from a sum of its own, app/link/eq.ts. Both are held to the same table.
#[test]
fn what_the_window_draws() {
    let pairs = |words: &'static str| words.split(' ').map(|w| w.split_once('=').unwrap());
    for line in include_str!("../../eq-curve.txt").lines().skip(1) {
        let (set, tones) = line.split_once(": ").unwrap();
        let eq = pairs(set).fold(flat(), |eq, (id, x)| eq.set(id, x.parse::<f32>().unwrap()));
        for (hz, db) in pairs(tones) {
            let (is, db) = (gain(&eq, hz.parse().unwrap()), db.parse::<f32>().unwrap());
            // So far down it's out of the drawing.
            assert!(
                (is - db).abs() < 0.4 || db < -20.0,
                "{set} at {hz} Hz: {is} dB, not {db}"
            );
        }
    }
}

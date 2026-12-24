//! Low, buzzing sounds: each of their waves is a small, sharp rise, and none of them is a hit.
use super::*;
use std::sync::Arc;

const RATE: u32 = 48_000;
const HELD: f64 = 0.005;
const SWELLS: f64 = 0.4;

/// One wave of a bare saw with so many overtones. Working them all out for each frame would take minutes.
fn wave(overtones_in: usize) -> Arc<Vec<f64>> {
    static KNOWN: Mutex<BTreeMap<usize, Arc<Vec<f64>>>> = Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().unwrap();
    let made = known.entry(overtones_in).or_insert_with(|| {
        let levels: Vec<f64> = (1..=overtones_in).map(|n| 1.0 / n as f64).collect();
        let at = |i| overtones(i as f64 / 16_384.0, &levels);
        Arc::new((0..=16_384).map(at).collect())
    });
    made.clone()
}

/// One bare saw, with overtones up to 9,000 Hz. It begins at `turn` of its wave.
#[derive(Clone, Copy)]
struct Saw {
    hz: f64,
    turn: f64,
    sides: [f64; 2],
}

impl Saw {
    fn plays(self, made: &mut Made, start: f64, held: f64, rise: f64) {
        let wave = wave((9_000.0 / self.hz) as usize);
        made.add(start, held, self.sides, |t| {
            let at = (self.hz * t + self.turn).rem_euclid(1.0) * 16_384.0;
            let (i, part) = (at as usize, at.fract());
            let value = wave[i] + part * (wave[i + 1] - wave[i]);
            value * (t / rise).min(1.0) * ((held - t) / 0.02).min(1.0)
        });
    }
}

/// What plays one low note, or one low chord.
#[derive(Clone, Copy, Debug)]
enum Plays {
    One,
    /// Twice the same note, 7 cents flat and 7 sharp.
    Pair,
    /// Four notes, a pair each, mostly on opposite sides.
    Chord,
}

impl Plays {
    fn saws(self, hz: f64, dice: &mut Dice) -> Vec<Saw> {
        let out = |cents: f64| hz * 2f64.powf(cents / 1_200.0);
        let mut saw = |hz, sides| Saw {
            hz,
            turn: dice.roll(),
            sides,
        };
        match self {
            Plays::One => vec![saw(hz, [0.4; 2])],
            Plays::Pair => [-7.0, 7.0].map(|c| saw(out(c), [0.25; 2])).into(),
            Plays::Chord => [0.0, 300.0, 700.0, 1_000.0]
                .into_iter()
                .flat_map(|up| [(up - 7.0, [0.06, 0.012]), (up + 7.0, [0.012, 0.06])])
                .map(|(cents, sides)| saw(out(cents), sides))
                .collect(),
        }
    }
}

/// 1.2 seconds of it, from 0.1 on.
fn made(rate: u32, plays: Plays, hz: f64, rise: f64, seed: u32) -> Made {
    let mut made = Made::new(rate, 1.2);
    for saw in plays.saws(hz, &mut Dice(seed * 77)) {
        saw.plays(&mut made, 0.1, 1.1, rise);
    }
    if rise == HELD {
        made.begins.push(0.1);
    }
    made
}

/// Whether each hit that's there is found within 30 ms, and nothing else is.
fn is_right(made: &Made) -> bool {
    let hits = made.hits();
    let near =
        |(hit, begins): (&Hit, &f64)| (hit.frame as f64 / made.rate as f64 - begins).abs() < 0.03;
    hits.len() == made.begins.len() && hits.iter().zip(&made.begins).all(near)
}

/// How many of these tries are wrong.
fn wrong(tries: u32, make: impl Fn(u32) -> Made) -> u32 {
    (1..=tries).filter(|&seed| !is_right(&make(seed))).count() as u32
}

/// What plays, its lowest note in Hz, how it comes in, and the most of 30 tries that may be wrong.
const KINDS: [(Plays, f64, f64, u32); 23] = [
    (Plays::One, 41.0, HELD, 0),
    (Plays::One, 55.0, HELD, 0),
    (Plays::One, 62.0, HELD, 0),
    (Plays::One, 82.0, HELD, 0),
    (Plays::One, 41.0, SWELLS, 16),
    (Plays::One, 55.0, SWELLS, 1),
    (Plays::One, 62.0, SWELLS, 1),
    (Plays::One, 82.0, SWELLS, 1),
    (Plays::Pair, 41.0, HELD, 10),
    (Plays::Pair, 55.0, HELD, 1),
    (Plays::Pair, 62.0, HELD, 1),
    (Plays::Pair, 82.0, HELD, 1),
    (Plays::Pair, 41.0, SWELLS, 10),
    (Plays::Pair, 55.0, SWELLS, 1),
    (Plays::Pair, 62.0, SWELLS, 1),
    (Plays::Pair, 82.0, SWELLS, 1),
    (Plays::Chord, 41.0, HELD, 11),
    (Plays::Chord, 55.0, HELD, 5),
    (Plays::Chord, 82.0, HELD, 1),
    (Plays::Chord, 110.0, HELD, 1),
    (Plays::Chord, 41.0, SWELLS, 11),
    (Plays::Chord, 55.0, SWELLS, 5),
    (Plays::Chord, 82.0, SWELLS, 1),
];

#[test]
fn low_waves_are_not_hits() {
    for (plays, hz, rise, most) in KINDS {
        if most <= 1 {
            let wrong = wrong(2, |seed| made(RATE, plays, hz, rise, seed));
            assert!(wrong <= most, "{plays:?} {hz} Hz, over {rise} s: {wrong}");
        }
    }
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn low_waves_are_not_hits_in_full() {
    let mut over = Vec::new();
    for (plays, hz, rise, most) in KINDS {
        let wrong = wrong(30, |seed| made(RATE, plays, hz, rise, seed));
        println!("{plays:?} {hz} Hz, over {rise} s: {wrong} of 30 wrong, {most} at most");
        if wrong > most {
            over.push((plays, hz, rise, wrong, most));
        }
    }
    assert!(over.is_empty(), "{over:?}");
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn low_waves_are_not_hits_at_other_rates_in_full() {
    for rate in [44_100, 96_000] {
        for (plays, hz, rise, most) in KINDS.into_iter().filter(|kind| kind.3 <= 1) {
            let wrong = wrong(10, |seed| made(rate, plays, hz, rise, seed));
            assert!(
                wrong <= most,
                "{rate}: {plays:?} {hz} Hz, over {rise} s: {wrong}"
            );
        }
    }
}

/// Eight notes, a quarter of a second each but for `gap`.
fn line(plays: Plays, gap: f64, seed: u32) -> Made {
    let mut made = Made::new(RATE, 2.6);
    let mut dice = Dice(seed * 31);
    for (i, note) in [33, 33, 45, 33, 36, 31, 28, 40].into_iter().enumerate() {
        let start = 0.1 + i as f64 * 0.25 + dice.roll() * 0.004;
        for saw in plays.saws(hz(note as f64), &mut dice) {
            saw.plays(&mut made, start, 0.25 - gap, 0.002);
        }
        made.begins.push(start);
    }
    made
}

#[test]
fn each_note_of_a_low_line_is_a_hit() {
    assert_eq!(wrong(2, |seed| line(Plays::Pair, 0.08, seed)), 0);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn each_note_of_a_low_line_is_a_hit_in_full() {
    let wrong = wrong(30, |seed| line(Plays::Pair, 0.08, seed));
    println!("{wrong} of 30 lines wrong");
    assert!(wrong <= 1, "{wrong}");
}

/// Nothing gets louder where one note takes over from another, so most of them can't be found by that.
/// This keeps what there is: how many of 7 notes in each line, without the first.
#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn notes_that_touch_are_found_as_often_as_before_in_full() {
    for (plays, least) in [(Plays::One, 47), (Plays::Pair, 62)] {
        let found: usize = (1..=20)
            .map(|seed| {
                let mut line = line(plays, 0.004, seed);
                line.begins.remove(0);
                let at = |hit: &Hit| hit.frame as f64 / RATE as f64;
                let hits: Vec<f64> = line.hits().iter().map(at).filter(|&at| at > 0.2).collect();
                let near = |begins: &&f64| hits.iter().any(|hit| (hit - *begins).abs() < 0.03);
                line.begins.iter().filter(near).count()
            })
            .sum();
        println!("{plays:?}: {found} of 140 notes that touch, {least} before");
        assert!(found >= least, "{plays:?}: {found}");
    }
}

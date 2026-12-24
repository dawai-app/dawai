//! Sounds made here, so that where each hit begins is known.
use measure::*;
use std::{
    collections::BTreeMap,
    f64::consts::TAU,
    sync::{LazyLock, Mutex},
};

#[path = "hits/low.rs"]
mod low;
#[path = "hits/touch.rs"]
mod touch;

/// Random enough, and the same every time.
struct Dice(u32);

impl Dice {
    /// From 0 up to, not including, 1.
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 as f64 / 2f64.powi(32)
    }
}

/// A sound, and the seconds at which its hits begin.
#[derive(Clone)]
struct Made {
    rate: u32,
    sound: Vec<[f32; 2]>,
    begins: Vec<f64>,
}

impl Made {
    fn new(rate: u32, seconds: f64) -> Made {
        Made {
            rate,
            sound: vec![[0.0; 2]; (seconds * rate as f64).round() as usize],
            begins: Vec::new(),
        }
    }

    /// Adds a voice from `start` on, for so long, this loud on each side. It takes the seconds since
    /// it began, and the same moments are the same at any rate.
    fn add(&mut self, start: f64, long: f64, sides: [f64; 2], voice: impl Fn(f64) -> f64) {
        let rate = self.rate as f64;
        let first = (start * rate).ceil() as usize;
        let last = (((start + long) * rate) as usize).min(self.sound.len());
        for (i, both) in self.sound.iter_mut().enumerate().take(last).skip(first) {
            let value = voice(i as f64 / rate - start);
            for (sample, side) in both.iter_mut().zip(sides) {
                *sample += (side * value) as f32;
            }
        }
    }

    fn hits(&self) -> Vec<Hit> {
        hits(self.rate, &self.sound, CLEAR).unwrap()
    }

    fn found(&self) -> Found {
        Found::new(self, &self.hits())
    }
}

/// How the hits that were found compare with those that are there.
#[derive(Debug)]
struct Found {
    /// How many ms late each one is that was found, from the earliest to the latest.
    late: Vec<f64>,
    /// The seconds of those that weren't, and of those found where there's none.
    missed: Vec<f64>,
    extra: Vec<f64>,
}

impl Found {
    /// One within 25 ms of a true one is that one.
    fn new(made: &Made, hits: &[Hit]) -> Found {
        let at = |hit: &Hit| hit.frame as f64 / made.rate as f64;
        assert!(hits.is_sorted_by(|a, b| a.frame < b.frame), "in order");
        let mut extra: Vec<f64> = hits.iter().map(at).collect();
        let (mut late, mut missed) = (Vec::new(), Vec::new());
        for &begins in &made.begins {
            let off = |i: &usize| (extra[*i] - begins).abs();
            match (0..extra.len()).min_by(|a, b| off(a).total_cmp(&off(b))) {
                Some(i) if off(&i) < 0.025 => late.push((extra.remove(i) - begins) * 1_000.0),
                _ => missed.push(begins),
            }
        }
        late.sort_by(f64::total_cmp);
        Found {
            late,
            missed,
            extra,
        }
    }

    fn within(&self, ms: f64) -> usize {
        self.late.iter().filter(|late| late.abs() <= ms).count()
    }

    /// Nothing that isn't there, half within 1 ms and 19 of 20 within 5.
    fn is_good(&self, name: &str) {
        assert!(self.extra.is_empty(), "{name}: {self:?}");
        assert!(2 * self.within(1.0) >= self.late.len(), "{name}: {self:?}");
        assert!(
            20 * self.within(5.0) >= 19 * self.late.len(),
            "{name}: {self:?}"
        );
    }
}

/// How loud something is that falls by 20 dB in `ring` seconds.
fn fall(since: f64, ring: f64) -> f64 {
    10f64.powf(-since / ring)
}

/// One turn of a sine, in steps so fine that they add less than -80 dB. Hiss needs so many that working
/// out each took most of the time these tests ran.
static SINE: LazyLock<Vec<f64>> = LazyLock::new(|| {
    let step = |i| (TAU * i as f64 / 65_536.0).sin();
    (0..65_536).map(step).collect()
});

/// Many tones spread between two frequencies, which together sound like noise.
fn hiss(from: f64, to: f64, seed: u32) -> impl Fn(f64) -> f64 {
    let mut dice = Dice(seed);
    let tones: Vec<(f64, f64)> = (0..60)
        .map(|_| (from + (to - from) * dice.roll(), dice.roll()))
        .collect();
    let sine: &[f64] = &SINE;
    move |t| {
        let at = |(hz, at): &(f64, f64)| ((hz * t + at) * 65_536.0) as usize % 65_536;
        let sum: f64 = tones.iter().map(|tone| sine[at(tone)]).sum();
        sum / 60f64.sqrt()
    }
}

/// A tone that drops from far above to 50 Hz.
fn kick(t: f64) -> f64 {
    0.8 * (TAU * (50.0 * t + 3.0 * (1.0 - (-40.0 * t).exp()))).sin() * fall(t, 0.25)
}

/// Three bursts 10 ms apart, and a tail.
fn clap() -> impl Fn(f64) -> f64 {
    let hiss = hiss(900.0, 5_700.0, 70);
    move |t| {
        let bursts = [0.0, 0.01, 0.02].iter().filter(|start| t >= **start);
        let burst = bursts
            .map(|start| fall(t - start, 0.008))
            .fold(0.0, f64::max);
        let tail = if t >= 0.02 {
            0.7 * fall(t - 0.02, 0.12)
        } else {
            0.0
        };
        0.25 * hiss(t) * burst.max(tail)
    }
}

/// 4 bars with a drum on every sixteenth: kicks on the beats, claps on every other one, and hats
/// all through, every second one quieter. It starts after `start` seconds.
fn drums(rate: u32, bpm: f64, start: f64) -> Made {
    // Most tests want the same ones, and they take a while to make.
    static MADE: Mutex<BTreeMap<(u32, u64, u64), Made>> = Mutex::new(BTreeMap::new());
    let which = (rate, bpm.to_bits(), start.to_bits());
    let mut made = MADE.lock().unwrap();
    let drums = made.entry(which);
    drums.or_insert_with(|| new_drums(rate, bpm, start)).clone()
}

fn new_drums(rate: u32, bpm: f64, start: f64) -> Made {
    let step = 15.0 / bpm;
    let mut made = Made::new(rate, start + 64.0 * step);
    let clap = clap();
    let hats: Vec<_> = (0..4).map(|i| hiss(6_000.0, 15_000.0, 11 + i)).collect();
    for i in 0..64 {
        let at = start + i as f64 * step;
        let (level, ring) = [(0.12, 0.05), (0.072, 0.05), (0.102, 0.12), (0.072, 0.05)][i % 4];
        let hat = |t| level * hats[i % 4](t) * fall(t, ring);
        made.add(at, 3.0 * ring, [1.0, 0.7], hat);
        if i % 4 == 0 {
            made.add(at, 0.6, [1.0, 1.0], kick);
        }
        if i % 8 == 4 {
            made.add(at, 0.35, [0.8, 1.0], &clap);
        }
        made.begins.push(at);
    }
    made
}

/// The Hz of a note, where 69 is 440.
fn hz(note: f64) -> f64 {
    440.0 * 2f64.powf((note - 69.0) / 12.0)
}

/// Tones at 1, 2, 3 and so on times a turn, each this loud. Each sine comes from the two before it,
/// which is far quicker than working them all out.
fn overtones(turn: f64, levels: &[f64]) -> f64 {
    let (first, twice) = ((TAU * turn).sin(), 2.0 * (TAU * turn).cos());
    let (mut before, mut now, mut sum) = (0.0, first, 0.0);
    for level in levels {
        sum += level * now;
        (before, now) = (now, twice * now - before);
    }
    sum
}

/// A bass note with fewer highs, 2 ms in and 20 ms out.
fn bass(made: &mut Made, start: f64, held: f64, note: f64) {
    let hz = hz(note);
    let levels: Vec<f64> = (1..=(4_000.0 / hz) as usize)
        .map(|n| n as f64)
        .map(|n| 0.3 / n / (1.0 + (n * hz / 300.0).powi(2)))
        .collect();
    made.add(start, held + 0.02, [1.0, 1.0], |t| {
        let sum = overtones(hz * t, &levels);
        sum * (t / 0.002).min(1.0) * ((held + 0.02 - t) / 0.02).min(1.0)
    });
}

/// Two saws for each note, a little out of tune, mostly on opposite sides. `rise` is how many
/// seconds it takes to get to its full level.
fn chord(made: &mut Made, start: f64, held: f64, level: f64, rise: f64, seed: u32) {
    chord_from(57.0, made, start, held, level, rise, seed);
}

/// The same from another lowest note.
fn chord_from(low: f64, made: &mut Made, start: f64, held: f64, level: f64, rise: f64, seed: u32) {
    let mut dice = Dice(seed);
    for note in [0.0, 3.0, 7.0, 10.0].map(|up| low + up) {
        for (out, sides) in [(-0.07, [1.0, 0.2]), (0.07, [0.2, 1.0])] {
            let (hz, phase) = (hz(note + out), dice.roll());
            let levels: Vec<f64> = (1..=(9_000.0 / hz) as usize)
                .map(|n| 1.0 / n as f64)
                .collect();
            made.add(start, held, sides, |t| {
                let edges = (t / rise).min(1.0) * ((held - t) / 0.02).min(1.0);
                level * edges * overtones(hz * t + phase, &levels)
            });
        }
    }
}

/// The drums under a bass line and a chord that's held all through.
fn mix(rate: u32, bpm: f64, seed: u32) -> Made {
    let mut made = drums(rate, bpm, 0.1);
    let beat = 60.0 / bpm;
    for bar in 0..4 {
        for (at, note) in [
            (0.5, 33.0),
            (0.75, 33.0),
            (1.5, 33.0),
            (2.75, 36.0),
            (3.5, 31.0),
        ] {
            bass(
                &mut made,
                0.1 + (4 * bar) as f64 * beat + at * beat,
                0.2,
                note,
            );
        }
    }
    chord(&mut made, 0.1, 16.0 * beat - 0.01, 0.03, 0.005, seed);
    made
}

fn held(rate: u32, start: f64, rise: f64, seed: u32) -> Made {
    let mut made = Made::new(rate, start + 3.2);
    chord(&mut made, start, 3.0, 0.06, rise, seed);
    made
}

fn noise(rate: u32, seconds: f64, seed: u32) -> Made {
    let mut made = Made::new(rate, seconds);
    let mut dice = Dice(seed);
    let mut roll = || (0.4 * dice.roll() - 0.2) as f32;
    made.sound.fill_with(|| [roll(), roll()]);
    made
}

#[test]
fn every_drum_is_found_and_nothing_else() {
    for bpm in [90.0, 122.0, 140.0] {
        let found = drums(48_000, bpm, 0.1).found();
        assert!(found.missed.is_empty(), "{bpm} bpm: {found:?}");
        found.is_good(&format!("{bpm} bpm"));
    }
}

#[test]
fn drums_are_found_under_a_bass_and_a_chord() {
    drums_are_found_in(&[(122.0, 1)]);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn drums_are_found_under_a_bass_and_a_chord_in_full() {
    drums_are_found_in(&[(100.0, 2), (122.0, 1), (140.0, 3)]);
}

/// Side by side: each takes some seconds, and nothing else in the full check would take as long.
fn drums_are_found_in(mixes: &[(f64, u32)]) {
    std::thread::scope(|all| {
        for &(bpm, seed) in mixes {
            all.spawn(move || {
                let found = mix(48_000, bpm, seed).found();
                assert!(found.missed.is_empty(), "{bpm} bpm: {found:?}");
                found.is_good(&format!("{bpm} bpm"));
            });
        }
    });
}

/// So quick that the claps still ring over the hats after them.
#[test]
fn only_quiet_hats_after_a_louder_drum_are_missed() {
    let made = mix(48_000, 170.0, 6);
    let found = made.found();
    found.is_good("170 bpm");
    assert!(found.missed.len() <= 12, "{found:?}");
    let step = 15.0 / 170.0;
    for missed in found.missed {
        let i = ((missed - 0.1) / step).round() as usize;
        assert_eq!(i % 2, 1, "{missed} s isn't one of the quieter hats");
    }
}

#[test]
fn low_notes_are_found_within_25_ms() {
    let mut made = Made::new(48_000, 6.6);
    let notes = [33.0, 33.0, 36.0, 31.0, 40.0, 33.0, 45.0, 28.0, 33.0, 38.0];
    let mut at = 0.2;
    for (i, note) in notes.into_iter().enumerate() {
        bass(&mut made, at, 0.3, note);
        made.begins.push(at);
        at += 0.5 + 0.13 * (i % 3) as f64;
    }
    let found = made.found();
    assert!(found.missed.is_empty(), "{found:?}");
    assert!(found.extra.is_empty(), "{found:?}");
}

#[test]
fn a_held_chord_is_one_hit() {
    for seed in 1..=6 {
        let mut made = held(48_000, 0.1, 0.005, seed);
        made.begins.push(0.1);
        let found = made.found();
        assert_eq!(found.within(5.0), 1, "{found:?}");
        assert!(found.extra.is_empty(), "{found:?}");
    }
}

#[test]
fn a_chord_that_swells_in_has_none() {
    swells_have_none(2);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_chord_that_swells_in_has_none_in_full() {
    swells_have_none(6);
}

fn swells_have_none(seeds: u32) {
    std::thread::scope(|all| {
        for seed in 1..=seeds {
            all.spawn(move || {
                let hits = held(48_000, 0.1, 0.4, seed).hits();
                assert_eq!(hits, [], "seed {seed}");
                // An octave lower, its waves come so slowly that each is nearly a hit.
                let mut low = Made::new(48_000, 3.3);
                chord_from(45.0, &mut low, 0.1, 3.0, 0.06, 0.4, seed);
                assert_eq!(low.hits(), [], "low, seed {seed}");
            });
        }
    });
}

#[test]
fn silence_and_steady_noise_have_none() {
    assert_eq!(Made::new(48_000, 1.0).hits(), []);
    assert_eq!(Made::new(48_000, 0.0).hits(), []);
    for (seconds, seed) in [
        (0.001, 1),
        (0.02, 2),
        (0.3, 3),
        (8.0, 4),
        (8.0, 5),
        (8.0, 6),
    ] {
        let hits = noise(48_000, seconds, seed).hits();
        assert_eq!(hits, [], "{seconds} s");
    }
    // Noise with little but lows comes and goes more.
    for seed in 51..=58 {
        let mut dark = noise(48_000, 8.0, seed);
        let mut low = [0.0; 2];
        for sample in &mut dark.sound {
            for (low, value) in low.iter_mut().zip(sample) {
                *low += 0.03 * (*value - *low);
                *value = 3.0 * *low;
            }
        }
        assert_eq!(dark.hits(), [], "dark, {seed}");
    }
    // Below −60 dB is silence too.
    let mut quiet = drums(48_000, 122.0, 0.1);
    quiet.sound.iter_mut().flatten().for_each(|v| *v *= 0.0005);
    assert_eq!(quiet.hits(), []);
}

#[test]
fn noise_that_starts_is_one_hit() {
    let mut made = noise(48_000, 3.0, 7);
    made.sound[..48_000].fill([0.0; 2]);
    let hits = made.hits();
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert!(hits[0].frame.abs_diff(48_000) <= 24, "{hits:?}");
}

#[test]
fn a_loop_that_starts_on_its_first_drum_has_a_hit_there() {
    let found = drums(48_000, 122.0, 0.0).found();
    assert!(found.missed.is_empty(), "{found:?}");
    found.is_good("from the first drum");
}

#[test]
fn hits_closer_than_30_ms_are_one() {
    for (apart, wanted) in [
        (0.0, 1),
        (0.01, 1),
        (0.025, 1),
        (0.029, 1),
        (0.06, 2),
        (0.1, 2),
    ] {
        let mut made = Made::new(48_000, 1.0);
        let hat = hiss(6_000.0, 15_000.0, 5);
        made.add(0.3, 0.6, [1.0, 1.0], kick);
        made.add(0.3 + apart, 0.15, [1.0, 1.0], |t| {
            0.3 * hat(t) * fall(t, 0.05)
        });
        let hits = made.hits();
        assert_eq!(hits.len(), wanted, "{apart} s apart: {hits:?}");
        assert!(hits[0].frame.abs_diff(14_400) <= 48, "{apart} s: {hits:?}");
    }
    let mut made = Made::new(48_000, 1.0);
    made.add(0.3, 0.35, [1.0, 1.0], clap());
    let hits = made.hits();
    assert_eq!(hits.len(), 1, "a clap: {hits:?}");
    assert!(hits[0].frame.abs_diff(14_400) <= 48, "a clap: {hits:?}");
}

/// Low chords get louder and quieter with each of their waves. That mustn't be taken for a kick that
/// hides: one goes on growing, and the other is hardly louder than just before.
#[test]
fn the_look_for_a_hidden_kick_finds_none_in_a_low_chord() {
    for (low, rise, seed, wanted) in [(45.0, 0.2, 15, 0), (33.0, 0.005, 7, 1)] {
        let mut made = Made::new(48_000, 1.2);
        chord_from(low, &mut made, 0.1, 1.1, 0.06, rise, seed);
        let hits = made.hits();
        assert_eq!(hits.len(), wanted, "from {low} over {rise} s: {hits:?}");
    }
}

/// As a person plays it, over a chord that's held.
#[test]
fn a_quiet_hat_just_before_a_kick_is_one_hit_with_it() {
    let hat = hiss(6_000.0, 15_000.0, 5);
    for level in [0.0, 0.03] {
        let mut chords = Made::new(48_000, 0.8);
        chord(&mut chords, -1.0, 3.0, level, 0.005, 4);
        for ms in [10, 20, 28] {
            let mut made = chords.clone();
            made.add(0.4, 0.15, [1.0, 1.0], |t| 0.06 * hat(t) * fall(t, 0.05));
            made.add(0.4 + ms as f64 / 1_000.0, 0.4, [1.0, 1.0], kick);
            let near = |hit: &&Hit| hit.frame.abs_diff(19_200) < 1_920;
            let found = made.hits();
            let name = format!("{ms} ms ahead, chord {level}");
            assert_eq!(found.iter().filter(near).count(), 1, "{name}: {found:?}");
        }
    }
}

/// Two short, dry hats, wherever they fall against the windows the search looks through. The one hit is
/// at either: nearly always the first, and now and then the louder second.
#[test]
fn two_hats_closer_than_30_ms_are_one_wherever_they_are() {
    let hat = hiss(6_000.0, 15_000.0, 5);
    for (apart, wanted) in [(0.022, 1), (0.025, 1), (0.028, 1), (0.034, 2), (0.04, 2)] {
        for shift in 0..10 {
            let start = 0.3 + f64::from(shift) * 0.0005;
            let mut made = Made::new(48_000, 0.6);
            for (at, level) in [(start, 0.3), (start + apart, 0.6)] {
                made.add(at, 0.02, [1.0, 1.0], |t| level * hat(t) * fall(t, 0.005));
            }
            let hits = made.hits();
            let name = format!("{apart} s apart from {start} s");
            assert_eq!(hits.len(), wanted, "{name}: {hits:?}");
            let off = |at: f64| hits[0].frame.abs_diff((at * 48_000.0) as usize);
            let nearest = off(start).min(if wanted == 1 {
                off(start + apart)
            } else {
                usize::MAX
            });
            assert!(nearest <= 48, "{name}: {hits:?}");
        }
    }
}

#[test]
fn each_side_counts_alone() {
    let both = drums(48_000, 122.0, 0.1);
    for quiet in [0, 1] {
        let mut one = both.clone();
        one.sound.iter_mut().for_each(|sample| sample[quiet] = 0.0);
        let found = one.found();
        assert!(found.missed.is_empty(), "without {quiet}: {found:?}");
        found.is_good("one side");
    }
    // Every other hat on the other side.
    let mut apart = Made::new(48_000, 2.0);
    let hat = hiss(6_000.0, 15_000.0, 5);
    for i in 0..8 {
        let at = 0.1 + 0.2 * i as f64;
        let sides = if i % 2 == 0 { [1.0, 0.0] } else { [0.0, 1.0] };
        apart.add(at, 0.15, sides, |t| 0.2 * hat(t) * fall(t, 0.05));
        apart.begins.push(at);
    }
    let found = apart.found();
    assert_eq!(found.within(1.0), 8, "{found:?}");
    assert!(found.extra.is_empty(), "{found:?}");
}

/// Opposite sides would be silent if they were added up.
#[test]
fn opposite_sides_do_not_cancel() {
    let mut made = drums(48_000, 122.0, 0.1);
    let sound = &mut made.sound;
    sound.iter_mut().for_each(|sample| sample[1] = -sample[0]);
    let found = made.found();
    assert!(found.missed.is_empty(), "{found:?}");
    found.is_good("opposite");
}

#[test]
fn quieter_or_with_its_sides_swapped_it_has_the_same_hits() {
    let made = mix(48_000, 122.0, 1);
    let hits = made.hits();
    assert_eq!(made.hits(), hits, "again");

    let mut swapped = made.clone();
    swapped.sound.iter_mut().for_each(|sample| sample.reverse());
    assert_eq!(swapped.hits(), hits, "swapped");

    let mut quiet = made;
    quiet.sound.iter_mut().flatten().for_each(|v| *v *= 0.05);
    let quiet = quiet.hits();
    let frames = |hits: &[Hit]| hits.iter().map(|hit| hit.frame).collect::<Vec<_>>();
    assert_eq!(frames(&quiet), frames(&hits), "26 dB down");
    for (quiet, hit) in quiet.iter().zip(&hits) {
        assert!((quiet.strength - hit.strength).abs() < 0.01);
    }
}

/// The windows then fall elsewhere on the same sound.
#[test]
fn it_does_not_matter_where_the_sound_was_cut_from() {
    let made = mix(48_000, 122.0, 1);
    for later in (0..240).step_by(30) {
        let mut cut = made.clone();
        cut.sound.drain(..later);
        for begins in &mut cut.begins {
            *begins -= later as f64 / 48_000.0;
        }
        let found = cut.found();
        assert!(found.missed.is_empty(), "{later} later: {found:?}");
        found.is_good(&format!("{later} later"));
    }
}

#[test]
fn every_rate_finds_the_same_places() {
    rates_agree(&[44_100]);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn every_rate_finds_the_same_places_in_full() {
    rates_agree(&[44_100, 96_000]);
}

fn rates_agree(rates: &[u32]) {
    let seconds = |rate| {
        let hits = mix(rate, 122.0, 1).hits();
        let at = hits.iter().map(|hit| hit.frame as f64 / rate as f64);
        at.collect::<Vec<_>>()
    };
    let (usual, others) = std::thread::scope(|all| {
        let others: Vec<_> = rates
            .iter()
            .map(|&rate| all.spawn(move || seconds(rate)))
            .collect();
        let others = others
            .into_iter()
            .map(|one| one.join().expect("it's found"));
        (seconds(48_000), others.collect::<Vec<_>>())
    });
    for (&rate, other) in rates.iter().zip(others) {
        assert_eq!(other.len(), usual.len(), "{rate}");
        for (a, b) in other.iter().zip(&usual) {
            assert!((a - b).abs() <= 0.001, "{rate}: {a} s, not {b} s");
        }
    }
}

#[test]
fn it_takes_any_rate_that_measure_takes() {
    for rate in [8_000, 11_025, 22_050, 192_000, 384_000] {
        let mut made = Made::new(rate, 1.0);
        for i in 0..4 {
            made.add(0.1 + 0.2 * i as f64, 0.19, [1.0, 1.0], |t| {
                kick(t) * fall(t, 0.08)
            });
            made.begins.push(0.1 + 0.2 * i as f64);
        }
        let found = made.found();
        assert_eq!(found.within(5.0), 4, "{rate}: {found:?}");
        assert!(found.extra.is_empty(), "{rate}: {found:?}");
    }
    for rate in [0, 7_999, 384_001] {
        assert_eq!(hits(rate, &[], CLEAR), Err(UnusableRate(rate)));
    }
}

/// Four hats, each 6 dB quieter than the one before, and a bass that goes on under them.
#[test]
fn strength_is_what_each_hit_adds() {
    let mut made = Made::new(48_000, 1.6);
    let hat = hiss(6_000.0, 15_000.0, 5);
    for i in 0..4 {
        let level = 0.2 * 0.5f64.powi(i);
        let at = 0.4 + 0.25 * i as f64;
        made.add(at, 0.15, [1.0, 1.0], |t| level * hat(t) * fall(t, 0.05));
    }
    let alone = made.hits();
    made.add(0.0, 1.6, [1.0, 1.0], |t| 0.3 * (TAU * 60.0 * t).sin());
    let mut over = made.hits();
    // The bass begins too.
    over.retain(|hit| hit.frame > 14_400);
    for hits in [alone, over] {
        assert_eq!(hits.len(), 4, "{hits:?}");
        for (i, hit) in hits.iter().enumerate() {
            let wanted = hits[0].strength - 6.02 * i as f64;
            assert!((hit.strength - wanted).abs() < 1.0, "{hits:?}");
        }
    }
}

#[test]
fn asking_for_clearer_hits_gives_fewer() {
    let made = mix(48_000, 122.0, 1);
    let found = |clear| {
        let hits = hits(48_000, &made.sound, clear).unwrap();
        hits.into_iter().map(|hit| hit.frame).collect::<Vec<_>>()
    };
    let (usual, clearer) = (found(CLEAR), found(2.0));
    assert!(!clearer.is_empty());
    assert!(clearer.len() < usual.len(), "{}", clearer.len());
    assert!(clearer.iter().all(|frame| usual.contains(frame)));
    assert_eq!(found(f64::INFINITY), []);
}

/// A quiet copy after 300 ms is a hit too: nothing tells it from one that was played.
#[test]
fn a_clear_echo_is_a_hit() {
    let mut made = Made::new(48_000, 1.0);
    let hat = hiss(2_000.0, 9_000.0, 5);
    for (at, level) in [(0.1, 0.3), (0.4, 0.1)] {
        made.add(at, 0.15, [1.0, 1.0], |t| level * hat(t) * fall(t, 0.05));
        made.begins.push(at);
    }
    let found = made.found();
    assert_eq!(found.within(1.0), 2, "{found:?}");
    assert!(found.extra.is_empty(), "{found:?}");
}

#[test]
fn values_that_are_not_numbers_count_as_nothing() {
    let mut made = drums(48_000, 122.0, 0.1);
    let mut zeros = made.clone();
    for (i, value) in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY]
        .into_iter()
        .enumerate()
    {
        made.sound[20_000 + 7_000 * i][i % 2] = value;
        zeros.sound[20_000 + 7_000 * i][i % 2] = 0.0;
    }
    assert_eq!(made.hits(), zeros.hits());
    assert!(!made.hits().is_empty());
}

#[test]
fn every_cut_is_2_ms_before_its_hit() {
    for (rate, before) in [(44_100, 88), (48_000, 96), (96_000, 192)] {
        let made = drums(rate, 122.0, 0.1);
        let hits = made.hits();
        let cuts = cuts(rate, &hits);
        assert_eq!(cuts.len(), 64);
        for ((cut, hit), begins) in cuts.iter().zip(&hits).zip(&made.begins) {
            assert_eq!(*cut, hit.frame - before);
            // At least the millisecond that a note takes to fade in.
            let early = begins - *cut as f64 / rate as f64;
            assert!(early >= 0.001, "{early} s before {begins} s");
        }
    }
}

#[test]
fn a_cut_is_never_before_the_start_or_the_hit_in_front() {
    let at = |frames: &[usize]| {
        let hit = |&frame| Hit {
            frame,
            strength: 0.0,
        };
        cuts(48_000, &frames.iter().map(hit).collect::<Vec<_>>())
    };
    assert_eq!(at(&[]), []);
    assert_eq!(at(&[0, 2_000]), [0, 1_904]);
    assert_eq!(at(&[50, 2_000]), [0, 1_904]);
    assert_eq!(at(&[96, 97, 150, 247]), [0, 97, 98, 151]);
}

//! Low notes that follow each other with no gap. Nothing gets louder there, only the wave changes.
use super::*;

const RATE: u32 = 48_000;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Plays {
    Saw,
    /// Twice the same saw, 7 cents flat and 7 sharp.
    Pair,
    Square,
    Sine,
    /// A saw through a filter at 300 Hz.
    Filtered,
}

const ALL: [Plays; 5] = [
    Plays::Saw,
    Plays::Pair,
    Plays::Square,
    Plays::Sine,
    Plays::Filtered,
];

impl Plays {
    /// Plays one note, whose pitch can move by so many semitones at each moment. In and out over so many seconds.
    fn plays(
        self,
        made: &mut Made,
        (start, held): (f64, f64),
        note: f64,
        (rise, fade): (f64, f64),
        moves: impl Fn(f64) -> f64,
        dice: &mut Dice,
    ) {
        let hz = hz(note);
        let voices: &[(f64, f64)] = match self {
            Plays::Pair => &[(0.996, 0.25), (1.004, 0.25)],
            Plays::Sine => &[(1.0, 0.5)],
            _ => &[(1.0, 0.4)],
        };
        let level = |n: f64| match self {
            Plays::Sine => (n == 1.0) as u8 as f64,
            Plays::Square => (n % 2.0) / n,
            Plays::Filtered => 1.0 / n / (1.0 + (n * hz / 300.0).powi(2)),
            Plays::Saw | Plays::Pair => 1.0 / n,
        };
        let many = if self == Plays::Sine {
            1
        } else {
            (9_000.0 / hz) as usize
        };
        let levels: Vec<f64> = (1..=many).map(|n| level(n as f64)).collect();
        let wave: Vec<f64> = (0..=4_096)
            .map(|i| overtones(i as f64 / 4_096.0, &levels))
            .collect();
        let rate = made.rate as f64;
        let first = (start * rate).ceil() as usize;
        let last = (((start + held) * rate) as usize).min(made.sound.len());
        for &(tune, loud) in voices {
            let mut turn = dice.roll();
            for (i, both) in (first..last).zip(&mut made.sound[first..last]) {
                let t = i as f64 / rate - start;
                let at = turn * 4_096.0;
                let (k, part) = (at as usize, at.fract());
                let value = wave[k] + part * (wave[k + 1] - wave[k]);
                let edges = (t / rise).min(1.0) * ((held - t) / fade).min(1.0);
                for sample in both {
                    *sample += (loud * edges * value) as f32;
                }
                turn = (turn + hz * tune * 2f64.powf(moves(t) / 12.0) / rate).fract();
            }
        }
    }
}

/// Ten notes between E1 and E3, `step` semitones apart, or mixed if it's 0. `gap` is the seconds between them, or how long
/// both sound if it's less than 0. The first isn't counted: something does get louder there.
fn line(rate: u32, plays: Plays, step: i32, gap: f64, long: f64, seed: u32) -> Made {
    // Other notes and waves for each kind of line.
    let mut dice = Dice(seed * 31 + step as u32 * 1_009 + (long * 8_000.0) as u32);
    let mut made = Made::new(rate, 0.2 + 10.0 * long);
    let mut note = 28 + (dice.roll() * 24.0) as i32;
    for i in 0..10 {
        let start = 0.1 + f64::from(i) * long;
        let edges = match gap < 0.0 {
            true => ((-gap).min(0.005), -gap),
            false => (0.002, 0.002),
        };
        plays.plays(
            &mut made,
            (start, long - gap),
            note.into(),
            edges,
            |_| 0.0,
            &mut dice,
        );
        if i > 0 {
            made.begins.push(start);
        }
        let step = match step {
            0 => [1, 2, 3, 5, 7, 12][(dice.roll() * 6.0) as usize],
            step => step,
        };
        note += if dice.roll() < 0.5 { step } else { -step };
        if note > 52 {
            note -= 2 * step;
        } else if note < 28 {
            note += 2 * step;
        }
    }
    made
}

/// How many notes there are, how many are found within 15 ms and within 5, and how many hits are extra.
#[derive(Clone, Copy, Debug, Default)]
struct Count {
    notes: usize,
    within_15: usize,
    within_5: usize,
    extra: usize,
}

impl Count {
    /// Without the first note and the end.
    fn add(&mut self, made: &Made) {
        let rate = made.rate as f64;
        let ends = made.sound.len() as f64 / rate - 0.11;
        let mut hits = made.hits();
        hits.retain(|hit| (0.13..ends).contains(&(hit.frame as f64 / rate)));
        let found = Found::new(made, &hits);
        self.notes += made.begins.len();
        self.within_15 += found.within(15.0);
        self.within_5 += found.within(5.0);
        self.extra += found.extra.len();
    }
}

/// So many lines of each kind.
fn lines(steps: &[i32], seeds: u32) {
    let count = |plays, gap| {
        let mut here = Count::default();
        for &step in steps {
            for long in [0.25, 0.125] {
                for seed in 1..=seeds {
                    here.add(&line(RATE, plays, step, gap, long, seed));
                }
            }
        }
        here
    };
    // Side by side: one after another they take 14 s in the full check, longer than any other test.
    let kinds = ALL.map(|plays| [0.004, 0.0, -0.005, -0.02].map(|gap| (plays, gap)));
    let counts: Vec<_> = std::thread::scope(|threads| {
        let kinds = kinds.as_flattened().iter();
        let kinds =
            kinds.map(|&(plays, gap)| (plays, gap, threads.spawn(move || count(plays, gap))));
        let kinds: Vec<_> = kinds.collect();
        let done = |(plays, gap, one): (_, _, std::thread::ScopedJoinHandle<Count>)| {
            (plays, gap, one.join().expect("it counts"))
        };
        kinds.into_iter().map(done).collect()
    });
    let mut all = Count::default();
    for (plays, gap, here) in counts {
        println!("{plays:?}, {gap} s between: {here:?}");
        // Where both sound for 20 ms, a semitone is often missed.
        let least = if gap == -0.02 { 7 } else { 8 };
        assert!(
            10 * here.within_15 >= least * here.notes,
            "{plays:?} {gap}: {here:?}"
        );
        all.notes += here.notes;
        all.within_15 += here.within_15;
        all.within_5 += here.within_5;
        all.extra += here.extra;
    }
    println!("All: {all:?}");
    assert!(10 * all.within_15 >= 9 * all.notes, "{all:?}");
    assert!(2 * all.within_5 >= all.notes, "{all:?}");
    assert!(100 * all.extra <= all.notes, "{all:?}");
}

#[test]
fn a_change_of_note_is_a_hit_though_nothing_gets_louder() {
    lines(&[12, 0], 1);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_change_of_note_is_a_hit_though_nothing_gets_louder_in_full() {
    lines(&[1, 7, 12, 0], 5);
}

#[test]
fn a_change_of_note_is_a_hit_at_other_rates() {
    for rate in [22_050, 44_100, 96_000] {
        let mut count = Count::default();
        for (plays, seed) in ALL.into_iter().zip(1..) {
            count.add(&line(rate, plays, 0, 0.0, 0.25, seed));
            count.add(&line(rate, plays, 7, 0.004, 0.125, seed));
        }
        println!("{rate}: {count:?}");
        assert!(10 * count.within_15 >= 9 * count.notes, "{rate}: {count:?}");
        assert!(count.extra <= 1, "{rate}: {count:?}");
    }
}

/// Sometimes the wave happens to begin again where it was, and there's nothing to hear.
#[test]
fn the_same_note_again_is_mostly_a_hit() {
    for plays in ALL {
        let mut count = Count::default();
        for seed in 1..=6 {
            let mut dice = Dice(seed * 91);
            let mut made = Made::new(RATE, 2.2);
            let note = (28 + seed * 5 % 24).into();
            for i in 0..8 {
                let start = 0.1 + f64::from(i) * 0.25;
                plays.plays(
                    &mut made,
                    (start, 0.25),
                    note,
                    (0.002, 0.002),
                    |_| 0.0,
                    &mut dice,
                );
                if i > 0 {
                    made.begins.push(start);
                }
            }
            count.add(&made);
        }
        println!("{plays:?}: {count:?}");
        assert!(
            10 * count.within_15 >= 6 * count.notes,
            "{plays:?}: {count:?}"
        );
        assert_eq!(count.extra, 0, "{plays:?}: {count:?}");
    }
}

/// One low note held for 1.6 s, whose pitch moves like this. Gives how many have another hit than their first.
fn is_one_hit(name: &str, seeds: u32, moves: impl Fn(f64) -> f64) -> u32 {
    let notes: Vec<u32> = (1..=seeds).map(|seed| 28 + seed * 7 % 24).collect();
    held(name, &notes, moves)
}

fn held(name: &str, notes: &[u32], moves: impl Fn(f64) -> f64) -> u32 {
    let mut wrong = 0;
    for plays in ALL {
        for (&note, seed) in notes.iter().zip(1..) {
            let mut made = Made::new(RATE, 1.8);
            let note = note.into();
            let mut dice = Dice(seed * 77);
            plays.plays(
                &mut made,
                (0.1, 1.6),
                note,
                (0.005, 0.02),
                &moves,
                &mut dice,
            );
            // Close to the first hit it can be a wave: `low` holds how often that is.
            let mut hits = made.hits();
            assert!(
                !hits.is_empty(),
                "{name}: {plays:?} on {note} has no first hit"
            );
            hits.retain(|hit| hit.frame > 24_000);
            if !hits.is_empty() {
                println!("{name}: {plays:?} on {note}: {hits:?}");
                wrong += 1;
            }
        }
    }
    wrong
}

#[test]
fn a_held_note_with_vibrato_has_no_other_hit() {
    let vibrato = |t: f64| 0.5 * (TAU * 5.0 * t).sin();
    // One of the pairs has one without looking for changes of note too: `low` holds how often a low wave is a hit.
    let wrong = is_one_hit("vibrato", 4, vibrato);
    assert!(wrong <= 1, "{wrong} of 20");
}

/// From 175 to 2,100 Hz. A high note also repeats after two or more of its waves, but which of those fits best jumps about.
fn higher(notes: &[u32]) {
    let mut wrong = 0;
    for (by, speed) in [(0.3, 4.0), (0.5, 5.0), (1.0, 6.0)] {
        wrong += held("vibrato", notes, |t| by * (TAU * speed * t).sin());
    }
    wrong += held("slide", notes, |t| -12.0 * (t - 0.4).clamp(0.0, 1.0));
    println!("{wrong} of {} have a hit", 20 * notes.len());
    // One of the pairs nearly cancels itself out for a moment, at 175 Hz.
    assert!(wrong <= 1, "{wrong}");
}

#[test]
fn a_higher_note_that_moves_has_no_other_hit() {
    higher(&[54, 65, 81]);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_higher_note_that_moves_has_no_other_hit_in_full() {
    higher(&[53, 54, 55, 57, 60, 65, 69, 76, 81, 88, 96]);
}

/// As in First song: each note is short and rings into the next, and its filter closes while it's held. The new wave only
/// goes on a while after the note begins, and that isn't another note. 76 and 218 are the two of 250 where it was one.
#[test]
fn a_note_that_was_heard_is_not_found_again_a_little_later() {
    let beat = 60.0 / 126.0;
    for seed in [1, 2, 3, 76, 218] {
        let mut dice = Dice(seed * 13);
        let mut made = Made::new(RATE, 8.0 * beat + 0.2);
        for (at, note) in [
            (0.5, 33.0),
            (0.75, 33.0),
            (1.5, 33.0),
            (2.75, 36.0),
            (3.5, 33.0),
            (4.5, 33.0),
            (4.75, 33.0),
            (5.5, 33.0),
            (6.75, 31.0),
            (7.5, 40.0),
        ] {
            let start = at * beat;
            let mut turn = dice.roll();
            let (mut slow, mut slower) = (0.0, 0.0);
            for i in (start * RATE as f64) as usize..made.sound.len() {
                let t = i as f64 / RATE as f64 - start;
                let held = 0.22 * beat;
                let edges = (t / 0.001).min(1.0) * (1.0 - (t - held) / 0.04).clamp(0.0, 1.0);
                if t > held + 0.04 {
                    break;
                }
                turn = (turn + hz(note) / RATE as f64).fract();
                let cutoff = 220.0 * 2f64.powf(26.0 / 12.0 * (1.0 - t / 0.22).max(0.0));
                let follow = 1.0 - (-TAU * cutoff / RATE as f64).exp();
                slow += follow * (2.0 * turn - 1.0 - slow);
                slower += follow * (slow - slower);
                for sample in &mut made.sound[i] {
                    *sample += (0.35 * edges * slower) as f32;
                }
            }
            made.begins.push(start);
        }
        let found = Found::new(&made, &made.hits());
        assert_eq!(found.within(30.0), 10, "{seed}: {found:?}");
        assert_eq!(found.extra, [], "{seed}");
    }
}

#[test]
fn a_glide_has_no_hit_on_its_way() {
    for (by, long) in [(5.0, 0.2), (-7.0, 0.2), (7.0, 0.3), (12.0, 0.4)] {
        let glide = |t: f64| by * ((t - 0.6) / long).clamp(0.0, 1.0);
        assert_eq!(is_one_hit("glide", 3, glide), 0, "{by} in {long} s");
    }
}

/// An octave in a fifth of a second is nearly a new note. Four of these have a hit without looking for changes of note too.
#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_fast_glide_seldom_has_a_hit_in_full() {
    let mut wrong = 0;
    for by in [-12.0, -5.0, 2.0, 5.0, 7.0, 12.0] {
        for long in [0.2, 0.3] {
            let glide = |t: f64| by * ((t - 0.6) / long).clamp(0.0, 1.0);
            wrong += is_one_hit("glide", 6, glide);
        }
    }
    println!("{wrong} of 360 glides have a hit");
    assert!(wrong <= 4 + 6, "{wrong}");
}

#[test]
fn a_filter_that_moves_over_a_held_note_has_no_hit() {
    for seed in 1..=4 {
        let mut made = Made::new(RATE, 2.2);
        let note = (28 + seed * 7 % 24).into();
        let mut dice = Dice(seed);
        Plays::Saw.plays(
            &mut made,
            (0.1, 2.0),
            note,
            (0.005, 0.02),
            |_| 0.0,
            &mut dice,
        );
        let (mut slow, mut slower) = (0.0, 0.0);
        for (i, both) in made.sound.iter_mut().enumerate() {
            let since = i as f64 / RATE as f64 - 0.1;
            let cutoff = 100.0 * 2f64.powf(5.0 * (TAU * since / 4.0).sin().max(0.0));
            let follow = 1.0 - (-TAU * cutoff / RATE as f64).exp();
            slow += follow * (both[0] as f64 - slow);
            slower += follow * (slow - slower);
            *both = [slower as f32; 2];
        }
        let mut hits = made.hits();
        hits.retain(|hit| hit.frame > 24_000);
        assert_eq!(hits, [], "{note}");
    }
}

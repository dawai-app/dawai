use super::*;

/// `made`, but at any lowest note and after a filter that closes at `closes` Hz.
fn dull(rate: u32, hz: f64, closes: f64, rise: f64, seed: u32) -> Made {
    let mut made = Made::new(rate, 1.2);
    let mut dice = Dice(seed * 77);
    for out in [-7.0, 7.0] {
        let hz = hz * 2f64.powf(out / 1_200.0);
        let levels: Vec<f64> = (1..=(9_000.0 / hz) as usize)
            .map(|n| n as f64)
            .map(|n| 1.0 / n / (1.0 + (n * hz / closes).powi(4)).sqrt())
            .collect();
        let turn = dice.roll();
        made.add(0.1, 1.1, [0.25; 2], |t| {
            overtones(hz * t + turn, &levels) * (t / rise).min(1.0) * ((1.1 - t) / 0.02).min(1.0)
        });
    }
    if rise == HELD {
        made.begins.push(0.1);
    }
    made
}

#[test]
fn trial_others() {
    for rate in [44_100, 96_000] {
        let all =
            KINDS.map(|(plays, hz, rise, _)| wrong(8, |seed| made(rate, plays, hz, rise, seed)));
        println!(
            "T at {rate}, of 8 each: {all:?} sum {}",
            all.iter().sum::<u32>()
        );
    }
    let all = KINDS
        .map(|(plays, hz, rise, _)| wrong(30, |seed| made(RATE, plays, hz, rise, seed + 1_000)));
    println!(
        "T other starts, of 30 each: {all:?} sum {}",
        all.iter().sum::<u32>()
    );
    for plays in [Plays::One, Plays::Pair, Plays::Chord] {
        for rise in [HELD, SWELLS] {
            let all = [33.0, 46.2, 49.0, 58.3, 65.4, 73.4, 92.5, 98.0, 110.0]
                .map(|hz| wrong(15, |seed| made(RATE, plays, hz, rise, seed + 2_000)));
            println!("T {plays:?} {rise} at 33 46 49 58 65 73 92 98 110, of 15 each: {all:?}");
        }
    }
    for rise in [HELD, SWELLS] {
        for closes in [500.0, 1_500.0] {
            let all =
                [41.0, 55.0, 73.4].map(|hz| wrong(10, |seed| dull(RATE, hz, closes, rise, seed)));
            println!("T filter at {closes}, {rise}, at 41 55 73, of 10 each: {all:?}");
        }
    }
}

#[test]
fn trial_mixes() {
    for bpm in [100.0, 122.0, 140.0, 170.0] {
        let (mut missed, mut extra) = (0, 0);
        for seed in 1..=12 {
            let found = mix(RATE, bpm, seed).found();
            missed += found.missed.len();
            extra += found.extra.len();
        }
        println!("T 12 mixes at {bpm}: missed {missed}, extra {extra}");
    }
}

#[test]
fn trial_252() {
    let hat = hiss(6_000.0, 15_000.0, 5);
    let (mut bad, mut tries) = (0, 0);
    for level in [0.0, 0.01, 0.03, 0.06] {
        let mut pad = Made::new(RATE, 1.0);
        chord(&mut pad, -1.0, 3.0, level, 0.005, 4);
        for loud in [0.03, 0.06, 0.12] {
            for ms in [0, 5, 10, 15, 20, 25, 28] {
                for shift in [0.0, 0.0013, 0.0031] {
                    let mut made = pad.clone();
                    let at = 0.5 + shift;
                    made.add(at, 0.15, [1.0; 2], |t| loud * hat(t) * fall(t, 0.05));
                    made.add(at + ms as f64 / 1_000.0, 0.4, [1.0; 2], kick);
                    let near = |hit: &&Hit| (hit.frame as f64 / RATE as f64 - at).abs() < 0.04;
                    tries += 1;
                    bad += u32::from(made.hits().iter().filter(near).count() != 1);
                }
            }
        }
    }
    println!("T reviewer-95's tries: {bad} of {tries} wrong");
}

#[test]
fn trial_first_song() {
    let file = std::fs::read(std::env::var("FIRST_SONG").unwrap()).unwrap();
    let data = file.windows(4).position(|w| w == b"data").unwrap() + 8;
    let bits = u16::from_le_bytes([file[34], file[35]]);
    let rate = u32::from_le_bytes([file[24], file[25], file[26], file[27]]);
    assert_eq!(
        (bits, rate, file[22]),
        (24, RATE, 2),
        "format {:?}",
        &file[20..36]
    );
    let one = |b: &[u8]| i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2f32.powi(31);
    let sound: Vec<[f32; 2]> = file[data..]
        .chunks_exact(6)
        .map(|b| [one(&b[..3]), one(&b[3..])])
        .collect();
    let beat = RATE as f64 * 60.0 / 126.0;
    let at = |beats: f64| (beats * beat).round() as usize;
    let (mut least, mut others) = (usize::MAX, Vec::new());
    for start in 0..24 {
        let first = at(8.0) + start * 10;
        let found = hits(RATE, &sound[first..at(64.0)], CLEAR).unwrap();
        let mut on = 0;
        for hit in found {
            let steps = (hit.frame + first) as f64 / beat * 4.0;
            if (steps - steps.round()).abs() / 4.0 * beat < 48.0 {
                on += 1;
            } else {
                others.push((steps * 25.0).round() / 100.0);
            }
        }
        least = least.min(on);
    }
    let start = hits(RATE, &sound[..at(8.0)], CLEAR).unwrap();
    let begins: Vec<f64> = start
        .iter()
        .map(|hit| (hit.frame as f64 / beat * 1_000.0).round() / 1_000.0)
        .collect();
    println!(
        "T First song: at least {least} on the steps, others {others:?}; beats 0-8: {} {begins:?}",
        begins.len()
    );
}

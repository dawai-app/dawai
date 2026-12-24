use super::*;
use measure::waves::G;

fn touching(plays: Plays, seed: u32) -> Made {
    line(plays, 0.004, seed)
}

/// Every set of numbers on the same sounds. `GRID` is one set a line: a name and `place=value`.
#[test]
fn grid() {
    let mut kinds: Vec<Vec<Made>> = Vec::new();
    for (plays, hz, rise, _) in KINDS {
        kinds.push((1..=30).map(|seed| made(RATE, plays, hz, rise, seed)).collect());
    }
    let limits = KINDS.map(|k| k.3);
    // The same with other starts and pitches.
    let mut others: Vec<Made> = Vec::new();
    for plays in [Plays::One, Plays::Pair, Plays::Chord] {
        for rise in [HELD, SWELLS] {
            for hz in [46.2, 49.0, 58.3, 65.4, 73.4, 92.5, 104.0] {
                others.extend((0..8).map(|seed| made(RATE, plays, hz, rise, seed + 2_000)));
            }
        }
    }
    let lines: Vec<Made> = (1..=30).map(|seed| line(Plays::Pair, 0.08, seed)).collect();
    let touch = [Plays::One, Plays::Pair].map(|p| (1..=20).map(|s| touching(p, s)).collect::<Vec<_>>());
    let touch2 = [Plays::One, Plays::Pair].map(|p| (101..=140).map(|s| touching(p, s)).collect::<Vec<_>>());
    let mixes = [140.0, 170.0].map(|bpm| (1..=24).map(|seed| mix(RATE, bpm, seed)).collect::<Vec<_>>());
    let sets: Vec<String> = std::env::var("GRID").unwrap().lines().map(String::from).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let one = |set: &str| {
        let mut numbers = [5.0, 0.5, 0.9, 0.9, 3.0, 0.9, 0.0, 0.0];
        for part in set.split_whitespace() {
            let (at, value) = part.split_once('=').unwrap();
            numbers[at.parse::<usize>().unwrap()] = value.parse().unwrap();
        }
        G.with(|g| *g.borrow_mut() = numbers);
        let bad = |all: &Vec<Made>| all.iter().filter(|made| !is_right(made)).count();
        let table: Vec<usize> = kinds.iter().map(bad).collect();
        let over: usize = table.iter().zip(limits).map(|(&n, most)| n.saturating_sub(most as usize)).sum();
        let found = |all: &Vec<Made>| -> usize {
            all.iter()
                .map(|line| {
                    let hits: Vec<f64> = line.hits().iter().map(|h| h.frame as f64 / RATE as f64).filter(|&at| at > 0.2).collect();
                    line.begins[1..].iter().filter(|b| hits.iter().any(|h| (h - *b).abs() < 0.03)).count()
                })
                .sum()
        };
        let mixed = mixes.iter().map(|all| {
            let found: Vec<_> = all.iter().map(Made::found).collect();
            (found.iter().map(|f| f.missed.len()).sum::<usize>(), found.iter().map(|f| f.extra.len()).sum::<usize>())
        });
        let mixed: Vec<_> = mixed.collect();
        println!(
            "{set:34} sum {:3} over {over:2} | others {:2} | line {} | touch {:?} {:?} of 280 | mix {mixed:?} | {table:?}",
            table.iter().sum::<usize>(), bad(&others), bad(&lines), touch.each_ref().map(found), touch2.each_ref().map(found)
        );
    };
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                while let Some(set) = sets.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    one(set);
                }
            });
        }
    });
}

#[test]
fn song() {
    let file = std::fs::read("/work/first.wav").unwrap();
    let data = file.windows(4).position(|w| w == b"data").unwrap() + 8;
    assert_eq!((file[34], file[22]), (24, 2));
    let one = |b: &[u8]| i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2f32.powi(31);
    let sound: Vec<[f32; 2]> = file[data..].chunks_exact(6).map(|b| [one(&b[..3]), one(&b[3..])]).collect();
    let beat = RATE as f64 * 60.0 / 126.0;
    let at = |beats: f64| (beats * beat).round() as usize;
    for bands in [-1.0, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.5, 2.0] {
        G.with(|g| *g.borrow_mut() = [5.0, 0.46, bands, 0.8, if bands < 0.0 { 999.0 } else { 3.0 }, 0.9, 20.0, 0.0]);
        let (mut least, mut others) = (usize::MAX, Vec::new());
        for start in 0..24 {
            let first = at(8.0) + start * 10;
            let mut on = 0;
            for hit in hits(RATE, &sound[first..at(64.0)], CLEAR).unwrap() {
                let steps = (hit.frame + first) as f64 / beat * 4.0;
                if (steps - steps.round()).abs() / 4.0 * beat < 48.0 { on += 1 } else { others.push((steps * 25.0).round() / 100.0) }
            }
            least = least.min(on);
        }
        let start = hits(RATE, &sound[..at(8.0)], CLEAR).unwrap();
        let begins: Vec<f64> = start.iter().map(|h| (h.frame as f64 / beat * 100.0).round() / 100.0).collect();
        println!("sum bands {bands}: at least {least}, others {}; 0-8: {} {begins:?}", others.len(), begins.len());
    }
}

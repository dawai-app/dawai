//! How long looking for clashes takes: 30 tracks, none of them ever silent, over 8 bars and
//! over a song of 5 minutes.
//! `cargo run --release -p measure --example clashes`
use measure::ClashMeter;
use std::time::Instant;

fn main() {
    for (rate, bpm, bars) in [
        (44_100, 122.0, 8),
        (48_000, 122.0, 8),
        (48_000, 60.0, 8),
        (96_000, 122.0, 8),
        (48_000, 122.0, 152),
    ] {
        let beat = 60.0 / bpm * rate as f64;
        let beats: Vec<u64> = (0..bars * 4).map(|i| (i as f64 * beat) as u64).collect();
        let end = ((bars * 4) as f64 * beat) as u64;
        let mut meter = ClashMeter::new(rate, 30, &beats, end).expect("a rate and beats it takes");
        let mut took = std::time::Duration::ZERO;
        let mut piece = [[0.0f32; 2]; 512];
        for from in (0..end as usize).step_by(piece.len()) {
            for track in 0..30 {
                for (i, sample) in piece.iter_mut().enumerate() {
                    let turns = (from + i) as f32 * (1 + track % 7) as f32 * 0.011;
                    *sample = [turns.sin() * 0.2, turns.cos() * 0.1];
                }
                let start = Instant::now();
                meter.add(track, &piece);
                took += start.elapsed();
            }
        }
        let start = Instant::now();
        let found = meter.finish();
        let last = start.elapsed();
        println!(
            "{bars} bars at {bpm} bpm and {rate} Hz: {:.2?}, of which {last:.2?} once all was added. \
             {} clashes told",
            took + last,
            found.worst.len()
        );
    }
}

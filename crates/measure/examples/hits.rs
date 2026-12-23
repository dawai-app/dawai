//! How long looking for hits takes: a minute with a drum every eighth of a second.
//! `cargo run --release -p measure --example hits`
use measure::{CLEAR, hits};
use std::time::Instant;

fn main() {
    for rate in [44_100, 48_000, 96_000] {
        let apart = rate as usize / 8;
        let sound: Vec<[f32; 2]> = (0..60 * rate as usize)
            .map(|i| {
                let since = (i % apart) as f32 / rate as f32;
                let ring = 0.5 * (-40.0 * since).exp();
                [ring * (since * 9_000.0).cos(), ring * (since * 700.0).sin()]
            })
            .collect();
        let start = Instant::now();
        let found = hits(rate, &sound, CLEAR).expect("a rate it takes");
        println!(
            "A minute at {rate} Hz: {:.0?}. {} hits found",
            start.elapsed(),
            found.len()
        );
    }
}

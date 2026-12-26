//! Throwaway: what's above 2 kHz where a note outside a Notes box is cut off or comes in partway.
use kit::engine::{Cell, Given, Row};
use kit::*;
use nodes as _;

fn tone(hz: f32) -> Audio {
    Audio { rate: 48_000.0, root: 60.0, beats: None, loops: None,
        sound: (0..96_000).map(|i| [(i as f32 / 48_000.0 * hz * TAU).sin(); 2]).collect() }
}

/// In dB, against the recording's own peak: the loudest thing left by a sharp high-pass.
fn click(sound: &[f32], from: usize, to: usize) -> f64 {
    let half = 512i32;
    let taps: Vec<f64> = (-half..=half).map(|n| {
        let x = std::f64::consts::PI * n as f64;
        let low = if n == 0 { 4_000.0 / 48_000.0 } else { (x * 4_000.0 / 48_000.0).sin() / x };
        let turn = (n + half) as f64 / (2 * half) as f64 * std::f64::consts::TAU;
        let window = 0.35875 - 0.48829 * turn.cos() + 0.14128 * (2.0 * turn).cos() - 0.01168 * (3.0 * turn).cos();
        (f64::from(n == 0) - low) * window
    }).collect();
    let most = (from..to).map(|at| {
        let sum: f64 = taps.iter().enumerate().map(|(k, by)| {
            let i = at as i32 + k as i32 - half;
            by * f64::from(if i < 0 { 0.0 } else { sound.get(i as usize).copied().unwrap_or(0.0) })
        }).sum();
        sum.abs()
    }).fold(1e-9, f64::max);
    20.0 * most.log10()
}

fn main() {
    // Each at the loudest place of a 100 Hz wave: block 45 is 3 turns in, and 120 samples more is a quarter turn.
    for hz in [100.0, 50.0] {
        let audio = tone(hz);
        let quarter = 1.0 / hz as f64 / 4.0;
        let peak = (1..200).max_by_key(|b| (audio.sound[b * BLOCK][0].abs() * 1e5) as i32).unwrap();
        for (what, notes, jumps, at) in [
            ("the song starts partway into a note", vec![(100, quarter)], vec![100], 100),
            ("a new note", vec![(0, 0.0), (peak, 0.0)], vec![], peak),
            ("a jump, with nothing there", vec![(0, 0.0)], vec![peak], peak),
            ("a jump into a held note", vec![(0, 0.0), (peak, quarter * 3.0)], vec![peak], peak),
        ] {
            let heard = ["sampler_mid", "sampler"].map(|id| {
                let def = kit::describe::find(id).unwrap();
                let mut runner = (def.one)(SampleRate(48_000.0));
                let given: Vec<_> = def.settings.iter().map(|s| Given::still(s.gets(Wide([s.start])))).collect();
                let mut values: Vec<_> = def.list.iter().flat_map(|l| l.each).map(|s| Cell::Number(s.start)).collect();
                values[0] = Cell::Sample(Some(&audio));
                let mut sound = vec![];
                for b in 0..400 {
                    let mut io: Io<1> = Io::quiet();
                    let begins = notes.iter().find(|n: &&(usize, f64)| n.0 == b);
                    io.started = Which([begins.is_some()]);
                    io.note.since = [begins.map_or(0.0, |n| n.1)];
                    io.note.held = Which::ALL;
                    io.jumped = b == 0 || jumps.contains(&b);
                    runner.play(&given, &[Row { id: 1, values: &values }], &mut io);
                    sound.extend(io.sound.iter().map(|s| s.left.0[0]));
                }
                click(&sound, at * BLOCK - 600, at * BLOCK + 900)
            });
            println!("CLICK {hz} Hz, {what}: before {:.1} dB, after {:.1} dB", heard[0], heard[1]);
        }
    }
}

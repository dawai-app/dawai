//! Makes saw.wav, the recording of the saw's copies: `cargo run --release -p nodes --example saw_recording`. Never
//! merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;
/// Each part lasts this many seconds.
const PART: usize = 6;

/// A held chord (A, C sharp, E) with these settings, both sides.
fn chord(copies: f32, detune: f32, spread: f32) -> Vec<[f32; 2]> {
    let mut all = vec![[0.0f32; 2]; RATE * PART];
    for (seed, note) in [(1, 57.0), (2, 61.0), (3, 64.0)] {
        // 120 beats a minute, so two beats a second.
        let beats = 2.0 * PART as f64;
        let heard = Try::node("saw")
            .set("copies", copies)
            .set("detune", detune)
            .set("spread", spread)
            .set("level", -12.0)
            .random(seed)
            .note(note, beats)
            .play(beats);
        let both = heard.sound.iter().zip(&heard.right);
        assert!(both.len() >= all.len(), "too short");
        for (sum, (left, right)) in all.iter_mut().zip(both) {
            sum[0] += left;
            sum[1] += right;
        }
    }
    // Comes in over 5 ms and goes out over 50, so the parts don't click into each other.
    for (i, both) in all.iter_mut().enumerate() {
        let t = i as f64 / RATE as f64;
        let by = ((t / 0.005).min(1.0) * ((PART as f64 - t) / 0.05).clamp(0.0, 1.0)) as f32;
        *both = both.map(|x| x * by);
    }
    all
}

fn main() {
    let parts = [
        ("1 copy", chord(1.0, 0.2, 70.0)),
        ("2 copies", chord(2.0, 0.2, 70.0)),
        ("3 copies", chord(3.0, 0.2, 70.0)),
        ("7 copies", chord(7.0, 0.2, 70.0)),
        ("7 copies, detune 0.05", chord(7.0, 0.05, 70.0)),
        ("7 copies, detune 1", chord(7.0, 1.0, 70.0)),
        ("7 copies, spread 0", chord(7.0, 0.2, 0.0)),
        ("7 copies, spread 100", chord(7.0, 0.2, 100.0)),
    ];
    let mut all: Vec<[f32; 2]> = Vec::new();
    for (n, (name, both)) in parts.into_iter().enumerate() {
        let peak = both.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
        let rms = (both.iter().map(|x| x[0] * x[0]).sum::<f32>() / both.len() as f32).sqrt();
        println!(
            "from {} s, {name}: peak {:.1} dB, rms {:.1} dB, before turning down",
            n * PART,
            20.0 * peak.log10(),
            20.0 * rms.log10()
        );
        all.extend(both);
    }
    // 6 dB down, so the highest peaks aren't cut off in the file.
    let down = 10f32.powf(-6.0 / 20.0);

    let long = all.len() as u32 * 4;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + long).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 4).to_le_bytes());
    file.extend(4u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(long.to_le_bytes());
    for x in all.iter().flatten() {
        file.extend((((x * down).clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    std::fs::write("saw.wav", file).unwrap();
}

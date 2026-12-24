//! Makes chorus.wav, the recording of the chorus node: `cargo run --release -p nodes --example chorus_recording`.
//! Never merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;
/// Each part lasts this many seconds.
const PART: usize = 10;

/// A held saw chord (A, C sharp, E).
fn chord(t: f64) -> f32 {
    let mut sum = 0.0;
    for hz in [220.0, 277.18, 329.63] {
        for n in 1..=12 {
            let n = f64::from(n);
            sum += (std::f64::consts::TAU * hz * n * t).sin() / n;
        }
    }
    let loud = (t / 0.01).min(1.0) * ((PART as f64 - t) / 0.05).clamp(0.0, 1.0);
    (sum * loud * 0.08) as f32
}

fn main() {
    let node = || Try::node("chorus");
    let parts = [
        ("as it came", node().set("mix", 0.0)),
        ("starting values", node()),
        ("depth 100", node().set("depth", 100.0)),
        ("cycle 0.5", node().set("cycle", 0.5)),
        (
            "flanger: time 2, depth 80, feedback 80, cycle 8",
            node()
                .set("time", 2.0)
                .set("depth", 80.0)
                .set("feedback", 80.0)
                .set("cycle", 8.0),
        ),
    ];
    let mut all: Vec<[f32; 2]> = Vec::new();
    for (n, (name, track)) in parts.into_iter().enumerate() {
        // 120 beats a minute, so two beats a second.
        let heard = track.wave(chord).play(2.0 * PART as f64 + 2.0);
        let both = heard.sound.iter().zip(&heard.right);
        let both: Vec<[f32; 2]> = both.map(|(l, r)| [*l, *r]).take(RATE * PART).collect();
        assert_eq!(both.len(), RATE * PART, "{name} is too short");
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
    // 12 dB down, so the flanger's ringing isn't cut off in the file.
    let down = 10f32.powf(-12.0 / 20.0);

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
    std::fs::write("chorus.wav", file).unwrap();
}

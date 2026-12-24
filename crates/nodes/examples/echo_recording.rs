//! Makes echo.wav, the recording of the echo node: `cargo run --release -p nodes --example echo_recording`. Never
//! merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;
/// Each part lasts this many seconds.
const PART: usize = 12;

/// A short, dull saw chord (A, C, E), from `t` = 0.
fn chord(t: f64) -> f32 {
    let mut sum = 0.0;
    for hz in [220.0, 261.63, 329.63] {
        for n in 1..=10 {
            let n = f64::from(n);
            sum += (std::f64::consts::TAU * hz * n * t).sin() / (n * n);
        }
    }
    let loud = (t / 0.003).min(1.0) * (-t / 0.09).exp();
    (sum * loud * 0.25) as f32
}

fn main() {
    let ringing = Try::node("echo")
        .set("time", 0.75)
        .set("feedback", 80.0)
        .set("sides", 60.0);
    // Ringing while the tempo goes from 126 to 96, over 4 beats and then over 32.
    let slows = |beats: f64| {
        let track = ringing.bpm(126.0).bpm_to(2.0, 96.0, 2.0 + beats);
        track.wave(chord)
    };
    // A chord every second, which is two beats, while the time is turned.
    let turned = |motion: f32| {
        let track = ringing.set("motion", motion);
        let track = track.then(8.0, "time", 0.5).then(16.0, "time", 1.0);
        track.wave(|t| chord(t % 1.0))
    };
    let howl = ringing
        .set("feedback", 115.0)
        .then(16.0, "feedback", 40.0)
        .wave(chord);

    let parts = [
        ("126 to 96 over 4 beats", slows(4.0)),
        ("126 to 96 over 32 beats", slows(32.0)),
        ("time turned, Slide", turned(0.0)),
        ("time turned, Fade", turned(1.0)),
        ("a howl, and turned down at 8 s", howl),
    ];
    let mut all: Vec<[f32; 2]> = Vec::new();
    for (n, (name, track)) in parts.into_iter().enumerate() {
        let heard = track.play(26.0);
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
    // 18 dB down, so the howl isn't cut off in the file.
    let down = 10f32.powf(-18.0 / 20.0);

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
    std::fs::write("echo.wav", file).unwrap();
}

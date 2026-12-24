//! Makes fm.wav, the recording of the FM pair: `cargo run --release -p nodes --example fm_recording`. Never merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;

/// A note held for this many seconds, with these settings. It goes out over its last 50 ms.
fn note(key: f32, seconds: f64, ratio: f32, bite: f32, decay: f32) -> Vec<[f32; 2]> {
    // 120 beats a minute, so two beats a second.
    let beats = 2.0 * seconds;
    let heard = Try::node("fm")
        .set("ratio", ratio)
        .set("bite", bite)
        .set("bite_decay", decay)
        .note(key, beats)
        .play(beats);
    let long = (seconds * RATE as f64) as usize;
    let both = heard.sound.iter().zip(&heard.right).take(long);
    let mut all: Vec<[f32; 2]> = both.map(|(l, r)| [*l, *r]).collect();
    assert_eq!(all.len(), long, "too short");
    for (i, x) in all.iter_mut().enumerate() {
        let t = i as f64 / RATE as f64;
        let by = ((seconds - t) / 0.05).clamp(0.0, 1.0) as f32;
        *x = x.map(|x| x * by);
    }
    all
}

fn main() {
    let mut parts: Vec<(String, Vec<[f32; 2]>)> = Vec::new();
    parts.push((
        "a bell: ratio 3.5, bite 60, bite_decay 3000".into(),
        note(72.0, 4.0, 3.5, 60.0, 3000.0),
    ));
    parts.push((
        "an electric piano: ratio 1, bite 35, bite_decay 900".into(),
        note(60.0, 3.0, 1.0, 35.0, 900.0),
    ));
    for bite in [0.0, 50.0, 100.0] {
        for (name, key) in [("low", 36.0), ("middle", 60.0), ("high", 96.0)] {
            parts.push((
                format!("the {name} note, bite {bite}"),
                note(key, 1.5, 2.0, bite, 600.0),
            ));
        }
    }
    let mut all: Vec<[f32; 2]> = Vec::new();
    for (name, both) in parts {
        let peak = both.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
        let rms = (both.iter().map(|x| x[0] * x[0]).sum::<f32>() / both.len() as f32).sqrt();
        println!(
            "from {:.1} s, {name}: peak {:.1} dB, rms {:.1} dB",
            all.len() as f64 / RATE as f64,
            20.0 * peak.log10(),
            20.0 * rms.log10()
        );
        all.extend(both);
    }
    // As it came: the node's own level, -6 dB, can't cut anything off.
    let down = 1.0f32;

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
    std::fs::write("fm.wav", file).unwrap();
}

//! Makes metal-noise.wav, to listen to, and prints how loud Metal noise is: `cargo run --release -p nodes --example
//! metal_noise_recording`. Never merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0f32, |a, x| a.max(x.abs()))
}

fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

fn main() {
    let metal = Try::node("metal_noise");
    for tone in [200.0, 1000.0, 3000.0, 7000.0, 12_000.0, 16_000.0] {
        for tune in [-24.0, 0.0, 24.0] {
            let at = metal.set("tone", tone).set("tune", tune).set("decay", 400.0);
            let mut top = 0f32;
            let mut strength = 0.0;
            for luck in 0..64 {
                let heard = at.random(luck).play(1.0);
                top = top.max(peak(&heard.sound));
                strength += heard.loud(0.0, 0.2);
            }
            println!("tone {tone}, tune {tune}: highest peak {:+.1} dB, loud {:+.1} dB", db(top), db(strength / 64.0));
        }
    }

    let mut all = vec![0f32; RATE * 34];
    let mut add = |at: f64, sound: Vec<f32>| {
        let from = (at * RATE as f64).round() as usize;
        for (i, x) in sound.iter().enumerate() {
            if from + i < all.len() {
                all[from + i] += x;
            }
        }
    };
    let hit = |decay: f32, tone: f32, tune: f32, luck: u32| {
        let heard = metal.set("decay", decay).set("tone", tone).set("tune", tune).random(luck).play(5.0);
        heard.sound[..(decay as usize * RATE / 1000 + 1).min(heard.sound.len())].to_vec()
    };
    // 1: closed, open, cymbal.
    add(0.0, hit(60.0, 7000.0, 0.0, 1));
    add(1.0, hit(400.0, 7000.0, 0.0, 2));
    add(2.0, hit(2000.0, 7000.0, 0.0, 3));
    // 2: two bars of eighths at 120, with an open one before each second beat.
    for eighth in 0..16u32 {
        let open = eighth % 4 == 1;
        add(5.0 + eighth as f64 * 0.25, hit(if open { 240.0 } else { 60.0 }, 7000.0, 0.0, 10 + eighth));
    }
    // 3: the open hat through `tone`, then `tune`.
    for (i, tone) in [1000.0, 3000.0, 7000.0, 12_000.0].into_iter().enumerate() {
        add(10.0 + i as f64, hit(400.0, tone, 0.0, 2));
    }
    for (i, tune) in [-12.0, 0.0, 12.0].into_iter().enumerate() {
        add(14.0 + i as f64, hit(400.0, 7000.0, tune, 2));
    }
    // 4: a hat made from `noise`, through `filter`, as in the noise node's recording: closed, then open.
    for (at, long) in [(18.0, 0.06f64), (19.0, 0.4)] {
        let noise = Try::node("noise").random(1).play(long * 2.0).sound;
        let filtered = Try::node("filter")
            .set("kind", 2.0)
            .set("cutoff", 7000.0)
            .wave(move |t| noise[((t * RATE as f64).round() as usize).min(noise.len() - 1)])
            .play(long * 2.0);
        let count = filtered.sound.len() as f32;
        add(at, filtered.sound.iter().enumerate().map(|(i, x)| x * (1.0 - i as f32 / count).powi(2)).collect());
    }
    println!("the whole file: {:+.1} dB at its highest", db(peak(&all[..RATE * 21])));

    let all = &all[..RATE * 21];
    let long = all.len() as u32 * 2;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + long).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 2).to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(long.to_le_bytes());
    for x in all {
        file.extend(((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    std::fs::write("metal-noise.wav", file).unwrap();
}

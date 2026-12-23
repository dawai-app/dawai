//! Throwaway, never merged: renders the Tone node's waves for listening. It's kept on the branch sounds/tone.
//! Copy it to crates/nodes/examples/ and run: cargo run --release -p nodes --example tone_sounds
use kit::*;
use nodes as _;
use std::sync::Arc;

const RATE: usize = 48_000;

/// So many seconds, with the ends faded over 10 ms so that nothing clicks.
fn take(all: &mut Vec<f32>, name: &str, tone: Try, seconds: f64) {
    let mut sound = tone.play(seconds * 2.0).sound;
    let long = sound.len();
    for (i, x) in sound.iter_mut().enumerate() {
        *x *= (i.min(long - 1 - i) as f32 / 480.0).min(1.0);
    }
    println!("{:5.1} s  {name}", all.len() as f64 / RATE as f64);
    all.extend(sound);
    all.extend(vec![0.0; RATE / 2]);
}

fn main() {
    let note = |key: f32| Try::node("tone").note(key, 1000.0).set("level", -9.0);
    let waves = [("sine", 0.0), ("triangle", 1.0), ("square", 2.0)];
    let mut all = vec![];
    for (name, wave) in waves {
        for (key, called) in [(33.0, "A1"), (57.0, "A3"), (93.0, "A6")] {
            take(&mut all, &format!("{name}, {called}"), note(key).set("wave", wave), 1.5);
        }
    }
    // 10 to 50 % over five seconds, then 10 to 90 % and back once in two seconds.
    let widths = |t: f64| {
        let width = if t < 5.0 { 10.0 + 8.0 * t } else { 50.0 + 40.0 * ((t - 5.0) / 2.0 * std::f64::consts::TAU).sin() };
        ((width - 50.0) / 40.0) as f32
    };
    let square = note(45.0).set("wave", 2.0).moves("width", 40.0, widths);
    take(&mut all, "square at A2: width 10 to 50 %, then from 5 s in swaying 10 to 90 %", square, 9.0);
    for (name, wave) in waves {
        // A sine at the note's own pitch, pushing harder and harder.
        let push = |t: f64| ((t / 4.0).min(1.0) * (t * 110.0 * std::f64::consts::TAU).sin()) as f32;
        let pushed = note(45.0).set("wave", wave).moves("phase", 100.0, push);
        take(&mut all, &format!("{name} pushed by phase, from 0 up to 100 %"), pushed, 4.0);
    }
    // The bell: one tone on the other's `phase`, at 3.5 times its pitch, with the push dying away in about a second.
    let shaper = note(69.0).set("wave", 0.0).set("tune", 21.69).set("level", 0.0);
    let shaper = Arc::new(shaper.play(6.0).sound);
    let push = move |t: f64| {
        let i = ((t * RATE as f64).round() as usize).min(shaper.len() - 1);
        shaper[i] * (-t * 4.0).exp() as f32
    };
    let mut sound = note(69.0).set("wave", 0.0).moves("phase", 35.0, push).play(6.0).sound;
    for (i, x) in sound.iter_mut().enumerate() {
        let t = i as f64 / RATE as f64;
        *x *= ((t / 0.002).min(1.0) * (-t * 1.8).exp() * ((3.0 - t) / 0.05).clamp(0.0, 1.0)) as f32;
    }
    println!("{:5.1} s  FM bell from two tones on A4", all.len() as f64 / RATE as f64);
    all.extend(sound);
    all.extend(vec![0.0; RATE / 2]);
    let held = note(45.0).set("wave", 0.0).then(2.0, "wave", 1.0).then(4.0, "wave", 2.0);
    take(&mut all, "a held A2: sine, triangle, square, a second each", held, 3.0);
    let long = all.len() as u32 * 2;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + long).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes()); // one side
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 2).to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(long.to_le_bytes());
    for x in &all {
        file.extend(((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    let loudest = all.iter().fold(0f32, |most, x| most.max(x.abs()));
    let step = all.windows(2).fold(0f32, |most, w| most.max((w[1] - w[0]).abs()));
    println!("loudest {loudest:.3} of full level, largest step between two samples {step:.3}");
    std::fs::create_dir_all("target/hear").unwrap();
    std::fs::write("target/hear/tone_sounds.wav", file).unwrap();
    println!("{:.1} s in target/hear/tone_sounds.wav", all.len() as f64 / RATE as f64);
}

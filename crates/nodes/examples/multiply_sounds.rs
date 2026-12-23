//! Throwaway, never merged: renders Multiply and the four settings a sound can now move (#491). It's kept on the branch
//! sounds/multiply. Copy it to crates/nodes/examples/ and run:
//! cargo run --release -p nodes --example multiply_sounds
use kit::*;
use nodes as _;
use std::sync::Arc;

const RATE: usize = 48_000;

type Both = Vec<[f32; 2]>;

fn sine(t: f64, hz: f64) -> f32 {
    (t * hz * std::f64::consts::TAU).sin() as f32
}

fn play(node: &Try, seconds: f64) -> Both {
    let heard = node.play(seconds * 2.0);
    heard.sound.iter().zip(&heard.right).map(|(l, r)| [*l, *r]).collect()
}

/// What another node made, as what comes into this one.
fn into(node: &str, sound: Both) -> Try {
    let sound = Arc::new(sound);
    Try::node(node).stereo(move |t| sound[((t * RATE as f64).round() as usize).min(sound.len() - 1)])
}

/// Adds a part, its ends faded over 10 ms, and says where it begins, how loud it got and its largest step.
fn take(all: &mut Both, name: &str, mut sound: Both) {
    let long = sound.len();
    for (i, both) in sound.iter_mut().enumerate() {
        let by = (i.min(long - 1 - i) as f32 / 480.0).min(1.0);
        *both = both.map(|x| x * by);
    }
    let loudest = sound.iter().flatten().fold(0f32, |most, x| most.max(x.abs()));
    let step = sound.windows(2).fold(0f32, |most, w| {
        most.max((w[1][0] - w[0][0]).abs()).max((w[1][1] - w[0][1]).abs())
    });
    let at = all.len() as f64 / RATE as f64;
    println!("{at:5.1} s  {name}  (loudest {loudest:.3}, largest step {step:.3})");
    all.extend(sound);
    all.extend(vec![[0.0; 2]; RATE / 2]);
}

fn main() {
    let mut all = vec![];
    for hz in [110.0, 187.0, 610.0] {
        let ring = Try::node("multiply").wave(|t| 0.5 * sine(t, 440.0)).set("amount", 0.0);
        let ring = ring.moves("amount", 100.0, move |t| sine(t, hz));
        take(&mut all, &format!("sine 440 times sine {hz}"), play(&ring, 2.0));
    }
    let dies = |t: f64| ((1.0 - t / 2.0).max(0.0) as f32).powi(3) * (t / 0.002).min(1.0) as f32;
    let bell = Try::node("multiply").wave(move |t| 0.7 * sine(t, 440.0) * dies(t)).set("amount", 0.0);
    let bell = bell.moves("amount", 100.0, move |t| sine(t, 617.0) * dies(t));
    take(&mut all, "bell: sine 440 times sine 617, both dying away", play(&bell, 2.0));
    for hz in [3.0, 60.0] {
        let noise = play(&Try::node("noise"), 2.0);
        let ring = into("multiply", noise).set("amount", 0.0);
        let ring = ring.moves("amount", 100.0, move |t| sine(t, hz));
        take(&mut all, &format!("noise times sine {hz}"), play(&ring, 2.0));
    }
    let saw = |level: f32| play(&Try::node("saw").note(45.0, 1000.0).set("level", level), 3.0);
    for hz in [5.0, 90.0] {
        let filter = into("filter", saw(-27.0)).set("cutoff", 600.0).set("resonance", 50.0);
        let filter = filter.moves("resonance", 50.0, move |t| sine(t, hz));
        take(&mut all, &format!("saw through filter at 600 Hz, resonance 0 to 100 % at {hz} Hz"), play(&filter, 3.0));
    }
    for hz in [90.0, 400.0] {
        let kick = Try::node("kick").set("tail", 1000.0);
        let kick = kick.moves("tune", 12.0, move |t| sine(t, hz));
        let mut twice = play(&kick, 1.0);
        twice.extend(play(&kick, 1.0));
        take(&mut all, &format!("kick twice, tune moved 12 st at {hz} Hz"), twice);
    }
    for hz in [2.0, 70.0] {
        let pan = into("level", saw(-9.0)).moves("pan", 100.0, move |t| sine(t, hz));
        take(&mut all, &format!("saw through level, pan side to side at {hz} Hz"), play(&pan, 3.0));
    }
    let long = all.len() as u32 * 4;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + long).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(2u16.to_le_bytes()); // two sides
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 4).to_le_bytes());
    file.extend(4u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(long.to_le_bytes());
    for x in all.iter().flatten() {
        file.extend(((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    std::fs::create_dir_all("target/hear").unwrap();
    std::fs::write("target/hear/multiply_sounds.wav", file).unwrap();
    println!("{:.1} s in target/hear/multiply_sounds.wav", all.len() as f64 / RATE as f64);
}

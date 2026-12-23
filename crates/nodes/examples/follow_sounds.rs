//! Throwaway, never merged: renders Follow (#498) and measures its starting values. It's kept on the branch
//! sounds/follow. Copy it to crates/nodes/examples/ and run:
//! cargo run --release -p nodes --example follow_sounds
use kit::*;
use nodes as _;
use std::sync::Arc;

const RATE: usize = 48_000;

type One = Vec<f32>;

/// A node's sound over some seconds. Try counts in beats, two a second.
fn play(node: &Try, seconds: f64) -> One {
    node.play(seconds * 2.0).sound
}

/// What a control node gives over some seconds.
fn control(node: &Try, seconds: f64) -> One {
    node.play(seconds * 2.0).control
}

/// The sample at a time, as what another node is given.
fn at(sound: One) -> impl Fn(f64) -> f32 + Send + Sync + 'static {
    let sound = Arc::new(sound);
    move |t| sound[((t * RATE as f64).round() as usize).min(sound.len() - 1)]
}

/// What another node made, as what comes into this one.
fn into(node: &str, sound: One) -> Try {
    Try::node(node).wave(at(sound))
}

/// Two bars of an ordinary kit at 120 bpm: the kick as it starts on each beat, a burst of noise on the 2nd and 4th, and
/// a short one between the beats.
fn drums(seconds: f64) -> One {
    let kick = play(&Try::node("kick").note(36.0, 1.0).set("tail", 300.0), 0.5);
    let noise = play(&Try::node("noise").set("level", -9.0), seconds);
    let mut all = vec![0.0; (seconds * RATE as f64) as usize];
    for (i, x) in all.iter_mut().enumerate() {
        let beat = i % (RATE / 2);
        let dies = |from: usize, ms: f32| (-(from as f32) / (ms * 48.0)).exp();
        *x = kick[beat];
        if (i / (RATE / 2)) % 2 == 1 {
            *x += noise[i] * dies(beat, 60.0);
        }
        if beat >= RATE / 4 {
            *x += 0.5 * noise[i] * dies(beat - RATE / 4, 20.0);
        }
    }
    all
}

/// A held chord of saws.
fn chord(seconds: f64) -> One {
    let saw = |key: f32| {
        play(
            &Try::node("saw").note(key, 1000.0).set("level", -18.0),
            seconds,
        )
    };
    let [a, b, c] = [45.0, 52.0, 57.0].map(saw);
    a.iter()
        .zip(&b)
        .zip(&c)
        .map(|((a, b), c)| a + b + c)
        .collect()
}

/// Adds a part, its ends faded over 10 ms, and says where it begins, how loud it got and its largest step.
fn take(all: &mut One, name: &str, mut sound: One) {
    let long = sound.len();
    for (i, x) in sound.iter_mut().enumerate() {
        *x *= (i.min(long - 1 - i) as f32 / 480.0).min(1.0);
    }
    let loudest = sound.iter().fold(0f32, |most, x| most.max(x.abs()));
    let step = sound
        .windows(2)
        .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()));
    let at = all.len() as f64 / RATE as f64;
    println!("{at:5.1} s  {name}  (loudest {loudest:.3}, largest step {step:.3})");
    all.extend(sound);
    all.extend(vec![0.0; RATE / 2]);
}

/// A WAV with the same on both sides.
fn write(name: &str, all: &[f32]) {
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
    for x in all {
        let x = ((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes();
        file.extend(x);
        file.extend(x);
    }
    std::fs::create_dir_all("target/hear").unwrap();
    std::fs::write(format!("target/hear/{name}.wav"), file).unwrap();
    println!(
        "{:.1} s in target/hear/{name}.wav",
        all.len() as f64 / RATE as f64
    );
}

/// How high and low it gets after the first beat, and how far it falls between one kick and the next.
fn measure(name: &str, follow: &[f32]) {
    let rest = &follow[RATE / 2..];
    let high = rest.iter().fold(0f32, |m, x| m.max(*x));
    let low = rest.iter().fold(1f32, |m, x| m.min(*x));
    let mean = rest.iter().sum::<f32>() / rest.len() as f32;
    let beats = rest.chunks_exact(RATE / 2).map(|beat| {
        let high = beat.iter().fold(0f32, |m, x| m.max(*x));
        high - beat.iter().fold(1f32, |m, x| m.min(*x))
    });
    let swing = beats.fold(1f32, f32::min);
    println!(
        "  {name}: from {low:.3} to {high:.3}, mean {mean:.3}, moves at least {swing:.3} in every beat"
    );
}

fn main() {
    let seconds = 4.0;
    let kit = drums(seconds);
    let peak = kit.iter().fold(0f32, |m, x| m.max(x.abs()));
    println!("the drums' peak is {peak:.3}");
    let follow = |trigger: &One, gain: f32| {
        let node = Try::node("follow")
            .set("gain", gain)
            .trigger_wave(at(trigger.clone()));
        control(&node, seconds)
    };
    let mut all = vec![];
    for gain in [0.0, 6.0, 12.0] {
        measure(&format!("drums, gain {gain}"), &follow(&kit, gain));
    }
    let kick_only = play(&Try::node("kick").note(36.0, 1.0), 2.0);
    let loud = kick_only.iter().fold(0f32, |m, x| m.max(x.abs()));
    let high = follow(&kick_only, 0.0)[..(2 * RATE)]
        .iter()
        .fold(0f32, |m, x| m.max(*x));
    println!(
        "  one kick at its starting values peaks at {loud:.3}, and Follow gets up to {high:.3} at gain 0\n"
    );

    take(&mut all, "the drums by themselves", kit.clone());
    let filter = into("filter", chord(seconds)).set("cutoff", 300.0);
    let filter = filter.moves("cutoff", 48.0, at(follow(&kit, 0.0)));
    take(
        &mut all,
        "saw chord through a filter at 300 Hz, opened 48 st by the drums, gain 0",
        play(&filter, seconds),
    );

    let mut bass = vec![];
    for key in [33.0, 36.0, 40.0, 33.0, 45.0, 43.0, 40.0, 36.0] {
        let note = play(&Try::node("saw").note(key, 1000.0), 0.5);
        let dies = |i: usize| (-(i as f32) / (48.0 * 150.0)).exp() * (i as f32 / 96.0).min(1.0);
        bass.extend(note.iter().enumerate().map(|(i, x)| x * dies(i)));
    }
    measure("the bass line, gain 12", &follow(&bass, 12.0));
    let own = into("filter", bass.clone())
        .set("cutoff", 150.0)
        .set("resonance", 40.0);
    let own = own.moves("cutoff", 48.0, at(follow(&bass, 12.0)));
    take(
        &mut all,
        "bass line that opens its own filter, gain 12",
        play(&own, seconds),
    );

    let noise = play(&Try::node("noise"), seconds);
    let shaped = into("level", noise).set("level", -60.0);
    let shaped = shaped.moves("level", 60.0, at(follow(&kit, 6.0)));
    take(
        &mut all,
        "noise whose level the drums move, gain 6",
        play(&shaped, seconds),
    );
    write("follow_sounds", &all);
}

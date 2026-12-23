//! Throwaway, never merged: renders Random (#499) and measures its starting values. It's kept on the branch
//! sounds/random. Copy it to crates/nodes/examples/ and run:
//! cargo run --release -p nodes --example random_sounds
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

/// The place of a choice of `when`.
const PACE: f32 = 1.0;
const HIT: f32 = 3.0;

fn main() {
    // Tests run Random with `every` at 0.315 beats, so its real start, 1 beat, is set wherever it isn't chosen.
    let random = || Try::node("random").set("every", 1.0);

    // As it starts: a value on every beat. The middle of each of 64 beats.
    let steps = control(&random(), 32.0);
    let beats = || steps.chunks_exact(RATE / 2);
    let values: Vec<f32> = beats().map(|beat| beat[RATE / 4]).collect();
    let flat = beats().all(|beat| beat[96..].iter().all(|x| *x == beat[96]));
    let changes: Vec<f32> = values.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    let high = values.iter().fold(-1f32, |m, x| m.max(*x));
    let low = values.iter().fold(1f32, |m, x| m.min(*x));
    let mean = changes.iter().sum::<f32>() / changes.len() as f32;
    let small = changes.iter().filter(|c| **c < 0.1).count();
    let shown: Vec<String> = values[..16].iter().map(|x| format!("{x:.2}")).collect();
    println!(
        "as it starts, over {} beats: from {low:.3} to {high:.3}",
        values.len()
    );
    println!("  each value holds still through its beat: {flat}");
    println!(
        "  the mean change from one to the next is {mean:.3}; {small} of {} are under 0.1",
        changes.len()
    );
    println!("  the first 16: {}", shown.join(" "));

    let seconds = 4.0;
    let mut all = vec![];
    let cutoff = |trigger: Try| {
        let filter = into("filter", chord(seconds))
            .set("cutoff", 1000.0)
            .set("resonance", 60.0);
        play(
            &filter.moves("cutoff", 24.0, at(control(&trigger, seconds))),
            seconds,
        )
    };
    take(
        &mut all,
        "saw chord, filter resonance 60 %, cutoff moved 24 st, every 0.25 beats",
        cutoff(random().set("every", 0.25)),
    );
    take(
        &mut all,
        "the same, slide 80 ms",
        cutoff(random().set("every", 0.25).set("slide", 80.0)),
    );
    take(
        &mut all,
        "every 4 beats, slide 2,000 ms",
        cutoff(random().set("every", 4.0).set("slide", 2000.0)),
    );

    // The level is moved by 120 dB, so under 0 it's as good as gone. Eight seconds of it, from the first of its runs of
    // random numbers that drops out in them about as often as it does in the long run.
    let long = 8.0;
    let dropping = || {
        let node = random()
            .set("when", PACE)
            .set("pace", 4.0)
            .set("uneven", 100.0);
        node.set("value", 70.0).set("slide", 2.0)
    };
    let under =
        |all: &[f32]| 100.0 * all.iter().filter(|x| **x < 0.0).count() as f32 / all.len() as f32;
    let seed = (0..32).find(|&n| under(&control(&dropping().random(n), long)) > 10.0);
    let seed = seed.expect("some run of them drops out");
    let dropouts = control(&dropping().random(seed), long);
    let often = under(&control(&dropping(), 600.0));
    println!(
        "dropouts: under 0 for {often:.0} % of 10 minutes, {:.0} % of the recorded 8 s (run {seed})",
        under(&dropouts)
    );
    let out = into("level", chord(long))
        .set("level", 0.0)
        .moves("level", 120.0, at(dropouts));
    take(
        &mut all,
        "irregular dropouts: pace 4 Hz, uneven 100 %, value 70 %, slide 2 ms",
        play(&out, long),
    );

    let lfo = control(&Try::node("lfo").set("cycle", 4.0), seconds);
    let held = random()
        .set("every", 0.5)
        .set("random", 0.0)
        .moves("value", 100.0, at(lfo));
    let saw = Try::node("saw").note(45.0, 1000.0).set("level", -12.0);
    let saw = saw.moves("tune", 12.0, at(control(&held, seconds)));
    take(
        &mut all,
        "a saw whose tune takes an LFO's shape in eighths (random 0 %)",
        play(&saw, seconds),
    );

    let kit = drums(seconds);
    let hits = random().set("when", HIT).trigger_wave(at(kit.clone()));
    let taken = control(&hits, seconds);
    // A slide of 0.1 ms is a few samples long, so changes that near are one value.
    let moved = taken
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0] != w[1])
        .map(|(i, _)| i);
    let mut last = 0;
    let new = moved
        .filter(|&i| std::mem::replace(&mut last, i) + 10 < i)
        .count();
    println!("on the drums' hits at its starting threshold: {new} new values in 8 beats");
    let filtered = cutoff(hits);
    let both = filtered
        .iter()
        .zip(&kit)
        .map(|(a, b)| 0.6 * a + 0.6 * b)
        .collect();
    take(
        &mut all,
        "the first one again, on the hits of the drums",
        both,
    );
    write("random_sounds", &all);
}

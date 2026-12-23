//! Makes delay.wav, the recording of the delay node: `cargo run --release -p nodes --example delay_recording`. Never
//! merged. All of it is turned down by 18 dB, so that the howl near its end is heard as it is and not cut off by the file.
use ebur128::{EbuR128, Mode};
use kit::*;
use nodes as _;
use std::f64::consts::TAU;
use std::time::Instant;

const RATE: f64 = 48_000.0;

fn hiss(t: f64) -> f32 {
    let x = (t * RATE).round() as u32;
    let x = (x ^ (x >> 7)).wrapping_mul(0x9E37_79B9);
    let x = (x ^ (x >> 15)).wrapping_mul(0x85EB_CA6B);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// 10 ms of noise.
fn pluck(t: f64) -> f32 {
    if t < 0.01 { hiss(t) * 0.5 } else { 0.0 }
}

/// Without anything too high to play.
fn saw(t: f64) -> f32 {
    let most = (20_000.0 / 110.0) as u32;
    let sum: f64 = (1..=most)
        .map(|n| (t * 110.0 * n as f64 * TAU).sin() / n as f64)
        .sum();
    (sum * 0.2) as f32
}

fn drum(t: f64) -> f32 {
    ((t * 60.0 * TAU + 5.0 * (1.0 - (-t * 50.0).exp())).sin() * (-t * 22.0).exp() * 0.7) as f32
        + if t < 0.02 {
            hiss(t) * 0.2 * (1.0 - t as f32 / 0.02)
        } else {
            0.0
        }
}

fn turn(hz: f64) -> impl Fn(f64) -> f32 + Send + Sync + Clone + 'static {
    move |t| (t * hz * TAU).sin() as f32
}

fn out_of_tune(delay: &Try, key: f64) -> i32 {
    let heard = delay
        .wave(|t| if t == 0.0 { 1.0 } else { 0.0 })
        .alone()
        .play(1.0)
        .sound;
    let found = |cents: i32| {
        let hz = 440.0 * ((key - 69.0 + cents as f64 / 100.0) / 12.0).exp2();
        let (mut a, mut b) = (0.0, 0.0);
        for (i, x) in heard.iter().enumerate() {
            let (s, c) = (i as f64 * hz / RATE * TAU).sin_cos();
            (a, b) = (a + *x as f64 * s, b + *x as f64 * c);
        }
        a * a + b * b
    };
    (-300..=30)
        .max_by(|a, b| found(*a).total_cmp(&found(*b)))
        .unwrap()
}

fn cost() {
    const V: usize = 8;
    let mut line = Line::<V>::new(24_000);
    for i in 0..30_000 {
        line.push(Stereo::both(Wide::all(hiss(i as f64 / RATE))));
    }
    let time = |read: &dyn Fn(&Line<V>, Wide<V>) -> Stereo<V>| {
        (0..9)
            .map(|_| {
                let from = Instant::now();
                for i in 0..100_000 {
                    std::hint::black_box(read(&line, Wide::all(100.0 + (i % 999) as f32 * 0.37)));
                }
                from.elapsed().as_nanos() as f64 / 1e5
            })
            .fold(f64::MAX, f64::min)
    };
    println!(
        "reading for eight voices: finely {:.1} ns, between {:.1} ns",
        time(&|l, n| l.finely(n)),
        time(&|l, n| l.between(n))
    );
}

fn main() {
    let node = Try::node("delay");
    let mut all: Vec<f32> = vec![];
    let mut add = |what: &str, sound: Vec<f32>| {
        let most = sound.iter().fold(0f32, |a, x| a.max(x.abs()));
        let mut meter = EbuR128::new(1, RATE as u32, Mode::I).unwrap();
        meter.add_frames_f32(&sound).unwrap();
        println!(
            "{:5.1} s  {what}: {:.1} dB at its loudest, {:.1} LUFS",
            all.len() as f64 / RATE,
            20.0 * most.log10(),
            meter.loudness_global().unwrap()
        );
        // Its last 20 ms fade, so that no part ends in a click.
        let long = sound.len();
        all.extend(
            sound
                .iter()
                .enumerate()
                .map(|(i, x)| x * ((long - i) as f32 / 960.0).min(1.0)),
        );
        all.extend(vec![0.0; RATE as usize / 2]);
    };
    let hear = |delay: &Try, seconds: f64| delay.alone().play(seconds * 2.0).sound;

    let string = node.set("follow", true).set("tone", 6_000.0).wave(pluck);
    let tune = [33.0, 45.0, 52.0, 57.0, 64.0, 69.0, 76.0, 81.0];
    for feedback in [99.0, -99.0] {
        let notes = tune.map(|key| hear(&string.set("feedback", feedback).note(key, 8.0), 0.9));
        add(
            &format!("a plucked string, feedback {feedback}"),
            notes.concat(),
        );
    }
    let high = string.set("tone", 20_000.0).set("feedback", 99.0);
    let notes: Vec<_> = (84..96)
        .map(|key| hear(&high.note(key as f32, 8.0), 0.4))
        .collect();
    add(
        "the twelve notes from C6 up, tone at the top",
        notes.concat(),
    );

    let flanger = node
        .set("feedback", 70.0)
        .set("time", 2.8284)
        .moves("time", 2.8284, turn(0.25))
        .wave(saw);
    let both = hear(&flanger, 8.0).into_iter().enumerate();
    add(
        "a flanger",
        both.map(|(i, x)| (x + saw(i as f64 / RATE)) * 0.7)
            .collect(),
    );
    let wobble = node
        .set("feedback", 0.0)
        .set("time", 20.0)
        .moves("time", 1.02, turn(6.0))
        .wave(saw);
    add("tape wobble", hear(&wobble, 4.0));
    let echo = node
        .set("time", 300.0)
        .set("feedback", 60.0)
        .set("tone", 3_000.0)
        .wave(drum);
    add("one short sound", hear(&echo, 3.0));
    let rough = node
        .set("time", 3.0)
        .set("feedback", 0.0)
        .moves("time", 1.15, turn(110.0))
        .wave(saw);
    add(
        "a saw, its time moved by a tone at 110 Hz",
        hear(&rough, 3.0),
    );

    let howl = node
        .set("time", 200.0)
        .set("tone", 3_000.0)
        .set("feedback", 115.0)
        .then(12.0, "feedback", 60.0);
    let howl = howl.wave(|t| if t < 6.0 { drum(t) } else { drum(t % 1.0) });
    let sound = hear(&howl, 14.0);
    for second in 0..14 {
        let part = &sound[second * 48_000..(second + 1) * 48_000];
        println!(
            "  howl, second {second}: {:.1} dB",
            20.0 * part.iter().fold(0f32, |a, x| a.max(x.abs())).log10()
        );
    }
    add("a howl, and back", sound);

    let near = node
        .set("follow", true)
        .set("feedback", 99.9)
        .set("time", 1.0);
    for key in 88..=98 {
        // At 1 ms it rings at 1,000 Hz for C4.
        let rings = 69.0 + 12.0 * (1_000.0f64 / 440.0).log2() + key as f64 - 60.0;
        print!(
            "key {key}: {} ",
            out_of_tune(&near.note(key as f32, 8.0), rings)
        );
    }
    println!("hundredths of a semitone off, at 1 ms");
    cost();

    let long = all.len() as u32 * 2;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + long).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1u16, 1].map(u16::to_le_bytes).concat());
    file.extend(
        [RATE as u32, RATE as u32 * 2]
            .map(u32::to_le_bytes)
            .concat(),
    );
    file.extend([2u16, 16].map(u16::to_le_bytes).concat());
    file.extend(b"data");
    file.extend(long.to_le_bytes());
    let down = 10f32.powf(-18.0 / 20.0);
    let most = all.iter().fold(0f32, |a, x| a.max(x.abs())) * down;
    println!("the file's loudest: {:.1} dB", 20.0 * most.log10());
    for x in &all {
        file.extend(
            ((x * down).clamp(-1.0, 1.0) * 32767.0)
                .round()
                .to_le_bytes_i16(),
        );
    }
    std::fs::write("delay.wav", file).unwrap();
}

trait AsI16 {
    fn to_le_bytes_i16(self) -> [u8; 2];
}

impl AsI16 for f32 {
    fn to_le_bytes_i16(self) -> [u8; 2] {
        (self as i16).to_le_bytes()
    }
}

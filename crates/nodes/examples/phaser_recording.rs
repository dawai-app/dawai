//! Makes phaser.wav, to listen to, and prints how loud Phaser is: `cargo run --release -p nodes --example
//! phaser_recording`. Never merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;

type Both = Vec<[f32; 2]>;

fn both(heard: &Heard) -> Both {
    heard.sound.iter().zip(&heard.right).map(|(l, r)| [*l, *r]).collect()
}

fn through(sound: &Both) -> Try {
    let sound = sound.clone();
    Try::node("phaser").alone().stereo(move |t| sound[((t * RATE as f64).round() as usize).min(sound.len() - 1)])
}

fn db(x: f32) -> f32 {
    20.0 * x.log10()
}

fn peak(x: &[[f32; 2]]) -> f32 {
    x.iter().flatten().fold(0f32, |a, x| a.max(x.abs()))
}

fn rms(x: &[[f32; 2]]) -> f32 {
    (x.iter().map(|x| x[0] * x[0]).sum::<f32>() / x.len() as f32).sqrt()
}

fn sweep(t: f64) -> f32 {
    (t * 0.5 * TAU as f64).sin() as f32
}

fn main() {
    // A held chord: C, E, G and B, each a saw.
    let mut chord: Both = vec![[0.0; 2]; RATE * 4];
    for key in [48.0, 52.0, 55.0, 59.0] {
        let one = both(&Try::node("saw").note(key, 8.0).play(8.0));
        for (sum, x) in chord.iter_mut().zip(one) {
            sum[0] += x[0] * 0.3;
            sum[1] += x[1] * 0.3;
        }
    }
    let mut all = chord.clone();
    for (dips, feedback) in [(2.0, 0.0), (6.0, 0.0), (2.0, 60.0), (2.0, -60.0)] {
        let phaser = through(&chord).set("dips", dips).set("feedback", feedback);
        let out = both(&phaser.moves("centre", 24.0, sweep).play(8.0));
        println!("chord, dips {dips}, feedback {feedback}: peak {:.1} dB, rms {:+.1} dB against dry", db(peak(&out)), db(rms(&out) / rms(&chord)));
        all.extend(out);
    }
    println!("chord as it came: peak {:.1} dB. The whole file: {:.1} dB", db(peak(&chord)), db(peak(&all)));

    let noise: Both = (0..RATE * 4)
        .map(|i| {
            let x = kit::engine::mix(i as u32, 1) as f32 / u32::MAX as f32 * 2.0 - 1.0;
            [x * 0.25; 2]
        })
        .collect();
    for (name, came) in [("noise", &noise), ("saw chord", &chord)] {
        for dips in [2.0, 6.0] {
            for feedback in [0.0, 90.0, -90.0] {
                let still = through(came).set("dips", dips).set("feedback", feedback);
                for (how, phaser) in [("still", still.clone()), ("sweeping", still.moves("centre", 24.0, sweep))] {
                    let out = both(&phaser.play(8.0));
                    println!("{name}, dips {dips}, feedback {feedback}, {how}: peak {:+.1} dB, rms {:+.1} dB, against what came in", db(peak(&out) / peak(came)), db(rms(&out) / rms(came)));
                }
            }
        }
    }
    // The worst a single steady tone can do, over many pitches.
    for dips in [1.0, 2.0, 6.0] {
        for feedback in [0.0, 90.0, -90.0] {
            let mut worst = (0.0, 0.0);
            let mut hz = 20.0f64;
            while hz < 20_000.0 {
                let phaser = Try::node("phaser").alone().set("dips", dips).set("feedback", feedback);
                let out = phaser.wave(move |t| (t * hz * TAU as f64).sin() as f32 * 0.25).play(2.0);
                let top = out.sound[RATE / 2..].iter().fold(0f32, |a, x| a.max(x.abs())) / 0.25;
                if top > worst.0 {
                    worst = (top, hz);
                }
                hz *= 1.02;
            }
            println!("tone, dips {dips}, feedback {feedback}: at worst {:+.1} dB, at {:.0} Hz", db(worst.0), worst.1);
        }
    }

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
        file.extend(((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    std::fs::write("phaser.wav", file).unwrap();
}

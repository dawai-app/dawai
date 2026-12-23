//! Makes noise.wav, the recording of the noise node: `cargo run --release -p nodes --example noise_recording`. Never
//! merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;

fn main() {
    let mut all: Vec<[f32; 2]> = vec![[0.0; 2]; RATE * 24];
    let play = |kind: f32, seconds: f64, random: u32| {
        let heard = Try::node("noise")
            .set("kind", kind)
            .random(random)
            .play(seconds * 2.0);
        let both: Vec<[f32; 2]> = heard
            .sound
            .iter()
            .zip(&heard.right)
            .map(|(l, r)| [*l, *r])
            .collect();
        both
    };
    // Adds it from this second on, rising over 2 ms and then as `shape` says at each second of it.
    let mut add = |at: f64, sound: Vec<[f32; 2]>, shape: &dyn Fn(f64) -> f64| {
        let from = (at * RATE as f64).round() as usize;
        for (i, both) in sound.iter().enumerate() {
            let t = i as f64 / RATE as f64;
            let by = ((t / 0.002).min(1.0) * shape(t)) as f32;
            all[from + i][0] += both[0] * by;
            all[from + i][1] += both[1] * by;
        }
    };
    let steady = |long: f64| move |t: f64| ((long - t) / 0.02).clamp(0.0, 1.0);
    for (at, kind) in [(0.0, 0.0), (4.0, 1.0), (8.0, 2.0)] {
        add(at, play(kind, 3.5, 0), &steady(3.5));
    }
    // Hats and a clap: noise through the `filter` node, and shaped as a Notes box's envelope would.
    let filtered = |sound: Vec<[f32; 2]>, kind: f32, cutoff: f32, resonance: f32| {
        let beats = sound.len() as f64 / RATE as f64 * 2.0;
        let heard = Try::node("filter")
            .set("kind", kind)
            .set("cutoff", cutoff)
            .set("resonance", resonance)
            .stereo(move |t| sound[((t * RATE as f64).round() as usize).min(sound.len() - 1)])
            .play(beats);
        let both: Vec<[f32; 2]> = heard
            .sound
            .iter()
            .zip(&heard.right)
            .map(|(l, r)| [*l, *r])
            .collect();
        both
    };
    const HIGH: f32 = 2.0;
    const BAND: f32 = 1.0;
    let dies = |long: f64| {
        move |t: f64| {
            let gone = (t / long).min(1.0);
            (1.0 - gone) * (1.0 - gone)
        }
    };
    // Three quick slaps 10 ms apart, then the last one rings.
    let clap = |t: f64| {
        if t < 0.03 {
            let gone = (t % 0.01) / 0.01;
            (1.0 - gone) * (1.0 - gone)
        } else {
            let gone = ((t - 0.03) / 0.18).min(1.0);
            (1.0 - gone) * (1.0 - gone)
        }
    };
    let closed = |n: u32| filtered(play(0.0, 0.06, n), HIGH, 7000.0, 10.0);
    let open = |n: u32| filtered(play(0.0, 0.4, n), HIGH, 7000.0, 10.0);
    let slap = |n: u32| filtered(play(0.0, 0.25, n), BAND, 1200.0, 30.0);
    add(12.0, closed(1), &dies(0.05));
    add(12.5, closed(2), &dies(0.05));
    add(13.0, open(3), &dies(0.35));
    add(13.75, open(4), &dies(0.35));
    add(14.5, slap(5), &clap);
    add(15.25, slap(6), &clap);
    // A beat: closed hats on the eighths, an open one before each bar ends, claps on two and four. Then the same with
    // crackle behind it, as dust behind a track.
    add(18.0, play(2.0, 4.0, 7), &steady(4.0));
    for bar in [16.0, 18.0] {
        for eighth in 0..8 {
            let at = bar + eighth as f64 * 0.25;
            let n = (bar as u32) * 10 + eighth;
            if eighth == 7 {
                add(at, open(n), &dies(0.22));
            } else {
                add(at, closed(n), &dies(0.05));
            }
            if eighth % 4 == 2 {
                add(at, slap(n + 100), &clap);
            }
        }
    }

    // The way the node's help says to make a hit: level off, and the `envelope` node lifting it by 48 dB, through the
    // cable's own maths.
    let lift = Try::node("envelope")
        .set("attack", 1.0)
        .set("decay", 80.0)
        .set("sustain", 0.0)
        .note(60.0, 1.0)
        .play(1.0)
        .control;
    let hit = Try::node("noise")
        .set("level", -60.0)
        .moves("level", 48.0, move |t| {
            lift[((t * RATE as f64).round() as usize).min(lift.len() - 1)]
        })
        .play(1.0);
    let top = hit.sound.iter().fold(0f32, |a, x| a.max(x.abs()));
    let last = hit.sound.iter().rposition(|x| *x != 0.0).unwrap_or(0);
    println!(
        "envelope hit: peak {:.1} dB, silent after {:.0} ms",
        20.0 * top.log10(),
        (last + 1) as f64 * 1000.0 / RATE as f64
    );
    for at in [22.5, 23.0, 23.5] {
        let both = hit.sound.iter().zip(&hit.right).map(|(l, r)| [*l, *r]).collect();
        add(at, both, &|_| 1.0);
    }

    let loudest = all.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
    println!("loudest {:.1} dB", 20.0 * loudest.log10());
    for (name, from, to) in [("white", 0, 3), ("pink", 4, 7), ("crackle", 8, 11), ("hats and claps by themselves", 12, 16), ("beat", 16, 20)] {
        let part = &all[from * RATE..to * RATE];
        let rms = (part.iter().map(|x| x[0] * x[0]).sum::<f32>() / part.len() as f32).sqrt();
        let peak = part.iter().flatten().fold(0f32, |a, x| a.max(x.abs()));
        println!(
            "{name}: rms {:.1} dB, peak {:.1} dB",
            20.0 * rms.log10(),
            20.0 * peak.log10()
        );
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
    std::fs::write("noise.wav", file).unwrap();
}

//! Makes kick-drum-subby.wav, low kicks with long tails: `cargo run --release -p nodes --example kick_subby`. Never
//! merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;

fn main() {
    let mut all = vec![0f32; RATE * 23];
    let hits = [
        (0.0, 1500.0, 12.0),
        (2.5, 1500.0, 24.0),
        (5.0, 3000.0, 12.0),
        (9.0, 3000.0, 24.0),
        (13.0, 4000.0, 12.0),
        (18.0, 4000.0, 24.0),
    ];
    for (at, tail, punch) in hits {
        let kick = Try::node("kick")
            .set("tune", 38.0)
            .set("tail", tail)
            .set("punch", punch);
        let sound = kick.play(9.0).sound;
        let from = (at * RATE as f64) as usize;
        for (into, x) in all[from..].iter_mut().zip(&sound) {
            *into += x;
        }
        // Over two whole cycles from there, as the level of a tone's peaks.
        let db = |seconds: f64| {
            let from = (seconds * RATE as f64) as usize;
            let part = &sound[from..from + (2.0 * RATE as f64 / 38.0).round() as usize];
            let square = part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32;
            if square == 0.0 {
                "silent".to_string()
            } else {
                format!("{:.0} dB", 10.0 * (2.0 * square).log10())
            }
        };
        println!(
            "at {at} s: tail {tail} ms, punch {punch}: at the start {}, after 0.5 s {}, 1 s {}, 2 s {}",
            db(0.0),
            db(0.5),
            db(1.0),
            db(2.0)
        );
    }
    // A kick on every beat at 126 beats a minute with a tail of 3 s, two bars of it: all ringing together, as Poly, or
    // each hit fading the last one out over 5 ms, as Mono.
    let beat = (RATE as f64 * 60.0 / 126.0).round() as usize;
    for tune in [38.0, 44.0] {
        let hit = Try::node("kick")
            .set("tune", tune)
            .set("tail", 3000.0)
            .play(6.0)
            .sound;
        for mono in [false, true] {
            let mut bars = vec![0f32; beat * 8];
            for n in 0..8 {
                for (i, x) in hit.iter().enumerate() {
                    let Some(into) = bars.get_mut(n * beat + i) else {
                        break;
                    };
                    let by = if mono && n < 7 && i >= beat {
                        (1.0 - (i - beat) as f32 / (RATE as f32 * 0.005)).max(0.0)
                    } else {
                        1.0
                    };
                    *into += x * by;
                }
            }
            let db = |part: &[f32]| 20.0 * part.iter().fold(0f32, |a, x| a.max(x.abs())).log10();
            println!(
                "tune {tune}, {}: loudest in the first bar {:.1} dB, in the second {:.1} dB",
                if mono { "Mono" } else { "Poly" },
                db(&bars[..beat * 4]),
                db(&bars[beat * 4..])
            );
        }
    }

    let long = all.len() as u32 * 2;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + long).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend(1u16.to_le_bytes());
    file.extend(1u16.to_le_bytes()); // one side: the kick is the same on both
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 2).to_le_bytes());
    file.extend(2u16.to_le_bytes());
    file.extend(16u16.to_le_bytes());
    file.extend(b"data");
    file.extend(long.to_le_bytes());
    for x in &all {
        file.extend(((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    std::fs::write("kick-drum-subby.wav", file).unwrap();
}

//! Makes kick-drum.wav, the recording of the kick: `cargo run --release -p nodes --example kick_recording`. Never merged.
use kit::*;
use nodes as _;

const RATE: usize = 48_000;

type Set = &'static [(&'static str, f32)];

fn main() {
    const PLAIN: Set = &[];
    const DEEP: Set = &[("tune", 40.0), ("punch", 24.0), ("tail", 1200.0)];
    const DRY: Set = &[("tune", 55.0), ("punch", 36.0), ("tail", 150.0)];
    const TOM: Set = &[("tune", 110.0), ("punch", 7.0), ("tail", 600.0)];
    const LOW_TOM: Set = &[("tune", 80.0), ("punch", 7.0), ("tail", 700.0)];
    const RIM: Set = &[("tune", 900.0), ("punch", 12.0), ("tail", 30.0)];
    let mut hits: Vec<(f64, &str, Set)> = vec![];
    for at in [0.0, 1.0, 2.0] {
        hits.push((at, "plain", PLAIN));
    }
    // Two bars at 120 beats a minute: one on every beat, and a few between.
    for beat in [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 6.75, 7.5] {
        hits.push((3.5 + beat * 0.5, "beat", PLAIN));
    }
    hits.extend([
        (8.0, "deep", DEEP),
        (10.0, "short dry", DRY),
        (10.6, "short dry", DRY),
        (11.5, "tom", TOM),
        (12.2, "low tom", LOW_TOM),
        (13.5, "rim", RIM),
        (14.0, "rim", RIM),
    ]);

    let mut all = vec![0f32; RATE * 15];
    let mut said = "";
    for (n, (at, name, set)) in hits.iter().enumerate() {
        let mut kick = Try::node("kick");
        for (id, x) in set.iter() {
            kick = kick.set(id, *x);
        }
        let heard = kick.play(9.0);
        let from = (at * RATE as f64).round() as usize;
        // Each hit rings on under the next, as separate voices in a Notes box do. `until` is only for what is printed.
        let until = hits
            .get(n + 1)
            .map_or(all.len(), |next| (next.0 * RATE as f64).round() as usize);
        for (into, x) in all[from..].iter_mut().zip(&heard.sound) {
            *into += x;
        }
        if said != *name {
            said = name;
            let sound = &heard.sound;
            let end = sound.iter().rposition(|x| *x != 0.0).unwrap() + 1;
            let peak = sound.iter().fold(0f32, |a, x| a.max(x.abs()));
            let db = |a: usize, b: usize| {
                let part = &sound[a..b.min(sound.len())];
                let rms = (part.iter().map(|x| x * x).sum::<f32>() / part.len() as f32).sqrt();
                10.0 * (2.0 * rms * rms).max(1e-12).log10()
            };
            let pitch = |a: f64, b: f64| {
                let (a, b) = ((a * end as f64) as usize, (b * end as f64) as usize);
                let ups: Vec<f64> = (a.max(1)..b)
                    .filter(|i| sound[i - 1] < 0.0 && sound[*i] >= 0.0)
                    .map(|i| i as f64 - f64::from(sound[i] / (sound[i] - sound[i - 1])))
                    .collect();
                match (ups.first(), ups.last()) {
                    (Some(f), Some(l)) if l > f => (ups.len() - 1) as f64 * RATE as f64 / (l - f),
                    _ => 0.0,
                }
            };
            let cut = until - from;
            println!(
                "{name}: at {at} s, {set:?}: peak {:.1} dB, silent after {:.1} ms, level in the first/middle/last third {:.0}/{:.0}/{:.0} dB, pitch in the second half {:.1} Hz, next hit after {:.0} ms",
                20.0 * peak.log10(),
                end as f64 * 1000.0 / RATE as f64,
                db(0, end / 3),
                db(end / 3, end * 2 / 3),
                db(end * 2 / 3, end),
                pitch(0.5, 0.85),
                cut as f64 * 1000.0 / RATE as f64,
            );
        }
    }
    let loudest = all.iter().fold(0f32, |a, x| a.max(x.abs()));
    let step = all.windows(2).fold(0f32, |a, w| a.max((w[1] - w[0]).abs()));
    println!(
        "all: {:.1} dB at its loudest, biggest step from one sample to the next {step:.3}",
        20.0 * loudest.log10()
    );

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
    std::fs::write("kick-drum.wav", file).unwrap();
}

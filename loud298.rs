//! How loud Room and Drive come out against what goes in. Copy to crates/nodes/examples/loud298.rs (never committed), then
//! cargo run --release -p nodes --example loud298 -- /work/try/first-song.wav
use ebur128::{EbuR128, Mode};
use kit::*;
use nodes as _;
use std::f64::consts::TAU;
use std::sync::Arc;

const RATE: f64 = 48_000.0;
const SECONDS: f64 = 8.0;

fn measured(left: &[f32], right: &[f32]) -> (f64, f64) {
    let mut meter = EbuR128::new(2, RATE as u32, Mode::I | Mode::TRUE_PEAK).unwrap();
    let both: Vec<f32> = left.iter().zip(right).flat_map(|(l, r)| [*l, *r]).collect();
    meter.add_frames_f32(&both).unwrap();
    let peak = [0, 1].map(|side| meter.true_peak(side).unwrap());
    (meter.loudness_global().unwrap(), 20.0 * peak[0].max(peak[1]).log10())
}

fn main() {
    let file = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let data = file.windows(4).position(|w| w == b"data").unwrap() + 8;
    let float = file[20] == 3;
    let bytes = file[34] as usize / 8;
    let number = |b: &[u8]| match (float, bytes) {
        (true, 4) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        (false, 2) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32_768.0,
        (false, 3) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
        other => panic!("{other:?}"),
    };
    let song: Vec<[f32; 2]> = file[data..]
        .chunks_exact(bytes * 2)
        .map(|both| [number(both), number(&both[bytes..])])
        .collect();
    // From 8 seconds in, where everything plays.
    let song = Arc::new(song[(8.0 * RATE) as usize..].to_vec());
    type Wave = Arc<dyn Fn(f64) -> [f32; 2] + Send + Sync>;
    let inputs: [(&str, Wave); 4] = [
        ("first song", Arc::new(move |t| song[((t * RATE).round() as usize).min(song.len() - 1)])),
        ("bass, saw at -6", Arc::new(|t| [((1..80).map(|n| (t * 55.0 * n as f64 * TAU).sin() / n as f64).sum::<f64>() * 0.3) as f32; 2])),
        ("chord, sines at -12", Arc::new(|t| [([220.0, 277.2, 329.6].iter().map(|hz| (t * hz * TAU).sin()).sum::<f64>() * 0.083) as f32; 2])),
        ("drum at -1", Arc::new(|t| { let t = t % 0.5; [((t * 55.0 * TAU + 6.0 * (1.0 - (-t * 40.0).exp())).sin() * (-t * 9.0).exp() * 0.9) as f32; 2] })),
    ];
    let room = Try::node("room");
    let drive = Try::node("drive");
    let mut ways = vec![("room".to_string(), room.clone())];
    for mix in [50.0, 100.0] {
        ways.push((format!("room, mix {mix}"), room.set("mix", mix)));
    }
    ways.push(("drive".into(), drive.clone()));
    for (shape, name) in ["Soft", "Hard", "Fold", "Crush"].iter().enumerate() {
        for amount in [0.0, 12.0, 36.0] {
            ways.push((format!("drive {name}, {amount} dB"), drive.set("shape", shape as f32).set("amount", amount)));
        }
    }
    println!("| | {} |", inputs.each_ref().map(|i| i.0).join(" | "));
    println!("|---|{}", "---|".repeat(inputs.len()));
    let came = inputs.each_ref().map(|(_, wave)| {
        let sound: Vec<_> = (0..(SECONDS * RATE) as usize).map(|i| wave(i as f64 / RATE)).collect();
        let [left, right] = [0, 1].map(|side| sound.iter().map(|x| x[side]).collect::<Vec<_>>());
        measured(&left, &right)
    });
    println!("| goes in | {} |", came.map(|(loud, peak)| format!("{loud:.1} LUFS, peak {peak:.1}")).join(" | "));
    for (name, node) in ways {
        let mut row = vec![];
        for ((_, wave), came) in inputs.iter().zip(&came) {
            let wave = wave.clone();
            let heard = node.stereo(move |t| wave(t)).alone().play(SECONDS * 2.0);
            let (loud, peak) = measured(&heard.sound, &heard.right);
            row.push(format!("{:+.1} LU, peak {:+.1}", loud - came.0, peak - came.1));
        }
        println!("| {name} | {} |", row.join(" | "));
    }
}

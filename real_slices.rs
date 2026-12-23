// Paste at the end of crates/translator/tests/heard.rs, run with
// REAL=/work/try/first-song.wav FROM=8 cargo test -p translator --test heard real -- --nocapture, and take it out again. Never to be merged.
#[test]
fn real() {
    let bytes = std::fs::read(std::env::var("REAL").unwrap()).unwrap();
    let at = bytes.windows(4).position(|x| x == b"data").unwrap() + 8;
    let fmt = bytes.windows(4).position(|x| x == b"fmt ").unwrap() + 8;
    let rate = u32::from_le_bytes(bytes[fmt + 4..fmt + 8].try_into().unwrap());
    let bits = u16::from_le_bytes(bytes[fmt + 14..fmt + 16].try_into().unwrap()) as usize;
    let one = |b: &[u8]| match b.len() {
        2 => i16::from_le_bytes(b.try_into().unwrap()) as f32 / 32768.0,
        3 => i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2147483648.0,
        _ => f32::from_le_bytes(b.try_into().unwrap()),
    };
    let wide = bits / 8;
    let all: Vec<[f32; 2]> = bytes[at..].chunks_exact(wide * 2).map(|f| [one(&f[..wide]), one(&f[wide..])]).collect();
    let from: f64 = std::env::var("FROM").unwrap().parse().unwrap(); // in seconds
    let from = (from * rate as f64) as usize;
    let sound = all[from..from + 2 * rate as usize].to_vec();
    let loudest = sound.iter().flatten().fold(0f32, |m, x| m.max(x.abs()));
    for (play, attack) in [("Poly", 1.0), ("Mono", 1.0), ("Poly", 0.1)] {
        let mut chops = Chops::of(rate, sound.clone());
        chops.desk.set(chops.kit, "set.until", "The end");
        chops.desk.set(chops.kit, "set.play", play);
        chops.desk.set(chops.kit, "set.attack", attack);
        let [quieter, louder] = chops.strays();
        println!("{play}, attack {attack}: {quieter:.2} dB quieter, {louder:.2} dB louder");
    }
    let mut worst = 0f32;
    for i in 0..8 {
        let mut chops = Chops::of(rate, sound.clone());
        chops.desk.set(chops.kit, "set.until", "The end");
        chops.desk.notes(chops.clip, &[(0.0, 4.0, 60 + i, 127)]);
        let heard = chops.desk.hear(0.0, BEAT);
        // The step at the end, past the recording's own steps.
        for n in BEAT / 2 - 2..BEAT / 2 + 60 {
            worst = worst.max((heard[n + 1][0] - heard[n][0]).abs());
        }
    }
    println!("largest step where a slice ends, played alone: {:.1} % of the loudest sample", worst / loudest * 100.0);
}

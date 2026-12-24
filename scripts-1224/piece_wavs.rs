// Scratch, never to be merged: into how many pieces a wave file falls.
fn main() {
    for path in std::env::args().skip(1) {
        let f = std::fs::read(&path).unwrap();
        let at = |i: usize| u16::from_le_bytes([f[i], f[i + 1]]);
        let data = f.windows(4).position(|w| w == b"data").unwrap() + 8;
        let (sides, rate, bits) = (at(22) as usize, u32::from_le_bytes([f[24], f[25], f[26], f[27]]), at(34) as usize);
        let is_float = f[20] == 3 || (at(20) == 0xFFFE && f[44] == 3);
        let one = |b: &[u8]| match (bits, is_float) {
            (32, true) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            (24, _) => i32::from_le_bytes([0, b[0], b[1], b[2]]) as f32 / 2f32.powi(31),
            (16, _) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            _ => panic!("{bits} bits"),
        };
        let wide = bits / 8;
        let sound: Vec<[f32; 2]> = f[data..].chunks_exact(wide * sides).map(|b| [one(b), one(&b[(sides - 1) * wide..])]).collect();
        let mut meter = measure::PieceMeter::new(rate).unwrap();
        let began = std::time::Instant::now();
        meter.add(&sound);
        let took = began.elapsed();
        println!("{path} {rate} Hz {bits} bits, {:.2} s: {:?}, in {took:?}", sound.len() as f64 / rate as f64, meter.finish());
    }
}

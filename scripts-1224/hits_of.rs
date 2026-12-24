//! Prints each hit of a WAV file: seconds and strength.
fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let (mut at, mut fmt, mut data) = (12, 0, 0..0);
    while at + 8 <= b.len() {
        let size = u32_at(at + 4) as usize;
        if &b[at..at + 4] == b"fmt " { fmt = at + 8; }
        if &b[at..at + 4] == b"data" { data = at + 8..(at + 8 + size).min(b.len()); }
        at += 8 + size + size % 2;
    }
    let (sides, rate, bits) = (u16_at(fmt + 2) as usize, u32_at(fmt + 4), u16_at(fmt + 14) as usize);
    let is_float = u16_at(fmt) == 3 || (u16_at(fmt) == 0xfffe && u16_at(fmt + 24) == 3);
    let one = |i: usize| match (bits, is_float) {
        (32, true) => f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]),
        (24, false) => (i32::from_le_bytes([0, b[i], b[i + 1], b[i + 2]]) >> 8) as f32 / 8_388_608.0,
        (16, false) => i16::from_le_bytes([b[i], b[i + 1]]) as f32 / 32_768.0,
        other => panic!("{other:?}"),
    };
    let step = bits / 8 * sides;
    let sound: Vec<[f32; 2]> = (data.start..data.end - step + 1).step_by(step)
        .map(|i| [one(i), one(i + (sides - 1) * bits / 8)]).collect();
    eprintln!("{rate} Hz, {:.1} s", sound.len() as f64 / rate as f64);
    for hit in measure::hits(rate, &sound, measure::CLEAR).unwrap() {
        println!("{:.4} {:.1}", hit.frame as f64 / rate as f64, hit.strength);
    }
}

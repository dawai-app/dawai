// The table for #395's pull request, from first-song.wav. Never committed.
use measure::*;
fn main() {
    let bytes = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let sample = |c: &[u8], o: usize| (i32::from_le_bytes([0, c[o], c[o + 1], c[o + 2]]) >> 8) as f32 / 8_388_608.0;
    let song: Vec<[f32; 2]> = bytes[44..].chunks_exact(6).map(|c| [sample(c, 0), sample(c, 3)]).collect();
    let beat = 48_000.0 * 60.0 / 126.0;
    let at = |b: f64| (b * beat).round() as usize;
    // How far a frame is from the nearest sixteenth, in ms, and which one that is.
    let off = |frame: usize| {
        let place = frame as f64 / beat * 4.0;
        ((place - place.round()) / 4.0 * beat / 48.0, place.round() as i64)
    };
    let all = hits(48_000, &song, CLEAR).unwrap();
    for (from, to) in [(0.0, 8.0), (8.0, 24.0), (24.0, 40.0), (40.0, 56.0)] {
        let here = all.iter().map(|h| off(h.frame)).filter(|(_, n)| (*n as f64) >= from * 4.0 && (*n as f64) < to * 4.0);
        let mut ms: Vec<f64> = here.clone().map(|x| x.0).collect();
        let mut places: Vec<i64> = here.map(|x| x.1).collect();
        places.dedup();
        ms.sort_by(f64::total_cmp);
        println!("beats {from} to {to}: {} hits at {} different sixteenths, ms off {:.1} / {:.1} / {:.1}", ms.len(), places.len(), ms[0], ms[ms.len() / 2], ms[ms.len() - 1]);
    }
    let (mut least, mut extra) = (usize::MAX, 0);
    for k in 0..24 {
        let from = at(8.0) + k * 10;
        let found = hits(48_000, &song[from..at(64.0)], CLEAR).unwrap();
        let good = found.iter().filter(|h| off(h.frame + from).0.abs() < 5.0).count();
        least = least.min(good);
        extra += found.len() - good;
        for h in found.iter().filter(|h| off(h.frame + from).0.abs() >= 5.0) {
            print!("{:.2}@{:.0} ", (h.frame + from) as f64 / beat, h.strength);
        }
    }
    println!();
    println!("beats 8 to 64 from 24 starts: at least {least} of 224 within 5 ms, {extra} extra in all");
}

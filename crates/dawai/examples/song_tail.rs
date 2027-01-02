//! Throwaway, for #2404: First song from its start to past its end. `time` says how much processor time that took, and `sound`
//! writes it as `tail compare` reads it.
use dawai::{FIRST, Moves, OpenSong, first_song};
use song::Song;
use std::io::Write;

unsafe extern "C" {
    /// The processor time this process has used, in millionths of a second.
    safe fn clock() -> std::ffi::c_long;
}

const RATE: usize = 48_000;
/// 64 bars at 126 beats a minute are 122 s, and then what rings.
const SECONDS: usize = 135;

fn open() -> OpenSong {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, FIRST).unwrap();
    let mut open = OpenSong::new(song, Moves::Steps);
    open.play().unwrap();
    open
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("sound") {
        let (mut open, mut out) = (open(), std::io::stdout().lock());
        for _ in 0..SECONDS {
            let mut all = vec![];
            let heard = |piece: &[[f32; 2]]| all.extend_from_slice(piece.as_flattened());
            open.go_on(RATE, heard).unwrap();
            let name = "First song";
            out.write_all(&(name.len() as u32).to_le_bytes()).unwrap();
            out.write_all(name.as_bytes()).unwrap();
            out.write_all(&(all.len() as u32).to_le_bytes()).unwrap();
            let bytes: Vec<u8> = all.iter().flat_map(|x| x.to_le_bytes()).collect();
            out.write_all(&bytes).unwrap();
        }
        return;
    }
    let (mut open, mut loudest) = (open(), 0f32);
    let mut each = vec![];
    for _ in 0..SECONDS {
        let began = clock();
        let heard = |piece: &[[f32; 2]]| {
            loudest = piece
                .as_flattened()
                .iter()
                .fold(loudest, |most, x| most.max(x.abs()));
        };
        open.go_on(RATE, heard).unwrap();
        each.push((clock() - began) as f64);
    }
    assert!(loudest > 0.01, "nothing played");
    println!(
        "First song, its 120 s of music\t{}",
        each[..120].iter().sum::<f64>() / 120.0
    );
    println!(
        "First song, 10 s after its end\t{}",
        each[125..].iter().sum::<f64>() / 10.0
    );
}

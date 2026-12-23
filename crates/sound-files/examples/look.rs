//! Says what's in sound files, and how long each takes to read:
//! `cargo run --release -p sound-files --example look -- <files>`
//! With `--raw <where>` first, it also writes the sound of the last one there: left and right, as 32-bit floats.
use sound_files::{SoundFile, Unreadable};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::Instant;

fn main() {
    let mut files: Vec<String> = std::env::args().skip(1).collect();
    let raw = (files.first().is_some_and(|first| first == "--raw"))
        .then(|| files.drain(..2).nth(1).expect("where to"));
    for file in files {
        match look(Path::new(&file)) {
            Ok((said, sound)) => {
                println!("{file}: {said}");
                if let Some(raw) = &raw {
                    let bytes: Vec<u8> = sound
                        .iter()
                        .flatten()
                        .flat_map(|value| value.to_le_bytes())
                        .collect();
                    std::fs::write(raw, bytes).expect("written");
                }
            }
            Err(why) => println!("{file}: {why}"),
        }
    }
}

type Sound = Box<[[f32; 2]]>;

fn look(path: &Path) -> Result<(String, Sound), Unreadable> {
    let start = Instant::now();
    let file = SoundFile::open(path)?;
    let opened = start.elapsed();
    let SoundFile {
        kind,
        rate,
        frames,
        channels,
        loops,
        ..
    } = file;
    let sound = file.read(|_| ControlFlow::Continue(()))?;
    let took = start.elapsed();
    let peak = sound
        .iter()
        .flatten()
        .fold(0f32, |peak, value| peak.max(value.abs()));
    let said = format!(
        "{kind}, {frames} frames at {rate}, {channels} channels, loop {loops:?}, peak {peak:.3}. \
         Opened in {opened:.1?}, read in {took:.1?}"
    );
    Ok((said, sound))
}

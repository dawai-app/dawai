//! Thrown away: #183's one real use. Never merged. It fails on purpose, so that what it saw is in the log.
use dawai::{Moves, OpenSong, RATE, first_song};
use song::Song;
use sound_files::{Format, NewWav};
use std::process::Command;

#[test]
fn our_first_song_in_16_bit_opened_by_python() {
    let mut song = Song::new(translator::nodes());
    first_song(&mut song, "First song").unwrap();
    let open = OpenSong::new(song, Moves::Steps);
    let to = std::env::temp_dir().join(format!("sixteen-{}.wav", std::process::id()));
    let mut wav = NewWav::create_as(Format::Int16, &to, RATE).unwrap();
    let mut frames = 0;
    let take = |piece: &[[f32; 2]]| {
        frames += piece.len();
        wav.add(piece).unwrap();
    };
    open.to_render().run(take).unwrap();
    let over = wav.finish().unwrap();
    let python = "import sys, wave, array\nw = wave.open(sys.argv[1])\nd = array.array('h', w.readframes(w.getnframes()))\nprint('frames', w.getnframes(), 'channels', w.getnchannels(), 'rate', w.getframerate(), 'bytes a sample', w.getsampwidth(), 'seconds', round(w.getnframes() / w.getframerate(), 2), 'loudest', max(map(abs, d)), 'frames where the sides differ', sum(d[i] != d[i + 1] for i in range(0, len(d), 2)))";
    let out = Command::new("python3")
        .args(["-I", "-c", python])
        .arg(&to)
        .output()
        .unwrap();
    std::fs::remove_file(&to).unwrap();
    panic!(
        "SEEN: dawai wrote {frames} frames, {over} over. Python says: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

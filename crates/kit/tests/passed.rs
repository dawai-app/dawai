//! Counting back in beats, whatever the tempo does.
use kit::{Ago, BLOCK, Io, Line, Passed, SampleRate, Stereo, Wide};
use std::f64::consts::TAU;

const RATE: f64 = 48_000.0;

fn each(bpm: f64) -> f64 {
    bpm / 60.0 / RATE
}

/// Blocks at a tempo of their own, as the engine gives them.
struct Song {
    passed: Passed<1>,
    /// The beats gone by at every sample so far, added up the long way.
    beats: Vec<f64>,
    gone: f64,
}

impl Song {
    fn new(beats: f32) -> Song {
        Song {
            passed: Passed::new(SampleRate(RATE as f32), beats),
            beats: vec![],
            gone: 0.0,
        }
    }

    fn block(&mut self, bpm: f64) {
        let mut io = Io::quiet();
        io.song.each = each(bpm);
        self.passed.next(&io);
        for i in 0..BLOCK {
            self.beats.push(self.gone + each(bpm) * i as f64);
        }
        self.gone += each(bpm) * BLOCK as f64;
    }

    /// How many samples before sample `i` of the last block it was this many beats ago.
    fn ago(&mut self, beats: f32, i: usize) -> f64 {
        as_one(&self.passed.ago(Wide([beats]), i))
    }

    /// The same, looked up in all there has been.
    fn long_way(&self, beats: f32, i: usize) -> f64 {
        let now = self.beats.len() - BLOCK + i;
        let then = self.beats[now] - f64::from(beats);
        let after = self.beats.partition_point(|beat| *beat <= then);
        let (from, to) = (self.beats[after - 1], self.beats[after]);
        now as f64 - ((after - 1) as f64 + (then - from) / (to - from))
    }
}

fn as_one(ago: &Ago<1>) -> f64 {
    ago.whole[0] as f64 + f64::from(ago.part.0[0])
}

#[test]
fn it_finds_the_beat_whatever_the_tempo_did() {
    let mut song = Song::new(4.0);
    let mut most = 0f64;
    // Steady, gliding, stepping to both ends, and another tempo in every block.
    for b in 0..6_000 {
        let bpm = match b {
            0..2_000 => 120.0,
            2_000..3_500 => 120.0 - (b - 2_000) as f64 * 0.02,
            3_500..4_000 => 400.0,
            4_000..4_500 => 20.0,
            _ => 60.0 + (b * 37 % 100) as f64,
        };
        song.block(bpm);
        if b > 2_000 && b % 7 == 0 {
            for (beats, i) in [(0.01, 0), (0.75, 13), (1.0, 31), (2.5, 5), (0.75, 30)] {
                let off = song.ago(beats, i) - song.long_way(beats, i);
                most = most.max(off.abs());
            }
        }
    }
    assert!(most < 1e-3, "{most} samples out");
}

#[test]
fn it_goes_on_at_the_last_tempo_while_the_song_stands_still() {
    let mut song = Song::new(4.0);
    for _ in 0..3_000 {
        song.block(90.0);
    }
    for _ in 0..3_000 {
        // Neither of these moves, and it may stand anywhere.
        let mut io = Io::quiet();
        io.song.beat = [100.0];
        song.passed.next(&io);
    }
    assert!((song.ago(1.0, 7) - RATE * 60.0 / 90.0).abs() < 1e-3);
}

#[test]
fn before_the_song_has_played_it_goes_by_the_tempo_there_or_120() {
    for (pace, bpm) in [(0.0, 120.0), (each(75.0), 75.0)] {
        let mut song = Song::new(4.0);
        let mut io = Io::quiet();
        io.pace = pace;
        song.passed.next(&io);
        assert!((song.ago(0.5, 3) - RATE * 30.0 / bpm).abs() < 1e-3);
    }
}

#[test]
fn a_jump_changes_nothing() {
    let mut song = Song::new(4.0);
    for b in 0..2_000 {
        let mut io = Io::quiet();
        io.song.each = each(120.0);
        io.song.beat = [if b < 1_000 { 50.0 } else { 3.0 }];
        io.jumped = b == 1_000;
        song.passed.next(&io);
        assert!((song.ago(0.75, 11) - 18_000.0).abs() < 1e-3);
    }
}

#[test]
fn it_never_reads_what_is_not_there() {
    let mut song = Song::new(1.0);
    let longest = song.passed.longest();
    assert_eq!(longest, 144_000);
    let mut line = Line::<1>::new(longest);
    // Long enough to go round, at the slowest tempo there is.
    for b in 0..2 * longest / BLOCK {
        song.block(20.0);
        for _ in 0..BLOCK {
            line.push(Stereo::both(Wide([1.0])));
        }
        if b % 97 == 0 {
            for beats in [-1.0, 0.0, 1.0, 1e9, f32::NAN, f32::INFINITY] {
                let heard = line.back(&song.passed.ago(Wide([beats]), 31)).left.0[0];
                assert!(
                    heard == 0.0 || (heard - 1.0).abs() < 1e-6,
                    "{beats}: {heard}"
                );
            }
        }
    }
    assert!((song.ago(1.0, 0) - longest as f64).abs() < 1e-3);
}

/// Four beats at 20 a minute, 12 seconds, with the tempo on its way there. One f32 for the distance would give -53 dB here.
/// `cargo test -p kit --test passed longest -- --nocapture` shows the figures.
#[test]
fn the_longest_echo_is_as_smooth_as_a_short_one() {
    for (hz, most) in [(1_000.0, -80.0), (5_000.0, -44.0)] {
        for (beats, from, to) in [(0.25, 130.0, 110.0), (4.0, 22.0, 20.0)] {
            let mut song = Song::new(4.0);
            let mut line = Line::<1>::new(song.passed.longest());
            let long = (f64::from(beats) / each(20.0f64.max(to)) / BLOCK as f64) as usize + 200;
            // How long a stretch is listened to.
            let heard = 1_500;
            let (mut wrong, mut count) = (0.0, 0);
            for b in 0..long + heard {
                let bpm = from + (to - from) * b as f64 / (long + heard) as f64;
                song.block(bpm);
                for i in 0..BLOCK {
                    let n = (b * BLOCK + i) as f64;
                    line.push(Stereo::both(Wide([(n / RATE * hz * TAU).sin() as f32])));
                    if b < long {
                        continue;
                    }
                    let ago = song.passed.ago(Wide([beats]), i);
                    let came = line.back(&ago).left.0[0];
                    let right = ((n - song.long_way(beats, i)) / RATE * hz * TAU).sin();
                    wrong += (f64::from(came) - right).powi(2);
                    count += 1;
                }
            }
            let db = 10.0 * (wrong / count as f64 / 0.5).log10();
            println!("{beats} beats, {hz} Hz: {db:.1} dB");
            assert!(db < most, "{beats} beats at {hz} Hz: {db:.1} dB");
        }
    }
}

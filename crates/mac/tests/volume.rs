//! Volume: up slowly whatever is asked for, down at once, and nothing above the song's own level.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use std::time::Duration;
use time::*;

const RATE: u32 = 48_000;
/// It may rise by so much in a second, in dB.
const LIMIT: f64 = 30.0;
/// 5 ms.
const FALLS: usize = 240;
const OFF: f32 = f32::NEG_INFINITY;
const USUAL: f32 = -24.0;

struct Playing {
    device: Pretend,
    song: Song,
    counts: Arc<Counts>,
}

fn out(db: f32) -> Out {
    Out {
        db,
        rises: Duration::ZERO,
        eases: Duration::ZERO,
        muted: false,
    }
}

/// A song that has played for a tenth of a second.
fn play(out: Out, fault: f32) -> Playing {
    let device = Pretend::with(1, RATE);
    let counts = Arc::new(Counts::default());
    let make = move |rate| Ready::new(song(fault), rate);
    let start = Start::at(Ticks(960));
    let mut song = Song::new(device.clone(), make, start, out, counts.clone());
    song.look();
    device.ask(4_800, 2);
    Playing {
        device,
        song,
        counts,
    }
}

impl Playing {
    /// What the song is multiplied by, sample by sample. Its right side is steady, so that shows it alone.
    fn volume(&self, samples: usize) -> Vec<f64> {
        let sound = self.device.ask(samples, 2);
        sound.chunks(2).map(|x| f64::from(x[1] / RIGHT)).collect()
    }
}

fn db(volume: f64) -> f64 {
    20.0 * volume.log10()
}

/// No step in it, and nowhere faster than the limit. Out of off it gets up to -60 dB in 5 ms, which nobody hears.
#[track_caller]
fn rises_slowly(volume: &[f64]) {
    for (i, two) in volume.windows(2).enumerate() {
        assert!(
            two[1] - two[0] < 0.000_1,
            "a step at {i}: {} to {}",
            two[0],
            two[1]
        );
    }
    let every = RATE as usize / 100;
    for (i, part) in volume.windows(every + 1).enumerate() {
        let (from, to) = (part[0].max(0.001), part[every].max(0.001));
        let by = db(to) - db(from);
        assert!(by < LIMIT / 100.0 * 1.01, "{by} dB in 10 ms, at {i}");
    }
}

#[test]
fn from_off_to_full_there_is_no_step_and_it_takes_two_seconds() {
    for asked in [128, 512, 4_800] {
        let it = play(out(OFF), 0.0);
        assert!(it.volume(1_000).iter().all(|x| *x == 0.0));
        it.song.hands.turn(0.0);
        let mut volume = vec![0.0];
        while volume.len() < 110_000 {
            volume.extend(it.volume(asked));
        }
        rises_slowly(&volume);
        let there = volume.iter().position(|x| *x == 1.0).expect("it's full");
        assert!((95_000..98_000).contains(&there), "{there}");
        assert!(volume[there..].iter().all(|x| *x == 1.0));
        // Evenly in dB: half of them after half of the time.
        assert!((db(volume[there / 2]) + 30.0).abs() < 0.5);
    }
}

#[test]
fn from_where_it_begins_to_full_takes_under_a_second() {
    let it = play(out(USUAL), 0.0);
    assert!((db(it.volume(1)[0]) - f64::from(USUAL)).abs() < 0.001);
    it.song.hands.turn(0.0);
    let volume = it.volume(48_000);
    rises_slowly(&volume);
    let there = volume.iter().position(|x| *x == 1.0).expect("it's full");
    assert!((38_000..39_000).contains(&there), "{there}");
}

/// A hand that shakes, a second window, or a program gone wrong: nobody gets past the limit by asking often.
#[test]
fn no_row_of_requests_makes_it_rise_faster() {
    let rows: [&[f32]; 4] = [
        &[0.0],
        &[0.0, -1.0, 0.0, -0.5],
        &[-20.0, 0.0, f32::INFINITY, 40.0],
        &[OFF, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    ];
    for row in rows {
        let it = play(out(USUAL), 0.0);
        let mut volume = it.volume(1);
        for to in row.iter().cycle().take(600) {
            it.song.hands.turn(*to);
            volume.extend(it.volume(100));
        }
        rises_slowly(&volume);
        assert!(volume.iter().all(|x| *x <= 1.0));
    }
}

#[test]
fn down_it_is_there_in_5_ms_without_a_click() {
    for (from, to) in [(0.0, OFF), (0.0, USUAL), (USUAL, OFF), (USUAL, -30.0)] {
        let it = play(out(from), 0.0);
        let before = it.volume(1)[0];
        it.song.hands.turn(to);
        let volume = it.volume(1_000);
        let there = 10_f64.powf(f64::from(to) / 20.0);
        assert!(
            volume[FALLS..]
                .iter()
                .all(|x| (x - there).abs() < 0.000_001)
        );
        let most = (before - there) / FALLS as f64 * 1.02;
        let steps = [before].into_iter().chain(volume).collect::<Vec<_>>();
        let steps = steps.windows(2).map(|x| x[0] - x[1]);
        assert!(steps.fold(0.0, f64::max) < most, "{from} to {to}");
    }
}

#[test]
fn nothing_is_above_full_and_nonsense_is_silent() {
    let it = play(out(0.0), 0.0);
    for to in [0.1, 24.0, f32::INFINITY] {
        it.song.hands.turn(to);
        assert_eq!(it.song.hands.volume(), 0.0);
        assert!(it.volume(1_000).iter().all(|x| *x == 1.0));
    }
    for to in [f32::NAN, -60.1, f32::MIN] {
        it.song.hands.turn(to);
        assert_eq!(it.song.hands.volume(), OFF);
        assert!(it.volume(1_000)[FALLS..].iter().all(|x| *x == 0.0));
    }
}

/// Another device, another rate, another player and the song let go: it's at the same place after each as before it.
#[test]
fn it_goes_on_from_where_it_is_whatever_happens_to_the_device_or_the_player() {
    for what in ["device", "rate", "player", "let go"] {
        let mut it = play(out(USUAL), 0.0);
        it.song.hands.turn(0.0);
        // A quarter of a second: 7.5 of the 24 dB.
        let before = db(*it.volume(12_000).last().unwrap());
        assert!((before + 16.5).abs() < 0.1, "{before}");
        let rate = if what == "rate" { 96_000 } else { RATE };
        let start = Start::at(Ticks(960));
        match what {
            "device" | "rate" => {
                it.device.switch(2, rate);
                it.song.look();
                it.song.look();
            }
            "player" => it.song.play_from(start, RATE, true).unwrap(),
            _ => {
                it.song.hands.let_go();
                it.device.ask(480, 2);
                it.song.play_from(start, RATE, true).unwrap();
            }
        }
        // The old player and a new device fade for 5 ms. Then it's as far as the time since says, and no further.
        let samples = rate as usize / 50;
        let after = db(*it.volume(samples).last().unwrap());
        assert!(after > before && after < before + 1.0, "{what}: {after}");
    }
}

#[test]
fn a_node_thats_60_db_too_loud_is_held_to_full_before_its_turned_down() {
    let it = play(out(USUAL), TOO_LOUD);
    let most = 10_f32.powf(USUAL / 20.0);
    let heard = it.device.ask(5_000, 2);
    assert!(heard.iter().all(|x| x.abs() <= most));
    it.song.hands.turn(0.0);
    let heard = it.device.ask(60_000, 2);
    assert!(heard.iter().all(|x| x.abs() <= 1.0));
    assert_eq!(heard.last().map(|x| x.abs()), Some(1.0));
}

#[test]
fn muted_gives_exact_silence_wherever_it_is_and_counts_what_would_be_heard() {
    let it = play(
        Out {
            muted: true,
            ..out(USUAL)
        },
        0.0,
    );
    let would = |it: &Playing| it.counts.numbers().would;
    assert!((would(&it) - 0.25 * 10_f32.powf(USUAL / 20.0)).abs() < 0.000_1);
    for to in [0.0, OFF, -6.0, 0.0] {
        it.song.hands.turn(to);
        let sound = it.device.ask(48_000, 2);
        assert!(sound.iter().all(|x| x.to_bits() == 0));
    }
    assert_eq!(would(&it), 0.25);
    assert_eq!(it.counts.numbers().out, 0.0);
}

/// Put up while nothing plays, it's there at the next Play.
#[test]
fn it_follows_while_nothing_plays() {
    let mut it = play(out(USUAL), 0.0);
    it.song.hands.let_go();
    it.device.ask(480, 2);
    it.song.hands.turn(0.0);
    assert!(it.device.ask(48_000, 2).iter().all(|x| *x == 0.0));
    let start = Start::at(Ticks(960));
    it.song.play_from(start, RATE, true).unwrap();
    assert!(it.volume(1_000)[FALLS..].iter().all(|x| *x == 1.0));
}

/// The first second that's heard on a device is quieter. While Volume is off nobody hears one, so it's still to come.
#[test]
fn the_first_second_on_a_device_isnt_used_up_while_its_off() {
    let eases = Duration::from_secs(1);
    let it = play(Out { eases, ..out(OFF) }, 0.0);
    it.device.ask(96_000, 2);
    it.song.hands.turn(0.0);
    // After a second the volume alone would be at -30 dB, and after half of one at -45. It begins 20 below that.
    let volume = it.volume(48_000);
    let half = db(volume[24_000]);
    assert!((half + 45.0 + 10.0).abs() < 1.0, "{half}");
}

#[test]
fn nothing_is_reserved_on_the_audio_thread() {
    let it = play(out(USUAL), 0.0);
    for to in [0.0, OFF, -12.0] {
        it.song.hands.turn(to);
        it.device.ask(10_000, 2);
    }
    assert_eq!(it.counts.numbers().memory, Some(0));
}

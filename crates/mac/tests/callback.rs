//! What a device is given, and what's counted.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use std::time::Duration;
use time::*;

/// A song that's playing on a pretend device from beat 1 on.
struct Playing {
    device: Pretend,
    counts: Arc<Counts>,
    /// Kept, because it's what holds the device open.
    keeper: Keeper<Pretend, Make>,
}

fn play(out: Out, rate: u32, fault: f32) -> Playing {
    let device = Pretend::with(1, rate);
    let counts = Arc::new(Counts::default());
    let make: Make = Box::new(move |rate| Ready::new(song(fault), rate));
    let start = Start::at(Ticks(960));
    let mut keeper = Keeper::new(device.clone(), make, start, out, counts.clone());
    keeper.look();
    Playing {
        device,
        counts,
        keeper,
    }
}

/// Devices ask for any number, and not always for the same one.
const ODD: [usize; 9] = [1, 100, 129, 31, 512, 513, 2_000, 1_024, 7];

#[test]
fn muted_plays_the_song_and_gives_silence() {
    let it = play(Out::Muted, 48_000, 0.0);
    for channels in [1, 2, 5] {
        for samples in ODD {
            let sound = it.device.ask(samples, channels);
            assert!(sound.iter().all(|x| x.to_bits() == 0));
        }
    }
    let numbers = it.counts.numbers();
    assert_eq!(numbers.song, 0.25);
    assert_eq!(numbers.out, 0.0);
    assert_eq!(numbers.callbacks, 27);
}

#[test]
fn aloud_gives_exactly_the_song_however_much_is_asked_for() {
    let mut song = vec![];
    let ready = make(44_100).unwrap();
    render(ready, Start::at(Ticks(960)), 5_000, |piece| {
        song.extend_from_slice(piece)
    })
    .unwrap();
    for channels in [2, 3, 8] {
        let it = play(Out::Aloud, 44_100, 0.0);
        let mut heard = vec![];
        for samples in ODD {
            let sound = it.device.ask(samples, channels);
            for x in sound.chunks(channels) {
                heard.push([x[0], x[1]]);
                assert!(x[2..].iter().all(|x| *x == 0.0));
            }
        }
        assert!(heard[..] == song[..heard.len()]);
        assert_eq!(it.counts.numbers().out, 0.25);
    }
    let it = play(Out::Aloud, 44_100, 0.0);
    let heard = it.device.ask(5_000, 1);
    let both: Vec<_> = song.iter().map(|[l, r]| (l + r) / 2.0).collect();
    assert!(heard == both);
}

#[test]
fn a_silent_song_is_told_apart_from_a_muted_one() {
    let device = Pretend::with(1, 48_000);
    let counts = Arc::new(Counts::default());
    let silent = |rate| {
        let mut plan = song(0.0);
        plan.tracks[0].nodes[0].on = false;
        Ready::new(plan, rate)
    };
    let start = Start::at(Ticks(0));
    let mut keeper = Keeper::new(device.clone(), silent, start, Out::Muted, counts.clone());
    keeper.look();
    device.ask(4_800, 2);
    assert_eq!(counts.numbers().song, 0.0);
}

#[test]
fn it_counts_what_it_was_asked_for() {
    let it = play(Out::Muted, 96_000, 0.0);
    for _ in 0..1_500 {
        it.device.ask(128, 2);
    }
    let numbers = it.counts.numbers();
    assert_eq!((numbers.callbacks, numbers.samples), (1_500, 128));
    let off = numbers.played.abs_diff(Duration::from_secs(2));
    assert!(off < Duration::from_micros(2), "{:?}", numbers.played);
    let longest = numbers.longest.unwrap();
    assert_eq!(longest.allowed.as_micros(), 1_333);
    assert!(longest.took > Duration::ZERO);
}

#[test]
fn a_device_that_went_on_without_us_is_a_dropout() {
    let it = play(Out::Muted, 48_000, 0.0);
    let dropouts = || it.counts.numbers().dropouts;
    // Its clock may start anywhere, and isn't quite a whole number.
    it.device.skip(1e9);
    for samples in ODD {
        it.device.ask(samples, 2);
        it.device.skip(0.01);
    }
    assert_eq!(dropouts(), 0);
    it.device.skip(128.0);
    it.device.ask(128, 2);
    assert_eq!(dropouts(), 1);
    it.device.ask(128, 2);
    assert_eq!(dropouts(), 1);
    it.device.skip(-64.0);
    it.device.ask(128, 2);
    assert_eq!(dropouts(), 2);
}

#[test]
fn overloads_are_only_known_from_a_device_that_tells() {
    let it = play(Out::Muted, 48_000, 0.0);
    assert_eq!(it.counts.numbers().overloads, None);
    it.counts.tells_of_overloads(true);
    assert_eq!(it.counts.numbers().overloads, Some(0));
    it.counts.overload();
    assert_eq!(it.counts.numbers().overloads, Some(1));
}

#[test]
fn a_callback_reserves_no_memory_and_would_be_caught() {
    for out in [Out::Muted, Out::Aloud] {
        let it = play(out, 48_000, 0.0);
        for samples in ODD {
            it.device.ask(samples, 2);
        }
        assert_eq!(it.counts.numbers().memory, Some(0));
    }
    let it = play(Out::Muted, 48_000, RESERVES);
    it.device.ask(320, 2);
    // Once and back again, for each block.
    assert_eq!(it.counts.numbers().memory, Some(20));
}

#[test]
fn a_node_that_fails_is_reported() {
    let mut it = play(Out::Muted, 48_000, STOPS);
    assert_eq!(it.keeper.failed(), []);
    it.device.ask(128, 2);
    it.keeper.look();
    let failed = Failed {
        node: NodeId(1),
        why: Why::Stopped,
    };
    assert_eq!(it.keeper.failed(), [failed]);
    assert_eq!(it.keeper.failed(), []);
}

#[test]
fn a_moment_of_sound_in_a_long_callback_is_measured() {
    // For 10 ticks it's as loud as can be, and then it starts from nothing again.
    let start = Start::at(Ticks(1_024 * 960 - 10));
    let device = Pretend::with(1, 48_000);
    let counts = Arc::new(Counts::default());
    let mut keeper = Keeper::new(device.clone(), make, start, Out::Aloud, counts.clone());
    keeper.look();
    let sound = device.ask(2_000, 2);
    assert_eq!(
        sound[2 * 600..]
            .iter()
            .fold(0.0, |a: f32, x| a.max(x.abs())),
        0.25
    );
    assert!(counts.numbers().song > 0.99 && counts.numbers().out > 0.99);
}

#[test]
fn a_node_that_fails_in_the_last_callback_is_reported_too() {
    let mut it = play(Out::Muted, 48_000, STOPS);
    it.device.world().asks_as_it_stops = true;
    it.device.world().device = None;
    it.keeper.look();
    assert_eq!(it.keeper.failed().len(), 1);
}

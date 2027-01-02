//! What a device is given, and what's counted.
mod common;
use common::*;
use engine::*;
use speakers::*;
use std::sync::Arc;
use std::time::Duration;
use time::*;

/// A song that's playing on a pretend device from beat 1 on.
struct Playing {
    device: Pretend,
    counts: Arc<Counts>,
    /// Kept, because it's what holds the device open.
    keeper: Song,
}

fn play(out: Out, rate: u32, fault: f32) -> Playing {
    let device = Pretend::with(1, rate);
    let counts = Arc::new(Counts::default());
    let make = move |rate| Ready::new(song(fault), rate);
    let start = Start::at(Ticks(960));
    let mut keeper = Song::new(device.clone(), make, start, out, counts.clone());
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
    let it = play(Out::MUTED, 48_000, 0.0);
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

/// What's heard from the start on, both sides, for a little over a second.
fn hear(out: Out) -> Vec<[f32; 2]> {
    let sound = play(out, 48_000, 0.0).device.ask(50_000, 2);
    sound.chunks(2).map(|x| [x[0], x[1]]).collect()
}

#[test]
fn aloud_gives_exactly_the_song_however_much_is_asked_for() {
    let mut song = vec![];
    let ready = make(44_100).unwrap();
    render(ready, Start::at(Ticks(960)), 60_000, |piece| {
        song.extend_from_slice(piece)
    })
    .unwrap();
    // By then it has got to its full level.
    let song = &song[45_000..];
    for channels in [2, 3, 8] {
        let it = play(ALOUD, 44_100, 0.0);
        it.device.ask(45_000, channels);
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
    let it = play(ALOUD, 44_100, 0.0);
    it.device.ask(45_000, 1);
    let heard = it.device.ask(5_000, 1);
    let both: Vec<_> = song.iter().map(|[l, r]| (l + r) / 2.0).collect();
    assert!(heard == both[..5_000]);
}

#[test]
fn it_begins_silent_and_takes_a_second_to_get_as_loud_as_asked() {
    for (db, level) in [(-24.0, 0.0631), (-12.0, 0.2512), (0.0, 1.0)] {
        let heard = hear(aloud(db));
        // The right side is steady, so it shows the level alone.
        let at = |i: usize| heard[i][1] / RIGHT;
        assert!(at(0) < 0.0001);
        for (i, part) in [(12_000, 0.25), (24_000, 0.5), (36_000, 0.75), (49_000, 1.0)] {
            let off = at(i) - level * part;
            assert!(off.abs() < 0.005 * level, "{} at {i}, {db} dB", at(i));
        }
        let steps = heard.windows(2).map(|x| (x[1][1] - x[0][1]).abs());
        assert!(steps.fold(0.0, f32::max) < 0.00001);
    }
}

#[test]
fn a_song_that_starts_at_once_still_doesnt_click() {
    for rises in [Duration::ZERO, Duration::from_millis(5)] {
        let heard = hear(Out {
            db: 0.0,
            rises,
            eases: Duration::ZERO,
            muted: false,
        });
        // 5 ms is 240 samples. It may round up to one more.
        assert!((heard[119][1] / RIGHT - 0.5).abs() < 0.005);
        assert!(heard[241..].iter().all(|x| x[1] == RIGHT));
        assert!(heard[0][1].abs() < 0.0011);
    }
}

#[test]
fn nothing_makes_it_louder_than_the_song() {
    for db in [0.1, 24.0, f32::INFINITY] {
        assert!(hear(aloud(db)) == hear(ALOUD));
    }
    for db in [f32::NAN, f32::NEG_INFINITY] {
        assert!(hear(aloud(db)).iter().all(|x| *x == [0.0; 2]));
    }
}

#[test]
fn a_node_thats_far_too_loud_cant_get_past_the_level() {
    for (db, most) in [(-24.0, 0.063_096), (-12.0, 0.251_19), (0.0, 1.0)] {
        for channels in [1, 2, 3] {
            let it = play(aloud(db), 48_000, TOO_LOUD);
            let sound = it.device.ask(50_000, channels);
            assert!(sound.iter().all(|x| x.abs() <= most));
            let numbers = it.counts.numbers();
            assert!(numbers.out <= most);
            // It still shows that something is wrong.
            assert_eq!(numbers.song, 1_000.0);
        }
    }
    let muted = play(Out::MUTED, 48_000, TOO_LOUD);
    assert!(muted.device.ask(50_000, 2).iter().all(|x| *x == 0.0));
}

#[test]
fn a_node_that_gives_no_numbers_is_silent_at_every_level() {
    for out in [Out::MUTED, aloud(-24.0), aloud(-12.0), ALOUD] {
        let mut it = play(out, 48_000, NOT_A_NUMBER);
        assert!(it.device.ask(50_000, 2).iter().all(|x| *x == 0.0));
        it.keeper.look();
        assert_eq!(it.keeper.failed()[0].why, Why::NotSound);
    }
}

#[test]
fn it_fades_out_before_it_stops() {
    // Once it's as loud as it gets, and while it's still getting there.
    for before in [50_000, 10_000] {
        let mut it = play(ALOUD, 48_000, 0.0);
        let last = it.device.ask(before, 2)[2 * before - 1];
        assert!(!it.keeper.hush());
        let mut sound = it.device.ask(128, 2);
        assert!(!it.keeper.hush(), "it can still be heard");
        sound.extend(it.device.ask(2_372, 2)); // 52 ms in all
        let right: Vec<_> = sound.chunks(2).map(|x| x[1]).collect();
        let steps =
            (right.iter()).scan(last, |was, x| Some((x - std::mem::replace(was, *x)).abs()));
        assert!(steps.fold(0.0, f32::max) < 0.0002);
        assert_eq!(right[2_499], 0.0);
        assert!(it.keeper.hush());
        assert!(it.device.ask(5_000, 2).iter().all(|x| *x == 0.0));
    }
}

#[test]
fn it_doesnt_wait_for_silence_when_nothing_is_heard() {
    let mut muted = play(Out::MUTED, 48_000, 0.0);
    muted.device.ask(128, 2);
    assert!(muted.keeper.hush());
    let mut gone = play(ALOUD, 48_000, 0.0);
    gone.device.world().device = None;
    gone.keeper.look();
    assert!(gone.keeper.hush());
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
    let mut keeper = Song::new(device.clone(), silent, start, Out::MUTED, counts.clone());
    keeper.look();
    device.ask(4_800, 2);
    assert_eq!(counts.numbers().song, 0.0);
}

#[test]
fn it_counts_what_it_was_asked_for() {
    let it = play(Out::MUTED, 96_000, 0.0);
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
    let it = play(Out::MUTED, 48_000, 0.0);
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
    let it = play(Out::MUTED, 48_000, 0.0);
    assert_eq!(it.counts.numbers().overloads, None);
    it.counts.tells_of_overloads(true);
    assert_eq!(it.counts.numbers().overloads, Some(0));
    it.counts.overload();
    assert_eq!(it.counts.numbers().overloads, Some(1));
}

#[test]
fn a_callback_reserves_no_memory_and_would_be_caught() {
    for out in [Out::MUTED, ALOUD] {
        let it = play(out, 48_000, 0.0);
        for samples in ODD {
            it.device.ask(samples, 2);
        }
        assert_eq!(it.counts.numbers().memory, Some(0));
    }
    let it = play(Out::MUTED, 48_000, RESERVES);
    it.device.ask(320, 2);
    // Once and back again, for each block but the first: that one is played before it's handed over.
    assert_eq!(it.counts.numbers().memory, Some(18));
}

#[test]
fn a_node_that_fails_is_reported() {
    let mut it = play(Out::MUTED, 48_000, STOPS);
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
    let mut keeper = Song::new(device.clone(), make, start, ALOUD, counts.clone());
    keeper.look();
    let sound = device.ask(2_000, 2);
    assert!(beat(&sound[..2]) > 1_023.0 && beat(&sound[2 * 600..][..2]) < 1.0);
    assert!(counts.numbers().song > 0.99);
}

#[test]
fn a_node_that_fails_in_the_last_callback_is_reported_too() {
    let mut it = play(Out::MUTED, 48_000, STOPS);
    it.device.world().asks_as_it_stops = true;
    it.device.world().device = None;
    it.keeper.look();
    assert_eq!(it.keeper.failed().len(), 1);
}

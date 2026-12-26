//! Devices come and go, change their rate and stop, and the song goes on from where it was.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use std::time::{Duration, Instant};
use time::*;

/// As if it were looked at by hand, ten times a second.
fn keep(device: &Pretend) -> Song {
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(0), Ticks(16 * 960))),
    };
    let counts = Arc::new(Counts::default());
    Song::new(device.clone(), make, start, ALOUD, counts)
}

/// The beats that are heard while the device asks for this long, first and last.
fn hear(device: &Pretend, seconds: f64) -> (f64, f64) {
    let rate = device.world().device.unwrap().rate;
    let sound = device.ask((seconds * rate as f64) as usize, 2);
    (beat(&sound[..2]), beat(&sound[sound.len() - 2..]))
}

/// Two samples of the slowest rate, or a tick, in beats: a place is kept as a whole tick.
#[track_caller]
fn goes_on(from: f64, to: f64) {
    let apart = to - from;
    assert!((0.0..0.0015).contains(&apart), "from beat {from} to {to}");
}

const A: Device = Device {
    id: 1,
    rate: 48_000,
};

#[test]
fn it_plays_as_soon_as_the_device_asks() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    assert_eq!(keeper.look(), State::Starting(A));
    goes_on(0.0, hear(&device, 0.1).0);
    for _ in 0..100 {
        assert_eq!(keeper.look(), State::Playing(A));
        hear(&device, 0.1);
    }
    assert_eq!(device.tried(), 1);
}

#[test]
fn a_new_rate_gets_a_new_plan_and_the_song_goes_on_at_the_same_speed() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    keeper.look();
    let mut last = hear(&device, 1.23456).1;
    for rate in [44_100, 192_000, 8_000, 48_000] {
        device.switch(1, rate);
        assert_eq!(keeper.look(), State::Starting(Device { id: 1, rate }));
        let (first, then) = hear(&device, 1.0);
        goes_on(last, first);
        assert!((then - first - 2.0).abs() < 0.001, "{first} to {then}");
        last = then;
    }
}

#[test]
fn pulled_out_headphones_hand_over_to_the_speakers() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    keeper.look();
    let last = hear(&device, 2.0).1;
    device.switch(2, 48_000);
    keeper.look();
    goes_on(last, hear(&device, 0.5).0);
    assert_eq!(device.world().tried[1].id, 2);
}

#[test]
fn without_a_device_it_waits_and_then_goes_on() {
    let device = Pretend::default();
    let mut keeper = keep(&device);
    for _ in 0..100 {
        assert_eq!(keeper.look(), State::NoDevice);
    }
    device.switch(1, 48_000);
    keeper.look();
    let last = hear(&device, 1.0).1;
    device.world().device = None;
    for _ in 0..100 {
        assert_eq!(keeper.look(), State::NoDevice);
        assert!(!device.is_playing());
    }
    device.switch(1, 48_000);
    keeper.look();
    goes_on(last, hear(&device, 1.0).0);
}

#[test]
fn a_device_that_stops_as_the_mac_sleeps_is_opened_again() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    keeper.look();
    let mut last = hear(&device, 7.5).1; // near the loop's end
    for times in 1..4 {
        assert_eq!(keeper.look(), State::Playing(A));
        // A busy Mac can be quiet for a moment.
        for _ in 0..9 {
            assert_eq!(keeper.look(), State::Playing(A));
        }
        assert_eq!(device.tried(), times);
        assert_eq!(keeper.look(), State::Starting(A));
        assert_eq!(device.tried(), times + 1);
        let (first, then) = hear(&device, 0.2);
        goes_on(last, first);
        last = then;
    }
}

#[test]
fn it_goes_on_inside_the_loop() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    keeper.look();
    hear(&device, 9.0); // the loop is 8 seconds long
    device.switch(1, 44_100);
    keeper.look();
    let (first, then) = hear(&device, 7.5);
    goes_on(2.0, first);
    assert!((then - 1.0).abs() < 0.0015, "{then}"); // it went round again
}

#[test]
fn slow_headphones_get_five_seconds_to_begin() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    for _ in 0..50 {
        assert_eq!(keeper.look(), State::Starting(A));
    }
    hear(&device, 0.1);
    assert_eq!(keeper.look(), State::Playing(A));
    assert_eq!(device.tried(), 1);
}

/// How many looks go by before each of the next tries.
fn between_tries(device: &Pretend, mut look: impl FnMut()) -> Vec<u32> {
    let mut waits = vec![];
    let (mut tried, mut waited) = (device.tried(), 0);
    while waits.len() < 6 {
        look();
        waited += 1;
        if device.tried() > tried {
            waits.push(waited);
            (tried, waited) = (device.tried(), 0);
        }
    }
    waits
}

#[test]
fn a_device_that_never_begins_is_tried_less_and_less_often() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    keeper.look();
    let waits = between_tries(&device, || drop(keeper.look()));
    assert_eq!(waits, [50, 100, 200, 400, 400, 400]);
    // One that has begun is forgiven.
    hear(&device, 0.1);
    let waits = between_tries(&device, || drop(keeper.look()));
    assert_eq!(waits[..3], [11, 50, 100]);
    // Another device starts afresh.
    device.switch(2, 48_000);
    keeper.look();
    let waits = between_tries(&device, || drop(keeper.look()));
    assert_eq!(waits[..2], [50, 100]);
}

#[test]
fn a_device_that_cant_be_opened_is_tried_again_and_says_why() {
    let device = Pretend::with(1, 48_000);
    device.world().refuses = Some("It's busy.");
    let mut keeper = keep(&device);
    assert_eq!(keeper.look(), State::Failed("It's busy.".into()));
    let waits = between_tries(&device, || {
        assert_eq!(keeper.look(), State::Failed("It's busy.".into()));
    });
    assert_eq!(waits, [10, 20, 40, 80, 80, 80]);
    // Another device is tried at once, and gets its own waits.
    device.switch(2, 48_000);
    let waits = between_tries(&device, || drop(keeper.look()));
    assert_eq!(waits[..3], [1, 10, 20]);
    device.world().refuses = None;
    device.switch(1, 48_000);
    assert_eq!(keeper.look(), State::Starting(A));
    goes_on(0.0, hear(&device, 0.1).0);
}

/// Somebody works in the window all the while.
#[test]
fn whoever_is_there_doesnt_make_it_try_a_device_that_refuses_more_often() {
    let device = Pretend::with(1, 48_000);
    device.world().refuses = Some("It's busy.");
    let (mut keeper, hands) = Keeper::new(device.clone(), ALOUD, Arc::default());
    keeper.look();
    let waits = between_tries(&device, || {
        for _ in 0..3 {
            hands.wake();
            keeper.look_early();
        }
        keeper.look();
    });
    assert_eq!(waits, [10, 20, 40, 80, 80, 80]);
}

#[test]
fn a_rate_the_engine_cant_play_is_said_and_the_next_one_plays() {
    let device = Pretend::with(1, 768_000);
    let mut keeper = keep(&device);
    let State::Failed(why) = keeper.look() else {
        panic!("it can't play that");
    };
    assert!(why.contains("768000"), "{why}");
    device.switch(1, 48_000);
    assert_eq!(keeper.look(), State::Starting(A));
}

/// This one goes by the real clock, so it only asks for what holds on a busy computer.
#[test]
fn speakers_look_by_themselves_and_stop_when_dropped() {
    let device = Pretend::default();
    let mut speakers = Speakers::open(device.clone(), Out::MUTED).unwrap();
    let until = |state: State| {
        let began = Instant::now();
        while speakers.state().as_ref() != Some(&state) {
            assert!(began.elapsed() < Duration::from_secs(20), "never {state:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    // It has looked once by the time it's there.
    assert_eq!(speakers.state(), Some(State::NoDevice));
    device.switch(1, 48_000);
    until(State::Starting(A));
    assert_eq!(speakers.numbers().callbacks, 0);
    device.ask(128, 2);
    assert_eq!(speakers.numbers().callbacks, 1);
    until(State::Playing(A));
    let (player, _remote) = Player::new(make(48_000).unwrap(), Start::at(Ticks(0))).unwrap();
    let heard = speakers.play(player, 48_000, true).unwrap();
    let sound = device.ask(128, 2);
    assert_eq!(heard.samples(), 128);
    // It plays in this very callback, and it's muted.
    assert_eq!(speakers.numbers().song, 0.25);
    assert!(sound.iter().all(|x| *x == 0.0));
    drop(speakers);
    assert!(!device.is_playing());
}

#[test]
fn what_the_old_device_asks_for_last_isnt_taken_for_the_new_one() {
    let device = Pretend::with(1, 48_000);
    device.world().asks_as_it_stops = true;
    let mut keeper = keep(&device);
    keeper.look();
    let last = hear(&device, 1.0).1;
    device.switch(2, 48_000);
    let new = Device { id: 2, ..A };
    assert_eq!(keeper.look(), State::Starting(new));
    assert_eq!(keeper.look(), State::Starting(new));
    // It was given 128 samples more, so the song goes on after those.
    goes_on(last + 128.0 / 24_000.0, hear(&device, 0.1).0);
    assert_eq!(keeper.look(), State::Playing(new));
}

#[test]
fn another_device_begins_quietly_too() {
    let device = Pretend::with(1, 48_000);
    let mut keeper = keep(&device);
    keeper.look();
    hear(&device, 2.0);
    device.switch(2, 48_000);
    keeper.look();
    assert!(device.ask(128, 2)[255].abs() < 0.001);
}

/// Many Plays can come together, such as after a moment in which the Mac was busy (#796).
#[test]
fn looks_that_come_together_are_no_second_without_sound() {
    let device = Pretend::with(1, 48_000);
    let mut song = keep(&device);
    song.look();
    device.ask(128, 2);
    song.look();
    for _ in 0..100 {
        song.keeper.look_early();
    }
    assert_eq!((device.tried(), device.is_playing()), (1, true));
    // Ten that count are one, and then it's opened again.
    for _ in 0..10 {
        song.look();
    }
    assert_eq!((device.tried(), device.is_playing()), (2, true));
}

/// The same by the real clock.
#[test]
fn many_plays_at_once_leave_the_device_open() {
    // On a busy computer a try can take long enough for a real second without sound. Then it says nothing.
    for _ in 0..20 {
        let device = Pretend::with(1, 48_000);
        let speakers = Speakers::open(device.clone(), Out::MUTED).unwrap();
        while speakers.state() != Some(State::Playing(A)) {
            device.ask(128, 2);
            std::thread::sleep(Duration::from_millis(5));
        }
        let began = Instant::now();
        device.ask(128, 2);
        for _ in 0..100 {
            speakers.go_on();
        }
        std::thread::sleep(Duration::from_millis(50));
        let tried = device.tried();
        if began.elapsed() < Duration::from_millis(500) {
            assert_eq!(tried, 1, "it was opened again");
            return;
        }
    }
    panic!("this computer is too busy to tell");
}

/// So that a device that has stopped asking can't keep a program from ending.
#[test]
fn stopping_doesnt_wait_for_ever_to_fade_out() {
    let device = Pretend::with(1, 48_000);
    let mut speakers = Speakers::open(device.clone(), ALOUD).unwrap();
    let (player, _remote) = Player::new(make(48_000).unwrap(), Start::at(Ticks(0))).unwrap();
    speakers.play(player, 48_000, true).unwrap();
    while !device.is_playing() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let began = Instant::now();
    drop(speakers);
    // It's half a second, and more on a busy computer.
    assert!(began.elapsed() < Duration::from_secs(10));
    assert!(!device.is_playing());
}

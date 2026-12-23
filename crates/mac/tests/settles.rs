//! A device that's just been opened gets silence until it runs evenly, and then the whole song.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use std::time::Duration;
use time::*;

struct Opened {
    device: Pretend,
    counts: Arc<Counts>,
    keeper: Keeper<Pretend, Make>,
}

const LOUD: Out = Out::Aloud {
    db: 0.0,
    rises: Duration::ZERO,
};
const A: Device = Device {
    id: 1,
    rate: 48_000,
};

fn opened(out: Out, rate: u32) -> Opened {
    let device = Pretend::with(1, rate);
    device.world().settles = true;
    let counts = Arc::new(Counts::default());
    let start = Start::at(Ticks(960));
    let mut keeper = Keeper::new(
        device.clone(),
        Box::new(make) as Make,
        start,
        out,
        counts.clone(),
    );
    keeper.look();
    Opened {
        device,
        counts,
        keeper,
    }
}

impl Opened {
    /// How many samples of silence come before the song, asked for 100 at a time. And the song's first 100.
    fn silence(&self) -> (usize, Vec<f32>) {
        for i in 0..10_000 {
            let sound = self.device.ask(100, 2);
            if sound.iter().any(|x| *x != 0.0) {
                return (i * 100, sound);
            }
        }
        panic!("the song never began");
    }

    /// Dropouts and overloads: all of them, and those before the song.
    fn faults(&self) -> [u64; 4] {
        let n = self.counts.numbers();
        let told = |x: Option<u64>| x.unwrap_or(0);
        let early = [n.early_dropouts, told(n.early_overloads)];
        [n.dropouts, told(n.overloads), early[0], early[1]]
    }
}

#[test]
fn the_song_begins_whole_after_a_quarter_of_a_second_that_was_even() {
    for (rate, silent) in [(48_000, 12_000), (96_000, 24_000), (8_000, 2_000)] {
        let (silence, sound) = opened(LOUD, rate).silence();
        assert_eq!(silence, silent);
        assert!(
            (beat(&sound[..2]) - 1.0).abs() < 0.0015,
            "it lost its start"
        );
        assert!(sound[1].abs() < 0.007, "its fade-in had begun before it");
    }
}

/// However the first block, which was played during the silence, is cut up.
#[test]
fn the_song_is_exact_after_the_silence() {
    let mut song = vec![];
    let ready = make(48_000).unwrap();
    render(ready, Start::at(Ticks(960)), 20_000, |piece| {
        song.extend_from_slice(piece)
    })
    .unwrap();
    for samples in [1, 7, 31, 32, 33, 100, 513] {
        let it = opened(LOUD, 48_000);
        it.device.ask(12_000, 2);
        let mut heard = vec![];
        while heard.len() < 2_000 {
            heard.extend(it.device.ask(samples, 2).chunks(2).map(|x| [x[0], x[1]]));
        }
        // By then it's at its full level. Before that, each sample still says which beat it's on.
        assert!(
            heard[300..] == song[300..heard.len()],
            "{samples} at a time"
        );
        for i in 0..300 {
            let apart = beat(&heard[i]) - beat(&song[i]);
            // From one sample to the next it's 0.00004.
            assert!(apart.abs() < 0.00001, "{samples} at a time, sample {i}");
        }
    }
}

#[test]
fn its_nodes_have_run_before_the_song_begins() {
    let device = Pretend::with(1, 48_000);
    device.world().settles = true;
    let make: Make = Box::new(|rate| Ready::new(song(STOPS), rate));
    let counts = Arc::new(Counts::default());
    let mut keeper = Keeper::new(device.clone(), make, Start::at(Ticks(0)), LOUD, counts);
    keeper.look();
    assert!(device.ask(128, 2).iter().all(|x| *x == 0.0));
    assert_eq!(keeper.look(), State::Starting(A));
    assert_eq!(keeper.failed().len(), 1);
}

#[test]
fn each_fault_makes_it_wait_a_quarter_of_a_second_more() {
    for overloads in [false, true] {
        let it = opened(LOUD, 48_000);
        it.counts.tells_of_overloads(overloads);
        for _ in 0..4 {
            assert!(it.device.ask(4_800, 2).iter().all(|x| *x == 0.0));
            match overloads {
                true => it.counts.overload(),
                false => it.device.skip(128.0),
            }
        }
        let (silence, sound) = it.silence();
        assert_eq!(silence, 12_000);
        assert!((beat(&sound[..2]) - 1.0).abs() < 0.0015);
        let faults = if overloads {
            [0, 4, 0, 4]
        } else {
            [4, 0, 4, 0]
        };
        assert_eq!(it.faults(), faults);
    }
}

#[test]
fn after_two_seconds_it_begins_whatever_the_device_does() {
    let it = opened(LOUD, 48_000);
    for _ in 0..20 {
        assert!(it.device.ask(4_800, 2).iter().all(|x| *x == 0.0));
        it.device.skip(128.0);
    }
    assert!((beat(&it.device.ask(4_800, 2)[..2]) - 1.0).abs() < 0.0015);
    // The last of those came before the song too.
    assert_eq!(it.faults(), [20, 0, 20, 0]);
}

#[test]
fn faults_once_the_song_plays_arent_counted_as_early_and_dont_stop_it() {
    let it = opened(LOUD, 48_000);
    it.counts.tells_of_overloads(true);
    it.counts.overload();
    it.silence();
    it.device.skip(128.0);
    it.counts.overload();
    assert!(
        it.device
            .ask(100, 2)
            .iter()
            .skip(1)
            .step_by(2)
            .all(|x| *x != 0.0)
    );
    assert_eq!(it.faults(), [1, 2, 0, 1]);
}

#[test]
fn a_device_without_a_clock_is_judged_by_its_overloads() {
    let it = opened(LOUD, 48_000);
    it.device.world().settles = false; // so it gives no clock the first time
    it.counts.tells_of_overloads(true);
    assert_eq!(it.silence().0, 12_000);
}

#[test]
fn a_device_that_cant_say_how_it_runs_gets_the_song_at_once() {
    let it = opened(LOUD, 48_000);
    it.device.world().settles = false;
    assert_eq!(it.silence().0, 0);
}

#[test]
fn its_starting_until_the_song_begins_and_isnt_opened_again() {
    let mut it = opened(LOUD, 48_000);
    // The device never runs evenly, and somebody looks far more often than it can count as stopped.
    for _ in 0..20 {
        it.device.ask(4_800, 2);
        assert_eq!(it.keeper.look(), State::Starting(A));
        it.device.skip(128.0);
    }
    it.device.ask(4_800, 2);
    assert_eq!(it.keeper.look(), State::Playing(A));
    assert_eq!(it.device.tried(), 1);
}

#[test]
fn a_device_that_stops_while_it_settles_is_opened_again() {
    let mut it = opened(LOUD, 48_000);
    it.device.ask(128, 2);
    for _ in 0..10 {
        assert_eq!(it.keeper.look(), State::Starting(A));
    }
    assert_eq!(it.device.tried(), 1);
    it.keeper.look();
    assert_eq!(it.device.tried(), 2);
}

#[test]
fn another_device_settles_too_and_the_song_goes_on_where_it_was() {
    let mut it = opened(LOUD, 48_000);
    it.silence();
    let last = it.device.ask(48_000, 2);
    it.device.switch(2, 44_100);
    it.keeper.look();
    // This one is taken away before the song has begun again.
    it.device.ask(4_410, 2);
    it.device.switch(1, 48_000);
    it.keeper.look();
    let (silence, sound) = it.silence();
    assert_eq!(silence, 12_000);
    // The 100th sample, because the first are too quiet to say exactly where they are. A place is kept as a whole tick,
    // 0.00104 of a beat. The block that was played and never heard is 0.00145, and mustn't be missing.
    let apart = beat(&sound[198..]) - beat(&last[last.len() - 2..]) - 100.0 / 24_000.0;
    assert!((-0.0002..0.0012).contains(&apart), "{apart} beats off");
}

#[test]
fn stopping_while_it_settles_is_silent_at_once() {
    let mut it = opened(LOUD, 48_000);
    it.device.ask(4_800, 2);
    assert!(!it.keeper.hush());
    assert!(it.device.ask(128, 2).iter().all(|x| *x == 0.0));
    assert!(it.keeper.hush());
    // And the song never begins after that.
    assert!(it.device.ask(200_000, 2).iter().all(|x| *x == 0.0));
    assert!(it.device.ask(200_000, 2).iter().all(|x| *x == 0.0));
    assert_eq!(it.counts.numbers().song, 0.0);
    assert_eq!(it.keeper.look(), State::Starting(A));
}

#[test]
fn waiting_reserves_no_memory() {
    let it = opened(Out::Muted, 48_000);
    for _ in 0..200 {
        it.device.ask(128, 2);
    }
    let numbers = it.counts.numbers();
    assert_eq!(numbers.memory, Some(0));
    assert!(numbers.song > 0.0);
}

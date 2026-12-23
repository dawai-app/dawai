//! The device is open already, so whatever is handed over plays at once.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use time::*;

const RATE: u32 = 48_000;

struct Open {
    device: Pretend,
    counts: Arc<Counts>,
    song: Song,
}

/// A device that has run evenly on silence for half a second, with nothing to play yet.
fn open(out: Out) -> Open {
    let device = Pretend::with(1, RATE);
    device.world().settles = true;
    let counts = Arc::new(Counts::default());
    let start = Start::at(Ticks(0));
    let mut song = Song::new(device.clone(), make, start, out, counts.clone());
    song.look_after();
    for _ in 0..2 {
        assert!(device.ask(12_000, 2).iter().all(|x| *x == 0.0));
    }
    Open {
        device,
        counts,
        song,
    }
}

const LOUD: Out = Out::Aloud {
    db: 0.0,
    rises: std::time::Duration::ZERO,
    eases: std::time::Duration::ZERO,
};

fn at(beat: i64) -> Start {
    Start::at(Ticks(beat * TICKS_PER_QUARTER))
}

impl Open {
    fn ask(&self, samples: usize) -> Vec<[f32; 2]> {
        let sound = self.device.ask(samples, 2);
        sound.chunks(2).map(|x| [x[0], x[1]]).collect()
    }

    fn play(&mut self, beat: i64, aloud: bool) {
        self.song.play_from(at(beat), RATE, aloud).unwrap();
    }

    fn heard(&self) -> i64 {
        self.song.now.as_ref().unwrap().heard.samples()
    }
}

/// The song as it is by itself.
fn rendered(beat: i64, samples: usize) -> Vec<[f32; 2]> {
    let mut song = vec![];
    let ready = make(RATE).unwrap();
    render(ready, at(beat), samples, |piece| {
        song.extend_from_slice(piece)
    })
    .unwrap();
    song
}

#[test]
fn play_is_heard_in_the_very_next_callback_and_whole() {
    for samples in [1, 31, 128, 700] {
        let mut it = open(LOUD);
        it.play(3, true);
        let mut heard = vec![];
        while heard.len() < 2_000 {
            heard.extend(it.ask(samples));
            assert_eq!(it.heard(), heard.len() as i64);
        }
        let song = rendered(3, heard.len());
        assert!(heard == song, "{samples} at a time");
    }
}

#[test]
fn another_play_begins_whole_while_the_one_before_fades() {
    let mut it = open(LOUD);
    it.play(0, true);
    it.ask(5_000);
    it.play(8, true);
    let heard = it.ask(2_000);
    let (new, old) = (rendered(8, 2_000), rendered(0, 7_000));
    // 5 ms are 240 samples.
    for i in 0..300 {
        let left = (1.0 - (i + 1) as f32 / 240.0).max(0.0);
        for side in 0..2 {
            let want = new[i][side] + old[5_000 + i][side] * left;
            let off = heard[i][side] - want;
            assert!(off.abs() < 0.0001, "{off} off at sample {i}");
        }
    }
    assert!(heard[300..] == new[300..]);
}

#[test]
fn of_several_plays_in_one_callback_only_the_last_is_heard() {
    let mut it = open(LOUD);
    for beat in 1..50 {
        it.play(beat, true);
    }
    assert!(it.ask(500) == rendered(49, 500));
}

#[test]
fn more_plays_than_it_can_take_are_refused_and_it_goes_on_after() {
    let mut it = open(LOUD);
    let refused = (0..100).find(|_| it.song.play_from(at(1), RATE, true).is_err());
    assert!(refused.is_some_and(|n| n >= 50), "{refused:?}");
    it.ask(128);
    it.play(2, true);
    it.ask(500); // the one before has faded by then
    assert!(it.ask(100) == rendered(2, 600)[500..]);
}

#[test]
fn one_that_isnt_to_be_heard_plays_in_silence_and_can_be_turned_on() {
    let mut it = open(LOUD);
    it.play(0, false);
    assert!(it.ask(5_000).iter().all(|x| *x == [0.0; 2]));
    let numbers = it.counts.numbers();
    assert_eq!((numbers.song, numbers.out), (0.25, 0.0));
    let now = it.song.now.as_ref().unwrap();
    assert!(!now.heard.is_aloud());
    now.heard.let_it_be_heard();
    let heard = it.ask(1_000);
    let song = rendered(0, 6_000);
    // It gets there in 5 ms without a step, and it's the song from where it was.
    let mut was = 0.0;
    for x in &heard {
        assert!((x[1] - was).abs() < 0.0011);
        was = x[1];
    }
    assert!(heard[240..] == song[5_240..]);
}

#[test]
fn after_one_that_was_heard_a_muted_one_is_silent() {
    let mut it = open(LOUD);
    it.play(0, true);
    it.ask(5_000);
    it.play(4, false);
    let heard = it.ask(1_000);
    assert!(heard[0][1] < -0.24, "it only fades");
    assert!(heard[240..].iter().all(|x| *x == [0.0; 2]));
}

#[test]
fn a_muted_device_never_gives_anything_however_its_played() {
    let mut it = open(Out::Muted);
    it.play(0, true);
    assert!(it.ask(5_000).iter().all(|x| *x == [0.0; 2]));
    assert_eq!(it.counts.numbers().out, 0.0);
}

#[test]
fn a_player_for_another_rate_waits_in_silence_and_loses_nothing() {
    let mut it = open(LOUD);
    it.song.play_from(at(1), 44_100, true).unwrap();
    assert!(it.ask(5_000).iter().all(|x| *x == [0.0; 2]));
    assert_eq!(it.heard(), 0);
    it.device.switch(1, 44_100);
    it.song.look_after();
    assert!(it.ask(11_025).iter().all(|x| *x == [0.0; 2]));
    assert_eq!(it.heard(), 0, "it waits a quarter of a second");
    assert!(it.ask(1_000).iter().all(|x| x[1] == RIGHT), "and is whole");
    assert_eq!(it.heard(), 1_000);
}

/// Echoes would be lost with a new one.
#[test]
fn the_same_player_goes_on_when_only_the_device_changes() {
    let mut it = open(LOUD);
    it.play(0, true);
    it.ask(5_000);
    it.device.switch(2, RATE);
    it.song.look_after();
    assert!(it.ask(12_000).iter().all(|x| *x == [0.0; 2]));
    let heard = it.ask(1_000);
    let song = rendered(0, 6_000);
    assert!(heard[0][1].abs() < 0.0011, "it fades in again");
    assert!(heard[241..] == song[5_241..]);
    assert_eq!(it.heard(), 6_000);
}

#[test]
fn the_device_is_closed_a_minute_after_the_last_sound_and_opened_for_play() {
    let mut it = open(LOUD);
    let seconds = |it: &mut Open, n: usize| {
        for _ in 0..n {
            if it.device.is_playing() {
                it.ask(RATE as usize);
            }
            it.song.look_after();
        }
        it.device.is_playing()
    };
    // Half a second has gone by already.
    assert!(seconds(&mut it, 59));
    assert!(!seconds(&mut it, 1));
    let device = Device { id: 1, rate: RATE };
    assert_eq!(it.song.look_after(), State::Resting(device));
    // A device that comes meanwhile isn't opened either.
    it.device.switch(2, RATE);
    let device = Device { id: 2, rate: RATE };
    assert_eq!(it.song.look_after(), State::Resting(device));

    it.play(1, true);
    it.song.look_after();
    assert!(it.ask(12_000).iter().all(|x| *x == [0.0; 2]));
    assert!(it.ask(500) == rendered(1, 500));
    // While a song is on it stays open, however long.
    assert!(seconds(&mut it, 100));
    // This one goes on sounding after it's paused, so it's never closed.
    it.song.hands.rest();
    assert!(seconds(&mut it, 100));
}

/// Such as a song with a long rest in it.
#[test]
fn a_silent_song_keeps_it_open_until_a_minute_after_its_paused() {
    let mut it = open(LOUD);
    let silent = |rate| {
        let mut plan = song(0.0);
        plan.tracks[0].nodes[0].on = false;
        Ready::new(plan, rate)
    };
    let (player, _remote) = Player::new(silent(RATE).unwrap(), at(0)).unwrap();
    it.song.hands.play(player, RATE, true).unwrap();
    for second in 0..200 {
        it.ask(RATE as usize);
        it.song.look_after();
        assert!(it.device.is_playing(), "after {second} s");
    }
    it.song.hands.rest();
    it.song.look_after();
    for second in 0..59 {
        it.ask(RATE as usize);
        it.song.look_after();
        assert!(it.device.is_playing(), "{second} s after pausing");
    }
    it.ask(RATE as usize);
    it.song.look_after();
    assert!(!it.device.is_playing());
}

#[test]
fn faults_while_nothing_plays_are_counted_apart() {
    let mut it = open(LOUD);
    it.counts.tells_of_overloads(true);
    it.device.skip(128.0);
    it.counts.overload();
    it.ask(128);
    it.play(0, true);
    it.ask(128);
    it.device.skip(128.0);
    it.counts.overload();
    it.ask(128);
    let n = it.counts.numbers();
    assert_eq!((n.dropouts, n.early_dropouts), (2, 1));
    assert_eq!((n.overloads, n.early_overloads), (Some(2), Some(1)));
}

#[test]
fn taking_over_reserves_and_frees_nothing_on_the_audio_thread() {
    let mut it = open(LOUD);
    for beat in 0..20 {
        it.play(beat, beat % 2 == 0);
        it.ask(100);
        it.play(beat, true);
        it.ask(1_000);
    }
    assert_eq!(it.counts.numbers().memory, Some(0));
}

/// What played before was only heard on the old device.
#[test]
fn a_jump_while_a_new_device_settles_brings_nothing_back_of_what_played_before() {
    let mut it = open(LOUD);
    it.play(0, true);
    it.ask(5_000);
    it.device.switch(2, RATE);
    it.song.look_after();
    assert!(it.ask(6_000).iter().all(|x| *x == [0.0; 2]));
    it.play(3, true);
    assert!(it.ask(6_000).iter().all(|x| *x == [0.0; 2]));
    assert!(it.ask(1_000) == rendered(3, 1_000));
}

/// Someone drags the place in the song. What was heard always fades, however many come after it.
#[test]
fn jumps_right_after_each_other_never_cut_anything_off() {
    for (plays, samples) in [
        (2, 500),
        (5, 500),
        (1, 1),
        (1, 32),
        (3, 64),
        (1, 128),
        (2, 300),
    ] {
        let mut it = open(LOUD);
        it.play(0, true);
        let mut heard = it.ask(1_000);
        for _ in 0..12 {
            for beat in 0..plays {
                it.play(beat, true);
            }
            heard.extend(it.ask(samples));
        }
        it.play(7, true);
        while it.heard() < 1_000 {
            heard.extend(it.ask(samples));
        }
        // The right side is steady, so it only goes towards silence as fast as a fade does.
        for (i, two) in heard.windows(2).enumerate() {
            let step = two[1][1] - two[0][1];
            assert!(
                step < 0.0011,
                "{plays} plays, {samples} at a time: {step} at {i}"
            );
        }
        let (all, new) = (it.heard() as usize, heard.len());
        let song = rendered(7, all);
        assert!(
            heard[new - 500..] == song[all - 500..],
            "it ends with the last"
        );
    }
}

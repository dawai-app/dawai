//! The device is open already, so whatever is handed over plays at once.
mod common;
use common::*;
use engine::*;
use mac::*;
use std::sync::Arc;
use time::*;

const RATE: u32 = 48_000;

/// Closing after a minute of a song would be a minute's work, so most tests close after this.
const SOON: std::time::Duration = std::time::Duration::from_secs(2);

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

const LOUD: Out = Out {
    db: 0.0,
    rises: std::time::Duration::ZERO,
    eases: std::time::Duration::ZERO,
    muted: false,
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
fn one_that_is_let_go_fades_without_a_step_and_the_next_play_is_whole() {
    let mut it = open(LOUD);
    assert!(!it.song.hands.let_go(), "there's none yet");
    it.play(0, true);
    it.ask(5_000);
    // As in a pause: what rings is still heard then.
    it.song.hands.rest();
    assert!(it.song.hands.let_go());
    assert!(!it.song.hands.let_go(), "it's gone already");
    let heard = it.ask(1_000);
    let song = rendered(0, 6_000);
    let mut was = song[4_999][1];
    for x in &heard {
        assert!((x[1] - was).abs() < 0.0011);
        was = x[1];
    }
    assert!(heard[240..].iter().all(|x| *x == [0.0; 2]));
    it.play(8, true);
    assert!(it.ask(1_000) == rendered(8, 1_000));
}

/// So the emergency stop needs no thread that may hang, and nobody has to switch it back.
#[test]
fn a_cut_from_another_thread_is_only_for_what_was_handed_over_before() {
    let mut it = open(LOUD);
    let cut = it.song.hands.cut();
    cut.now(); // there's nothing yet
    it.play(0, true);
    assert!(it.ask(5_000) == rendered(0, 5_000));
    let its = cut.clone();
    std::thread::spawn(move || its.now()).join().unwrap();
    assert!(it.song.hands.is_let_go());
    assert!(!it.song.hands.let_go(), "it's gone already");
    let heard = it.ask(1_000);
    assert!(heard[0][1] < -0.24, "it only fades");
    assert!(heard[240..].iter().all(|x| *x == [0.0; 2]));
    it.play(8, true);
    assert!(!it.song.hands.is_let_go());
    assert!(it.ask(1_000) == rendered(8, 1_000));
    cut.for_good();
    it.ask(1_000);
    it.play(4, true);
    assert!(it.ask(1_000).iter().all(|x| *x == [0.0; 2]));
}

/// This song never falls silent. Whoever let it go may have nothing of it any more, as after another song was opened.
#[test]
fn one_that_is_let_go_isnt_worked_out_any_more_and_the_device_is_closed() {
    let mut it = open(LOUD);
    it.song.keeper.rests = SOON;
    it.play(0, true);
    it.ask(5_000);
    let heard = it.song.now.take().unwrap().heard;
    it.song.hands.rest();
    it.song.look_after();
    it.song.hands.let_go();
    it.ask(1_000);
    let samples = heard.samples();
    it.ask(1_000);
    assert_eq!(heard.samples(), samples, "it still plays");
    for _ in 0..3 {
        assert!(it.device.is_playing());
        it.ask(RATE as usize);
        it.song.look_after();
        if !it.device.is_playing() {
            return;
        }
    }
    panic!("the device is still open");
}

#[test]
fn a_muted_device_never_gives_anything_however_its_played() {
    let mut it = open(Out::MUTED);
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
    it.song.keeper.rests = SOON;
    assert!(seconds(&mut it, 5));
    // This one goes on sounding after it's paused, so it's never closed.
    it.song.hands.rest();
    assert!(seconds(&mut it, 5));
}

/// Nothing rings, and a hand on a knob says once more that the song stands still.
#[test]
fn whoever_moves_something_while_its_paused_has_another_minute() {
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
    assert!(seconds(&mut it, 50));
    it.song.hands.rest();
    assert!(seconds(&mut it, 59));
    assert!(!seconds(&mut it, 2));
    // Once it's closed that doesn't open it.
    it.song.hands.rest();
    assert!(!seconds(&mut it, 2));
}

/// Such as a song with a long rest in it.
#[test]
fn a_silent_song_keeps_it_open_until_a_while_after_its_paused() {
    let mut it = open(LOUD);
    it.song.keeper.rests = SOON;
    let silent = |rate| {
        let mut plan = song(0.0);
        plan.tracks[0].nodes[0].on = false;
        Ready::new(plan, rate)
    };
    let (player, _remote) = Player::new(silent(RATE).unwrap(), at(0)).unwrap();
    it.song.hands.play(player, RATE, true).unwrap();
    for second in 0..5 {
        it.ask(RATE as usize);
        it.song.look_after();
        assert!(it.device.is_playing(), "after {second} s");
    }
    it.song.hands.rest();
    it.song.look_after();
    it.ask(RATE as usize);
    it.song.look_after();
    assert!(it.device.is_playing(), "a second after pausing");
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

/// As dawai starts, but at the song's own level.
const EASES: Out = Out {
    eases: std::time::Duration::from_secs(1),
    ..LOUD
};

/// The right side of the song is steady, so it shows the level alone.
#[track_caller]
fn level_is(sound: [f32; 2], part: f64) {
    let (level, wanted) = (sound[1] / RIGHT, 10_f64.powf(part - 1.0) as f32);
    assert!((level - wanted).abs() < 0.001, "{level}, not {wanted}");
}

#[test]
fn the_first_play_begins_20_db_lower_and_is_at_its_level_after_a_second() {
    let mut it = open(EASES);
    it.play(3, true);
    let heard = it.ask(60_000);
    for i in [0, 12_000, 24_000, 36_000, 47_000] {
        level_is(heard[i], i as f64 / 48_000.0);
    }
    let steps = heard[..48_000].windows(2).map(|x| x[1][1] / x[0][1]);
    assert!(steps.fold(0.0, f32::max) < 1.000_1, "it's even");
    let song = rendered(3, 60_000);
    assert!(heard[48_002..] == song[48_002..]);
    // The next one is whole.
    it.play(5, true);
    it.ask(300);
    let song = rendered(5, 3_000);
    assert!(it.ask(1_000) == song[300..1_300]);
    // And the first on the same device once that was closed.
    let mut silent = common::song(0.0);
    silent.tracks[0].nodes[0].on = false;
    let (player, _remote) = Player::new(Ready::new(silent, RATE).unwrap(), at(0)).unwrap();
    it.song.hands.play(player, RATE, true).unwrap();
    it.ask(1_000);
    it.song.hands.rest();
    it.song.look_after();
    it.song.keeper.rests = SOON;
    it.ask(3 * RATE as usize);
    it.song.look_after();
    assert!(!it.device.is_playing());
    it.play(6, true);
    it.song.look_after();
    it.ask(12_000);
    let song = rendered(6, 1_000);
    assert!(it.ask(1_000) == song[..]);
}

#[test]
fn a_jump_in_the_middle_of_that_second_goes_on_from_there() {
    let mut it = open(EASES);
    it.play(0, true);
    it.ask(24_000);
    it.play(3, true);
    level_is(it.ask(300)[299], 24_299.0 / 48_000.0);
    it.ask(23_800);
    assert!(it.ask(100).iter().all(|x| x[1] == RIGHT));
}

#[test]
fn what_nobody_hears_uses_nothing_of_that_second_up() {
    let mut it = open(EASES);
    it.play(0, false);
    assert!(it.ask(96_000).iter().all(|x| *x == [0.0; 2]));
    it.song.now.as_ref().unwrap().heard.let_it_be_heard();
    let heard = it.ask(48_500);
    level_is(heard[300], 300.0 / 48_000.0);
    assert!(heard[48_300..].iter().all(|x| x[1] == RIGHT));
}

#[test]
fn another_device_rises_again_and_another_rate_doesnt() {
    let mut it = open(EASES);
    it.play(0, true);
    it.ask(50_000);
    for (id, rate, part) in [(1, 44_100, 1.0), (2, 44_100, 0.0), (2, 48_000, 1.0)] {
        it.device.switch(id, rate);
        it.song.look();
        assert!(it.ask(rate as usize / 4).iter().all(|x| *x == [0.0; 2]));
        let heard = it.ask(300);
        // It fades in for 5 ms if it goes on.
        level_is(heard[299], if part == 1.0 { 1.0 } else { 299.0 / 44_100.0 });
        it.ask(50_000);
    }
}

#[test]
fn muted_is_the_very_last_step_so_what_would_be_heard_is_measured() {
    let level = 0.063_096 * 0.25;
    for aloud in [true, false] {
        let mut it = open(Out {
            db: -24.0,
            muted: true,
            ..EASES
        });
        for first in [true, false] {
            it.play(0, aloud);
            assert!(it.ask(100_000).iter().all(|x| *x == [0.0; 2]));
            let n = it.counts.numbers();
            assert_eq!(n.out, 0.0);
            // The second one begins while the first still fades.
            let from = if first { 0 } else { 1 };
            for (i, tenth) in n.after_play.into_iter().enumerate().skip(from) {
                let part = if first { (i as f32 + 1.0) / 10.0 } else { 1.0 };
                let wanted = 10_f32.powf(part.min(1.0) - 1.0) * level;
                let wanted = if aloud { wanted } else { 0.0 };
                assert!((tenth - wanted).abs() < 0.02 * level, "{tenth} in {i}");
            }
            let most = if first { level } else { 2.0 * level };
            assert!((n.would - if aloud { most } else { 0.0 }).abs() < 0.000_2);
        }
    }
}

/// Everything that can happen, and what the device got in the meantime.
fn session(it: &mut Open, channels: usize) -> Vec<f32> {
    let mut given = vec![];
    let mut ask = |it: &mut Open, samples: usize| given.extend(it.device.ask(samples, channels));
    it.play(0, false); // an agent
    ask(it, 5_000);
    it.song.now.as_ref().unwrap().heard.let_it_be_heard(); // a person joins in
    ask(it, 20_000);
    it.play(3, true);
    ask(it, 100);
    it.play(5, true);
    ask(it, 5_000);
    it.device.switch(2, RATE);
    it.song.look_after();
    ask(it, 12_000);
    ask(it, 60_000);
    it.play(7, true);
    ask(it, 100_000);
    for _ in 0..3 {
        it.song.hush();
        ask(it, 1_500);
    }
    given
}

#[test]
fn what_is_measured_is_what_an_unmuted_device_is_given() {
    let mut aloud = open(Out { db: -24.0, ..EASES });
    let given = session(&mut aloud, 2);
    let loudest = |sound: &[f32]| sound.iter().fold(0f32, |most, x| most.max(x.abs()));
    let n = aloud.counts.numbers();
    assert_eq!(n.would, loudest(&given));
    // The last player's first two seconds, before it was stopped.
    let from = given.len() - 2 * (100_000 + 3 * 1_500);
    for (i, tenth) in given[from..].chunks(9_600).take(20).enumerate() {
        assert_eq!(n.after_play[i], loudest(tenth), "tenth {i}");
    }

    let mut muted = open(Out {
        db: -24.0,
        muted: true,
        ..EASES
    });
    session(&mut muted, 2);
    let m = muted.counts.numbers();
    assert_eq!(
        (m.would, m.after_play, m.song),
        (n.would, n.after_play, n.song)
    );
}

#[test]
fn a_muted_device_gets_nothing_but_0_whatever_happens() {
    for channels in [1, 2, 4] {
        let mut it = open(Out {
            muted: true,
            ..EASES
        });
        it.song.make = Box::new(|rate| Ready::new(song(TOO_LOUD), rate));
        let given = session(&mut it, channels);
        assert!(
            given.iter().all(|x| x.to_bits() == 0),
            "{channels} channels"
        );
        let n = it.counts.numbers();
        assert_eq!((n.out, n.would), (0.0, 1.0));
    }
}

#[test]
fn the_first_two_seconds_are_measured_anew_for_each_player() {
    let mut it = open(LOUD);
    it.play(0, true);
    it.ask(100_000);
    assert!(it.counts.numbers().after_play.iter().all(|x| *x > 0.2));
    // Nobody hears this one. The one before still fades in its first tenth.
    it.play(3, false);
    it.ask(1_000);
    let after = it.counts.numbers().after_play;
    assert!(after[1..].iter().all(|x| *x == 0.0), "{after:?}");
}

/// Nobody takes what's kept, as if the disk hung.
#[test]
fn a_line_that_fills_up_ends_what_is_kept_and_nothing_else() {
    let mut it = open(LOUD);
    let mut kept = it.song.hands.keep(60, RATE, false).unwrap();
    it.play(0, true);
    let sound = it.ask(11 * RATE as usize);
    assert!(sound == rendered(0, sound.len()));
    assert_eq!(it.counts.numbers().memory, Some(0));
    let mut all = vec![];
    let went = kept.take(|piece| {
        all.extend_from_slice(piece);
        Ok::<(), ()>(())
    });
    assert!(went.unwrap().unwrap_err().contains("too slow"));
    assert!(all.len() <= 10 * RATE as usize && all[..] == sound[..all.len()]);
    // The next one can begin at once.
    let _next = it.song.hands.keep(1, RATE, false).unwrap();
}

/// Somebody tries a note while the song stands still.
#[test]
fn a_device_that_was_closed_is_opened_for_something_beside_the_song() {
    let mut it = open(LOUD);
    it.song.keeper.rests = SOON;
    let seconds = |it: &mut Open, n: usize| {
        for _ in 0..n {
            if it.device.is_playing() {
                it.ask(RATE as usize);
            }
            it.song.look_after();
        }
        it.device.is_playing()
    };
    assert!(!seconds(&mut it, 5));
    it.song.hands.wake();
    it.song.look_after();
    assert!(it.device.is_playing());
    assert!(!seconds(&mut it, 5), "nothing came, so it closes again");
}

/// A person who works in the window without playing, and then stops.
#[test]
fn while_someone_is_there_now_and_then_the_device_stays_open() {
    let mut it = open(LOUD);
    // The window says so every 30 seconds at most.
    for _ in 0..6 {
        for _ in 0..30 {
            assert!(it.ask(RATE as usize).iter().all(|x| *x == [0.0; 2]));
            it.song.look_after();
        }
        it.song.hands.wake();
    }
    assert_eq!(it.device.tried(), 1, "it was never closed");
    let mut seconds = 0;
    while let Some(sound) = it.device.ask_if_open(RATE as usize, 2) {
        assert!(sound.iter().all(|x| x.to_bits() == 0));
        it.song.look_after();
        seconds += 1;
        assert!(seconds < 100, "it's never closed");
    }
    assert_eq!(seconds, 61, "and a minute later it's closed");
}

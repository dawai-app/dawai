//! What's heard, compared with what the maths says.
mod common;
use common::*;
use engine::*;
use std::f64::consts::TAU;
use std::sync::Arc;
use time::*;

/// Which sample a time falls on.
fn sample(seconds: f64) -> usize {
    (seconds * RATE as f64).round() as usize
}

fn round(from: i64, long: i64) -> Start {
    Start {
        at: Ticks(from),
        round: Some((Ticks(from), Ticks(from + long))),
    }
}

#[test]
fn every_beat_is_on_its_exact_sample_at_awkward_tempos() {
    for bpm in [20.0, 61.803, 97.31, 133.7, 174.03, 400.0] {
        let mut w = Write::default();
        // Every third of a beat, which is no whole number of samples.
        let click = w.node("test_click", &[("hit", changes((0..90).map(|i| i * 320)))]);
        let wanted: Vec<_> = (0..90)
            .map(|i| sample(i as f64 / 3.0 * 60.0 / bpm))
            .collect();
        let sound = w.hear(tempo(bpm), click, Start::at(Ticks(0)), wanted[89] + 9);
        assert_eq!(clicks(&sound)[..], wanted[1..], "at {bpm}"); // the first is how it starts
    }
}

#[test]
fn beats_stay_in_place_while_the_tempo_glides() {
    // From 90 to 180 over 8 beats. The time to beat b is 8 * 60 / 90 * ln(1 + b / 8).
    let time = tempos(&[(0, 90.0, true), (8 * 960, 180.0, false)]);
    let mut w = Write::default();
    let click = w.node("test_click", &[("hit", changes((1..9).map(|i| i * 960)))]);
    let sound = w.hear(time, click, Start::at(Ticks(0)), 5 * 48_000);
    let at = |beat: i64| sample(8.0 * 60.0 / 90.0 * (beat as f64 / 8.0).ln_1p());
    assert_eq!(clicks(&sound), (1..9).map(at).collect::<Vec<_>>());
}

#[test]
fn a_loop_late_in_a_long_song_plays_every_beat_every_time() {
    let bpm = 133.7;
    let from = 40_000 * 960 + 7; // five hours in
    let long = 3 * 960 + 1;
    // One right at its start and one just before its end. A switch can change only once in a block, and a tick is less.
    let into = [0, 333, 960, 1_921, 2_400, long - 2];
    let mut w = Write::default();
    let click = w.node("test_click", &[("hit", changes(into.map(|i| from + i)))]);
    let sound = w.hear(tempo(bpm), click, round(from, long), 100 * 48_000);
    let seconds = |ticks: i64| ticks as f64 / 960.0 * 60.0 / bpm;
    let mut wanted = (0..).flat_map(|times| into.map(|i| seconds(times * long + i)));
    wanted.next(); // it starts on the first
    let heard = clicks(&sound);
    assert!(heard.len() > 400);
    for heard in heard {
        let out = heard as f64 - wanted.next().unwrap() * RATE as f64;
        assert!(out.abs() <= 1.5, "a beat was {out} samples out");
    }
}

#[test]
fn starting_partway_sounds_like_having_played_up_to_there() {
    let hear = |start, samples| {
        let mut w = Write::default();
        let lfo = w.node("lfo", &[("cycle", Set::Still(3.0))]);
        let points = [(0, 0.0), (9_600, 24.0), (30_000, -24.0)];
        let x = w.node("test_semitones", &[("x", curve(&points, Then::Line))]);
        w.cable(lfo, x, Goes::Setting("x", 5.0));
        w.hear(tempo(120.0), x, Start::at(Ticks(start)), samples)
    };
    // Beat 2 is sample 48,000, the start of a block either way.
    let (all, part) = (hear(0, 96_000), hear(1_920, 48_000));
    for (a, b) in all[48_032..].iter().zip(&part[32..]) {
        near(a[0], b[0], 1e-4);
    }
}

#[test]
fn a_node_knows_where_the_song_is_in_a_loop() {
    for late in ["in", "test_late", "test_later"] {
        let mut w = Write::default();
        let quiet = w.node("test_click", &[]);
        let late = w.node(late, &[]);
        let place = w.node("test_place", &[]);
        w.chain(&[quiet, late, place]);
        let (bpm, ticks) = (97.31, 2_000);
        let sound = w.hear(tempo(bpm), place, round(960_000, ticks), 200_000);
        let long = ticks as f64 / 960.0 * 60.0 / bpm * RATE as f64;
        let mut jumps = 0;
        for (i, [turn, jumped]) in sound.iter().enumerate() {
            if *jumped == 10.0 {
                jumps += 1;
                // It may be up to a block early, and never late.
                let early = ((i as f64 - 0.5) / long).ceil() * long - i as f64;
                assert!(i == 0 || early < 32.5, "it jumped {early} samples early");
            }
            let into = (i as f64 + 1.0) % long;
            if into > 2.0 && into < long - 33.0 {
                // It starts on beat 1000, which is the start of a cycle of four.
                near(*turn, (into / RATE as f64 * bpm / 60.0 / 4.0) as f32, 1e-5);
            }
        }
        // The start itself may come before what's kept.
        assert!([3, 4].contains(&jumps), "it was told of {jumps} jumps");
    }
}

#[test]
fn the_same_plan_gives_the_same_sound() {
    let hear = |another_track: bool| {
        let mut w = Write::default();
        if another_track {
            let noise = w.node("test_random", &[]);
            let late = w.node("test_later", &[]);
            w.chain(&[noise, late]);
            w.track();
        }
        let noise = w.node("test_random", &[]);
        w.find(noise).id = NodeId(77);
        w.hear(tempo(97.31), NodeId(77), Start::at(Ticks(55)), 48_000)
    };
    let once = hear(false);
    assert!(once == hear(false));
    assert!(once == hear(true), "another track changed it");
    let differ = once.windows(2).filter(|w| w[0] != w[1]).count();
    assert!(differ > 47_000, "it isn't random");
}

/// Noise is spread over more pitches at a higher rate, so it has to be stronger to be as loud at each.
#[test]
fn noise_goes_by_the_rate_it_is_played_at() {
    let first_block = |rate| {
        let mut w = Write::default();
        let noise = w.node("test_random", &[]);
        let ready = Ready::new(w.plan(tempo(120.0), noise), rate).unwrap();
        let mut sound = vec![];
        let start = Start::at(Ticks(0));
        render(ready, start, 32, |piece| sound.extend_from_slice(piece)).unwrap();
        sound
    };
    let (usual, twice) = (first_block(48_000), first_block(96_000));
    assert!(usual.iter().any(|x| x[0].abs() > 0.5));
    for (usual, twice) in usual.iter().zip(&twice) {
        near(twice[0], usual[0] * 2f32.sqrt(), 1e-5);
    }
}

#[test]
fn nothing_is_reserved_or_freed_while_playing() {
    let mut w = Write::default();
    let sound = Some(Arc::new(recording(5.0)));
    let kick = w.node("test_click", &[("hit", changes((0..99).map(|i| i * 77)))]);
    w.track();
    let shape = curve(&[(0, 0.0), (500, 2.0)], Then::Hold);
    let lfo = w.node("lfo", &[("shape", shape)]);
    let bass = w.node("test_tone", &[]);
    let late = w.node("test_late", &[]);
    let off = w.node("test_later", &[]);
    w.find(off).on = false;
    let duck = w.node("compressor", &[]);
    let fast = w.node("test_hz_fast", &[]);
    let list = w.node("test_list", &[]);
    for id in 1..4 {
        let sample = EntryValue::Sample(sound.clone());
        let values = vec![
            EntryValue::Number(3.0),
            sample,
            EntryValue::Text("x".into()),
        ];
        w.find(list).list.push(Entry { id, values });
    }
    let mix = w.node("in", &[]);
    w.chain(&[bass, late, off, duck, fast, mix]);
    w.chain(&[list, mix]);
    w.cable(kick, duck, Goes::Trigger);
    w.cable(lfo, duck, Goes::Setting("threshold", 9.0));
    w.cable(bass, fast, Goes::Setting("x", 7.0));
    let ready = Ready::new(w.plan(tempo(133.7), mix), RATE).unwrap();
    let mut player = Player::new(ready, round(100, 600)).unwrap();
    let mut piece = [[0.0; 2]; 77]; // no whole number of blocks, as a sound device may ask
    let before = kit::CountMemory::uses();
    assert!(before > 0, "memory isn't being counted");
    for _ in 0..3_000 {
        player.fill(&mut piece);
    }
    assert_eq!(kit::CountMemory::uses(), before);
    assert!(piece.iter().all(|x| x[0] != 0.0));
}

fn recording(first: f32) -> kit::Audio {
    kit::Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: [[first; 2]].into(),
    }
}

#[test]
fn asking_for_it_in_odd_pieces_changes_nothing() {
    let player = || {
        let mut w = Write::default();
        let tone = w.node("test_tone", &[]);
        let ready = Ready::new(w.plan(tempo(120.0), tone), RATE).unwrap();
        Player::new(ready, Start::at(Ticks(0))).unwrap()
    };
    let mut whole = vec![[0.0; 2]; 5_000];
    player().fill(&mut whole);
    let (mut pieces, mut odd) = (vec![[0.0; 2]; 5_000], player());
    for piece in pieces.chunks_mut(37) {
        odd.fill(piece);
    }
    assert!(whole == pieces);
}

#[test]
fn a_list_and_a_recording_reach_the_node() {
    let mut w = Write::default();
    let sample = |x| Some(Arc::new(recording(x)));
    let list = w.node("test_list", &[("one", Set::Sample(sample(0.5)))]);
    for (id, level, sound, text) in [(3, 10.0, sample(0.25), "a"), (7, 1.0, None, "bc")] {
        let (level, sound) = (EntryValue::Number(level), EntryValue::Sample(sound));
        let values = vec![level, sound, EntryValue::Text(text.into())];
        w.find(list).list.push(Entry { id, values });
    }
    let sound = w.hear(tempo(120.0), list, Start::at(Ticks(0)), 64);
    let all = (3.0 * 10.0 + 0.25 + 1_000.0) + (7.0 + 2_000.0) + 0.5;
    assert_eq!(sound, vec![[all, -1.0]; 64]); // -1 because nothing is connected to its trigger
}

#[test]
fn a_kick_turns_a_bass_down_through_a_compressor_while_an_lfo_moves_it() {
    let hear = |kick_plays: bool| {
        let mut w = Write::default();
        let beats = (1..9).filter(|_| kick_plays).map(|i| i * 960);
        let kick = w.node("test_click", &[("hit", changes(beats))]);
        w.track();
        let lfo = w.node("lfo", &[("cycle", Set::Still(2.0))]);
        let bass = w.node("test_tone", &[("pitch", Set::Still(110.0))]);
        let set = [
            ("threshold", -0.1),
            ("ratio", 20.0),
            ("attack", 0.1),
            ("release", 60.0),
        ];
        let duck = w.node("compressor", &set.map(|(id, x)| (id, Set::Still(x))));
        let level = w.node("level", &[("level", Set::Still(-12.0))]);
        w.chain(&[bass, duck, level]);
        w.cable(kick, duck, Goes::Trigger);
        w.cable(lfo, level, Goes::Setting("level", 6.0));
        w.hear(tempo(120.0), level, Start::at(Ticks(0)), 96_000)
    };
    let (alone, ducked) = (hear(false), hear(true));
    for (i, ([a, _], [b, _])) in alone.iter().zip(&ducked).enumerate() {
        // The LFO goes round once a second, and moves the level 6 dB either way.
        let turn = (i + 1) as f64 / 48_000.0;
        let level = -12.0 + 6.0 * (turn * TAU).sin();
        let bass = (i as f64 * 110.0 / 48_000.0 * TAU).sin();
        near(*a, (bass * 10f64.powf(level / 20.0)) as f32, 2e-4);
        if i < 24_000 {
            assert_eq!(a, b); // the first kick is still to come
        }
    }
    let loud = |sound: &[[f32; 2]]| sound.iter().map(|x| x[0].abs()).sum::<f32>();
    for kick in [24_000, 48_000, 72_000] {
        let down = |from: usize, to: usize| loud(&ducked[from..to]) / loud(&alone[from..to]);
        assert!(
            down(kick, kick + 440) < 0.999,
            "the kick at {kick} did nothing"
        );
        near(down(kick + 20_000, kick + 24_000), 1.0, 1e-3);
    }
}

#[test]
fn it_can_be_made_on_one_thread_and_played_on_another() {
    fn can_move<T: Send + 'static>() {}
    can_move::<Ready>();
    can_move::<Player>();
}

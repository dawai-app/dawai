//! A switch changes on its exact sample, and its fade follows the same rule as a number that steps.
mod common;
use common::*;
use engine::*;
use kit::Try;
use time::*;

/// Kicks at these ticks, through something that may make them late, and then through a mute.
fn kicks(at: &[i64], late: &str, mute: Set, start: Start, samples: usize) -> Vec<[f32; 2]> {
    let mut w = Write::default();
    let kick = w.node("test_kick", &[("hit", changes(at.iter().copied()))]);
    let late = w.node(late, &[]);
    let mute = w.node("mute", &[("mute", mute)]);
    w.chain(&[kick, late, mute]);
    w.hear(tempo(120.0), mute, start, samples)
}

fn silent(sound: &[[f32; 2]]) -> bool {
    sound.iter().all(|x| *x == [0.0; 2])
}

/// How far a slide to a change reaches back: 5 ms, a third for its soft ends, and up to a block.
const BEFORE: usize = 300;

#[test]
fn a_kick_on_the_beat_of_a_mute_is_whole_or_silent_from_its_first_sample() {
    // The first in a block, the last, and some between.
    a_kick_at(&[0, 1, 11, 15, 16, 25, 28, 31]);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_kick_on_the_beat_of_a_mute_is_whole_or_silent_from_its_first_sample_in_full() {
    a_kick_at(&Vec::from_iter(0..32));
}

/// At each of these samples of a block.
fn a_kick_at(samples: &[i64]) {
    let start = Start::at(Ticks(0));
    for late in ["in", "limiter", "test_later"] {
        for sample in samples {
            // A tick is 25 samples and a block 32, so nine ticks later is one sample further in. The second kick is on
            // the change.
            let at = 960 + sample * 9 % 32;
            let first = at as usize * 25;
            let hits = [480, at];
            let hear = |mute| kicks(&hits, late, mute, start, 30_000);
            let whole = hear(Set::Still(0.0));
            assert!(whole[first][0].abs() > 0.5, "there's no kick at {at}");

            let heard = hear(curve(&[(0, 1.0), (at, 0.0)], Then::Hold));
            assert!(heard[first..] == whole[first..], "{late}, un-muted at {at}");
            assert!(silent(&heard[..first - BEFORE]), "{late}, {at}");

            let heard = hear(curve(&[(0, 0.0), (at, 1.0)], Then::Hold));
            assert!(silent(&heard[first..]), "{late}, muted at {at}");
            assert!(heard[..first - BEFORE] == whole[..first - BEFORE]);
        }
    }
}

#[test]
fn a_kick_as_a_loop_goes_round_to_another_mute_is_whole_or_silent_too() {
    for (late, end) in [("in", 1_920), ("in", 1_921), ("limiter", 1_926)] {
        let start = Start {
            at: Ticks(0),
            round: Some((Ticks(0), Ticks(end))),
        };
        // The kick's switch goes back as the loop goes round, so it hits there too.
        let hear = |mute| kicks(&[480], late, mute, start, 150_000);
        let whole = hear(Set::Still(0.0));
        let opens = hear(curve(&[(0, 0.0), (960, 1.0)], Then::Hold));
        let shuts = hear(curve(&[(0, 1.0), (960, 0.0)], Then::Hold));
        for round in 1..3 {
            let first = end as usize * 25 * round;
            let half = first..first + 960 * 25 - BEFORE;
            assert!(whole[first][0].abs() > 0.5, "there's no kick to hear");
            assert!(opens[half.clone()] == whole[half.clone()], "{late} {end}");
            assert!(silent(&shuts[half]), "{late} {end}");
        }
    }
}

/// The fade and the switch itself, at each sample.
fn fade(bpm: f64, on: Set, start: i64, samples: usize) -> (Vec<f32>, Vec<f32>) {
    let mut w = Write::default();
    let probe = w.node("test_fade", &[("on", on)]);
    let heard = w.hear(tempo(bpm), probe, Start::at(Ticks(start)), samples);
    heard.into_iter().map(|[fade, on]| (fade, on)).unzip()
}

fn most(heard: &[f32]) -> f32 {
    let steps = heard.windows(2).map(|w| (w[1] - w[0]).abs());
    steps.fold(0.0, f32::max)
}

#[test]
fn a_switch_changes_on_its_sample_and_its_fade_is_over_by_then() {
    // Tick 961 is sample 24,025, and its block begins at 24,000. A switch can't go in a line, so it holds either way.
    for then in [Then::Hold, Then::Line] {
        for (from, to) in [(0.0, 1.0), (1.0, 0.0)] {
            let (fade, on) = fade(120.0, curve(&[(0, from), (961, to)], then), 0, 48_000);
            assert!(on[..24_025].iter().all(|x| *x == from));
            assert!(on[24_025..].iter().all(|x| *x == to));
            assert!(fade[..24_000 - 256].iter().all(|x| *x == from));
            assert!(fade[24_000 - 1..].iter().all(|x| *x == to));
            near(fade[24_000 - 129], 0.5, 0.01);
            assert!(
                most(&fade) < 1.02 / 240.0,
                "it went {} at once",
                most(&fade)
            );
        }
    }
}

#[test]
fn a_fade_never_stays_halfway_however_soon_the_switch_goes_back() {
    for (from, to) in [(0.0, 1.0), (1.0, 0.0)] {
        // From 25 samples apart, which can be in one block, to well over 5 ms. At every place in a block.
        for apart in 1..14 {
            for at in 960..992 {
                let points = [(0, from), (at, to), (at + apart, from)];
                let (fade, on) = fade(120.0, curve(&points, Then::Hold), 0, 27_000);
                let [there, back] = [at, at + apart].map(|tick| tick as usize * 25);
                let (block, back_block) = (there / 32, back / 32);
                assert!(fade[..there - BEFORE].iter().all(|x| *x == from));
                assert!(fade[back_block * 32..].iter().all(|x| *x == from));
                assert!(on[back..].iter().all(|x| *x == from));
                // Two in one block are one, and it ends as it was.
                let blocks = back_block - block;
                if blocks == 0 {
                    assert!(fade.iter().all(|x| *x == from), "{at}, {apart}");
                    continue;
                }
                assert_eq!(fade[block * 32 - 1], to, "it wasn't there at {at}, {apart}");
                // It has the time there is between them.
                let most = most(&fade);
                let long = (blocks * 32).min(240) as f32;
                assert!(most < 1.02 / long, "{at}, {apart}: it went {most} at once");
            }
        }
    }
}

#[test]
fn it_begins_as_it_is_where_the_song_starts() {
    for (start, is) in [(0, 0.0), (900, 0.0), (961, 1.0), (2_000, 1.0)] {
        let set = curve(&[(0, 0.0), (961, 1.0)], Then::Hold);
        let (fade, on) = fade(120.0, set, start, 24);
        assert!(fade.iter().chain(&on).all(|x| *x == is), "from {start}");
    }
}

/// In `Try` nobody sees a change coming, as with a mute by hand.
#[test]
fn a_mute_by_hand_leaves_no_tick_on_a_steady_bass() {
    let mut worst = f64::MIN;
    for rate in [44_100, RATE, 96_000] {
        let bass = move |t: f64| ((t * 50.0).fract() * std::f64::consts::TAU).sin() as f32;
        for from in [false, true] {
            // Ten places in the tone, and in a block.
            for i in 0..10 {
                let at = 1.0 + i as f64 * 0.004_03;
                let track = Try::node("mute").rate(rate as f64).wave(bass);
                let heard = track.set("mute", from).then(at, "mute", !from).play(2.0);
                worst = worst.max(loudest_above_2_khz(rate, heard.sound.into_iter()));
            }
        }
    }
    println!("by hand: {worst:.1} dB");
    assert!(worst < -45.0, "it left {worst:.1} dB");
}

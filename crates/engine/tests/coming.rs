//! Another plan has something that begins right on its moment, and lets it be heard there. The plan is there in time, so what
//! slides or fades is over by then: a drum on that sample is whole, or silent from its first sample.
mod common;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// What lets the drum be heard or not.
#[derive(Clone, Copy, Debug, PartialEq)]
enum By {
    Level,
    Mute,
    /// A cable that's there or isn't.
    Cable,
    /// One that's always there, and is shut or open. That needs no other plan.
    Shut,
}

/// A drum on this tick, through something that may be late, to a mix with this on it.
fn plan(by: By, heard: bool, at: i64, late: &str, mix: &str) -> (Plan, CableId) {
    let mut w = Write::default();
    let kick = w.node("test_kick", &[("hit", changes([at]))]);
    let slow = w.node(late, &[]);
    let is = |by_this: By| by == by_this && !heard;
    let mute = w.node("mute", &[("mute", Set::Still(is(By::Mute) as u8 as f32))]);
    let level = if is(By::Level) { -60.0 } else { 0.0 };
    let level = w.node("level", &[("level", Set::Still(level))]);
    w.chain(&[kick, slow, mute, level]);
    // So that the mix waits as long whether the cable is there or not.
    w.track();
    let silent = w.node("in", &[]);
    let beside = w.node(late, &[]);
    w.track();
    let all = w.node("in", &[]);
    let out = w.node(mix, &[]);
    w.chain(&[silent, beside, all]);
    w.chain(&[all, out]);
    // The last of them, so the others are the same without it.
    let cable = match is(By::Cable) {
        true => CableId(0),
        false => w.cable(level, all, Goes::Sound),
    };
    (w.plan(tempo(120.0), out), cable)
}

#[test]
fn a_drum_on_the_moment_of_an_edit_is_whole_or_silent_from_its_first_sample() {
    // The first sample of a block, the last, and one between. A tick is 25 samples, so nine later is one sample further in.
    for at in [0, 31, 13].map(|sample| 640 + sample * 9 % 32) {
        for late in ["in", "limiter", "test_later"] {
            for mix in ["in", "limiter"] {
                for by in [By::Level, By::Mute, By::Cable, By::Shut] {
                    is_whole_or_silent(by, at, late, mix);
                }
            }
        }
    }
}

fn is_whole_or_silent(by: By, at: i64, late: &str, mix: &str) {
    let sample = at * 25;
    let build = |heard| plan(by, heard, at, late, mix);
    let (player, _) = Player::new(Ready::new(build(true).0, RATE).unwrap(), START).unwrap();
    let first = sample as usize + player.late();
    let whole = play_on(build(true).0, START, &[], 24_000);
    assert!(whole[first][0].abs() > 0.5, "there's no drum at {at}");
    for opens in [true, false] {
        let shuts = |shut, when| -> Box<dyn Fn(&mut Remote)> {
            let cable = build(true).1;
            Box::new(move |remote: &mut Remote| remote.shuts(cable, shut, when).unwrap())
        };
        let played = sample as usize - 1_500;
        let asks = match by {
            By::Shut => vec![
                (0, shuts(opens, When::Now)),
                (played, shuts(!opens, When::At(sample))),
            ],
            _ => vec![change(played, build(opens).0, When::At(sample))],
        };
        let heard = play_on(build(!opens).0, START, &asks, 24_000);
        let what = format!("{by:?}, opens: {opens}, at {at}, after {late}, on {mix}");
        assert!(silent(&heard[..first]), "{what}");
        if opens {
            let other = (first..24_000).find(|i| heard[*i] != whole[*i]);
            assert_eq!(other, None, "it's not whole: {what}, from {first} on");
        } else {
            assert!(silent(&heard[first..]), "{what}");
        }
    }
}

fn silent(sound: &[[f32; 2]]) -> bool {
    sound.iter().all(|x| *x == [0.0; 2])
}

/// It sounds by itself, so nothing but the plan says when it begins.
#[test]
fn something_new_that_sounds_by_itself_is_silent_until_the_moment() {
    let build = |there: bool, late: &str| {
        let mut w = Write::default();
        let silent = w.node("in", &[]);
        let beside = w.node(late, &[]);
        w.track();
        let all = w.node("in", &[]);
        w.chain(&[silent, beside, all]);
        if there {
            w.track();
            let tone = w.node("test_octave", &[]);
            let slow = w.node(late, &[]);
            w.chain(&[tone, slow, all]);
        }
        w.plan(tempo(120.0), all)
    };
    for late in ["in", "test_later"] {
        let (player, _) = Player::new(Ready::new(build(true, late), RATE).unwrap(), START).unwrap();
        for at in [16_000, 16_031, 16_045] {
            for (played, when) in [
                (14_000, When::At(at)),
                (15_900, When::At(at)),
                (at as usize + 40, When::At(at)),
            ] {
                let asks = [change(played, build(true, late), when)];
                let heard = play_on(build(false, late), START, &asks, 24_000);
                // It comes with the block that has the moment in it.
                let first = played.max(at as usize) + player.late();
                assert!(silent(&heard[..first - first % 32]), "{late} {at} {played}");
                assert!(!silent(&heard[first..first + 64]), "{late} {at} {played}");
            }
        }
    }
}

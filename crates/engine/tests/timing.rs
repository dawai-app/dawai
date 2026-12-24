//! Something late comes or goes on one track while the song plays. What plays beside it has to wait longer or shorter from then
//! on, so as to stay in time with it.
mod common;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// 16 beats at 120 beats a minute.
const CYCLE: f32 = 384_000.0;

/// One track says where the song is, in a line over 16 beats. The other is silent, with this on it.
fn plan(beside: Option<&str>) -> Plan {
    let mut w = Write::default();
    let place = w.node("test_place", &[("cycle", Set::Still(16.0))]);
    let silent = w.node("in", &[]);
    let out = w.node("out", &[]);
    w.chain(&[place, out]);
    match beside {
        Some(is) => {
            let late = w.node(is, &[]);
            w.chain(&[silent, late, out]);
        }
        None => {
            w.chain(&[silent, out]);
        }
    }
    w.plan(tempo(120.0), out)
}

/// How many samples ago what's heard on each sample was given.
fn waits(heard: &[[f32; 2]]) -> Vec<f32> {
    let now = |(i, x): (usize, &[f32; 2])| i as f32 - x[0] * CYCLE;
    heard.iter().enumerate().map(now).collect()
}

fn play(first: Option<&str>, next: &[(usize, Option<&str>)]) -> Vec<[f32; 2]> {
    let asks: Vec<_> = (next.iter())
        .map(|(at, beside)| change(*at, plan(*beside), When::Now))
        .collect();
    play_on(plan(first), START, &asks, 200_000)
}

#[test]
fn what_plays_beside_something_late_slides_to_the_new_timing_and_then_is_exact() {
    let [none, late] = [None, Some("test_late")].map(|beside| play(beside, &[]));
    for (from, to, left, right, by) in [
        (None, Some("test_late"), &none, &late, 144.0),
        (Some("test_late"), None, &late, &none, -144.0),
    ] {
        let heard = play(from, &[(8_000, to)]);
        assert!(heard[..8_000] == left[..8_000]);
        let waits = waits(&heard);
        for i in 8_000..190_000 {
            // 1.2 ms in a second. It's a little out, because the place is a number of 24 bits.
            let went = (waits[i + 1_000] - waits[i]) * by / 144.0;
            assert!((-0.1..1.3).contains(&went), "{went} at {i}");
        }
        // Half of it takes half as long.
        let half = waits[8_000 + 60_000] - waits[7_999];
        assert!((half - by / 2.0).abs() < 0.2, "{half}");
        let there = 8_000 + 120_000 + 100;
        assert!(heard[there..] == right[there..], "it isn't exact");
    }
}

#[test]
fn what_is_too_far_to_slide_fades_over_in_20_ms() {
    let [none, late] = [None, Some("test_later")].map(|beside| play(beside, &[]));
    let heard = play(None, &[(8_000, Some("test_later"))]);
    assert!(heard[..8_000] == none[..8_000]);
    // What waited for nothing has kept nothing, so there has to be enough to fade to first: 375 samples, or 12 blocks.
    let there = 8_000 + 384 + 960 + 32;
    assert!(heard[there..] == late[there..]);
    // Not at once: from sample to sample it goes at most as far as the fade does, and a little for the line itself.
    let steps = heard[8_000..there].windows(2);
    let most = steps.map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
    assert!(most * CYCLE < 2.0, "{}", most * CYCLE);
}

#[test]
fn another_change_on_the_way_goes_on_from_where_it_is() {
    let none = play(None, &[]);
    let heard = play(None, &[(8_000, Some("test_late")), (48_000, None)]);
    let waits = waits(&heard);
    // 40,000 samples there, and as many back.
    let went = waits[47_990] - waits[7_999];
    assert!((went - 48.0).abs() < 0.2, "{went}");
    let steps = heard[48_000 - 64..48_000 + 64].windows(2);
    let most = steps.map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
    assert!(most * CYCLE < 1.2, "{}", most * CYCLE);
    let there = 88_000 + 100;
    assert!(heard[there..] == none[there..]);
}

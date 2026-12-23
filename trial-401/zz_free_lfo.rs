//! A throwaway trial of #401, for crates/engine/tests. Never merge it. NOT RUN YET.
//! `test_percent` gives its setting as sound, so the LFO can be read off it: 50 is the middle, 100 the top.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use std::f64::consts::TAU;
use time::*;

fn s(x: f32) -> Set {
    Set::Still(x)
}
fn from(at: i64) -> Start {
    Start::at(Ticks(at))
}
/// What the LFO gives at the end of each block.
fn blocks(sound: &[[f32; 2]]) -> Vec<f64> {
    sound.chunks_exact(32).map(|b| (b[31][0] as f64 - 50.0) / 50.0).collect()
}
fn free(speed: Set) -> (Write, NodeId) {
    let mut w = Write::default();
    let probe = w.node("test_percent", &[("x", s(50.0))]);
    let lfo = w.node("free_lfo", &[("speed", speed)]);
    w.cable(lfo, probe, Goes::Setting("x", 50.0));
    (w, probe)
}
fn sine(seconds: f64, hz: f64) -> f64 {
    (seconds * hz * TAU).sin()
}

#[test]
fn no_tempo_or_glide_or_rate_touches_it() {
    for rate in [44_100u32, 48_000, 96_000] {
        for time in [tempo(60.0), tempo(180.0), tempos(&[(0, 60.0, true), (3_840, 200.0, false)])] {
            let (w, probe) = free(s(7.3));
            let got = blocks(&hear_at(rate, w.plan(time, probe), from(0), rate as usize * 4));
            for (b, x) in got.iter().enumerate() {
                let want = sine((b + 1) as f64 * 32.0 / rate as f64, 7.3f32 as f64);
                assert!((x - want).abs() < 2e-3, "{rate}, block {b}: {x}, not {want}");
            }
        }
    }
}

#[test]
fn from_any_place_it_is_the_same() {
    let play = |at| {
        let (w, probe) = free(s(3.1));
        w.hear(tempo(120.0), probe, from(at), 96_000)
    };
    assert!(play(0) == play(1_920) && play(0) == play(960_000));
}

/// Goes round two beats, 48,000 samples: each time from the top again.
#[test]
fn a_loop_starts_it_again() {
    let (w, probe) = free(s(3.3));
    let start = Start { at: Ticks(0), round: Some((Ticks(0), Ticks(1_920))) };
    let got = blocks(&w.hear(tempo(120.0), probe, start, 144_000));
    for b in 1..1_500 {
        assert!((got[b] - got[b + 1_500]).abs() < 1e-4 && (got[b] - got[b + 3_000]).abs() < 1e-4, "block {b}");
    }
}

/// The biggest turn there is, both ways: it goes on from where it is, and stands nearly still at 0.01.
#[test]
fn turning_speed_never_makes_it_jump() {
    let points = [(-1, 0.01), (480, 50.0), (960, 0.01), (1_440, 50.0), (1_910, 0.01)];
    let (w, probe) = free(curve(&points, Then::Hold));
    let got = blocks(&w.hear(tempo(120.0), probe, from(0), 48_000));
    let most = got.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f64::max);
    println!("most in a block: {most:.4}");
    assert!(most < TAU * 50.0 * 32.0 / 48_000.0 + 1e-3);
}

/// In a box, with notes over each other, one that the song starts partway through, and both at another speed.
#[test]
fn in_a_box_each_note_has_its_own() {
    for (start, first) in [(0i64, 0.0f64), (1_000, 1_000.0 / 1_920.0)] {
        let play = |keys: &[u8]| {
            let mut w = Write::default();
            let holds = w.notes_box(&[("release", s(1.0))]);
            let probe = w.inside(holds, "test_percent", &[("x", s(50.0))]);
            let lfo = w.inside(holds, "free_lfo", &[("speed", s(5.3))]);
            w.cable(lfo, probe, Goes::Setting("x", 50.0));
            w.chain(&[probe, holds]);
            // One key after another, 100 ticks apart, all held for long.
            w.plays(once(keys.iter().map(|k| note((*k as i64 - 60) * 100, 9_600, *k, 127))));
            w.hear(tempo(120.0), holds, from(start), 48_000)
        };
        let alone = play(&[60]);
        // 10 ms on, past the box's own fade in of 5 ms.
        for b in 15..1_500 {
            let want = sine(first + (b + 1) as f64 * 32.0 / 48_000.0, 5.3f32 as f64);
            let got = (alone[b * 32 + 31][0] as f64 - 50.0) / 50.0;
            assert!((got - want).abs() < 3e-3, "from {start}, block {b}: {got}, not {want}");
        }
        // Three together are the three alone, added up.
        let each = [&[60u8][..], &[61], &[62]].map(play);
        let all = play(&[60, 61, 62]);
        for i in 0..all.len() {
            let sum = each.iter().map(|x| x[i][0]).sum::<f32>();
            assert!((all[i][0] - sum).abs() < 2e-2, "from {start}, sample {i}: {} and {sum}", all[i][0]);
        }
    }
}

/// An hour at the fastest, at the odd rate, beside the sum done at once. Run it with --release.
#[test]
#[ignore = "slow without --release"]
fn an_hour() {
    let def = kit::describe::find("free_lfo").unwrap();
    let mut lfo = (def.one)(kit::SampleRate(44_100.0));
    let speed = 49.7f32;
    let given: Vec<_> = def.settings.iter()
        .map(|s| kit::engine::Given::<1>::still(s.gets(kit::Wide([if s.id == "speed" { speed } else { s.start }]))))
        .collect();
    let blocks = 44_100 * 3_600 / 32;
    for b in 0..blocks {
        let mut io = kit::Io::quiet();
        io.jumped = b == 0;
        lfo.play(&given, &[], &mut io);
        if b > blocks - 1_000 {
            let turns = (b + 1) as f64 * 32.0 / 44_100.0 * speed as f64;
            let want = (turns.fract() * TAU).sin();
            assert!((io.control.0[0] as f64 - want).abs() < 1e-3);
        }
    }
}

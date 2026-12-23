//! A node that goes wrong is switched off, and the rest plays on.
mod common;
use common::*;
use engine::*;
use std::sync::Once;
use time::*;

/// Keeps the nodes' own mistakes out of what the tests print.
fn hush() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let usual = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |said| {
            if !said
                .location()
                .is_some_and(|l| l.file().ends_with("common/mod.rs"))
            {
                usual(said);
            }
        }));
    });
}

/// A tone through a node, and clicks beside it. The node goes wrong at tick 961, on sample 24,025.
fn hear(is: &str, how: f32) -> (Vec<[f32; 2]>, Vec<Failed>) {
    hush();
    let mut w = Write::default();
    let tone = w.node("test_tone", &[("pitch", Set::Still(50.0))]);
    let breaks = w.node(is, &[("how", breaks_at(961, how))]);
    w.chain(&[tone, breaks]);
    let ready = Ready::new(w.plan(tempo(120.0), breaks), RATE).unwrap();
    let mut sound = vec![];
    let failed = render(ready, Start::at(Ticks(0)), 48_000, |p| {
        sound.extend_from_slice(p)
    });
    (sound, failed.unwrap())
}

#[test]
fn sound_passes_round_a_node_that_fails_just_as_late_as_before() {
    for is in ["test_breaks", "test_breaks_late"] {
        let (well, failed) = hear(is, 0.0);
        assert_eq!(failed, []);
        for (how, why) in [
            (NOT_A_NUMBER, Why::NotSound),
            (HUGE, Why::NotSound),
            (STOPS, Why::Stopped),
        ] {
            let (sound, failed) = hear(is, how);
            let node = NodeId(2);
            assert_eq!(failed, [Failed { node, why }]);
            // This node only lets sound through, so with it gone round nothing changes, to the sample.
            assert!(sound == well, "{is}, {why:?}");
        }
    }
}

#[test]
fn a_node_that_fails_does_not_click() {
    hush();
    // It fails at the top of a loud low tone of its own, a quarter of the way through a cycle: sample 24,240.
    let mut w = Write::default();
    let how = breaks_at(970, NOT_A_NUMBER);
    let breaks = w.node("test_breaks_sound", &[("how", how)]);
    let sound = w.hear(tempo(120.0), breaks, Start::at(Ticks(0)), 48_000);
    let most = |sound: &[[f32; 2]]| {
        let jumps = sound.windows(2).map(|w| (w[1][0] - w[0][0]).abs());
        jumps.fold(0.0, f32::max)
    };
    // The tone alone never goes further than 0.0066 in a sample. A cut would be 1.
    assert!(most(&sound) < 0.0067, "it jumped by {}", most(&sound));
    assert!(sound[24_224][0] > 0.9);
    assert!(sound[24_240 + 240..].iter().all(|x| *x == [0.0; 2])); // gone within 5 ms
}

#[test]
fn whoever_comes_after_a_failed_node_is_not_blamed_and_plays_on() {
    hush();
    let hear = |how: f32| {
        let mut w = Write::default();
        let beats = changes((1..9).map(|i| i * 480));
        let click = w.node("test_click", &[("hit", beats)]);
        w.track();
        let tone = w.node("test_tone", &[]);
        let breaks = w.node("test_breaks_late", &[("how", breaks_at(961, how))]);
        let level = w.node("level", &[]);
        w.chain(&[tone, breaks, level]);
        w.track();
        let mix = w.node("in", &[]);
        w.chain(&[click, mix]);
        w.chain(&[level, mix]);
        let ready = Ready::new(w.plan(tempo(120.0), mix), RATE).unwrap();
        let mut sound = vec![];
        let start = Start::at(Ticks(0));
        let failed = render(ready, start, 96_000, |p| sound.extend_from_slice(p)).unwrap();
        (sound, failed.len())
    };
    let (well, none) = hear(0.0);
    assert_eq!(none, 0);
    for how in [NOT_A_NUMBER, HUGE, STOPS] {
        let (sound, failed) = hear(how);
        assert_eq!(failed, 1);
        assert!(sound == well);
    }
}

#[test]
fn a_control_that_fails_moves_nothing_from_then_on() {
    let mut w = Write::default();
    let control = w.node(
        "test_breaks_control",
        &[("how", breaks_at(961, NOT_A_NUMBER))],
    );
    let probe = w.node("test_semitones", &[]);
    w.cable(control, probe, Goes::Setting("x", 12.0));
    let ready = Ready::new(w.plan(tempo(120.0), probe), RATE).unwrap();
    let mut sound = vec![];
    let start = Start::at(Ticks(0));
    let failed = render(ready, start, 48_000, |p| sound.extend_from_slice(p)).unwrap();
    assert_eq!(failed.len(), 1);
    assert!(sound[..24_000].iter().any(|x| x[0] != 0.0));
    // From the end of the block it fails in. It's nothing by then, not what it was or what isn't a number.
    assert!(sound[24_031..].iter().all(|x| x[0] == 0.0));
}

//! Nodes that make the sound late, and nodes that are off.
mod common;
use common::*;
use engine::*;
use time::*;

const HITS: [i64; 5] = [961, 1_499, 3_001, 4_444, 5_001];

fn click(w: &mut Write) -> NodeId {
    w.node("test_click", &[("hit", changes(HITS))])
}

/// The samples they're on at this tempo.
fn wanted(bpm: f64) -> [usize; 5] {
    HITS.map(|t| (t as f64 / 960.0 * 60.0 / bpm * RATE as f64).round() as usize)
}

/// As it's played live, with nothing left off its start.
fn live(w: Write, heard: NodeId) -> (usize, Vec<[f32; 2]>) {
    let ready = Ready::new(w.plan(tempo(400.0), heard), RATE).unwrap();
    let (mut player, _) = Player::new(ready, Start::at(Ticks(0))).unwrap();
    let mut sound = vec![[0.0; 2]; 45_000];
    player.fill(&mut sound);
    (player.late(), sound)
}

#[test]
fn sound_that_was_made_late_meets_the_rest_on_the_same_sample() {
    let mut w = Write::default();
    let first = click(&mut w);
    let [a, b, c] = ["test_late", "test_later", "test_late"].map(|is| w.node(is, &[]));
    let early = w.node("in", &[]);
    w.track();
    let second = click(&mut w);
    let mix = w.node("in", &[]);
    // Straight there, through one, through all three, and from another track. Then a send, and all of it again.
    w.chain(&[first, a, b, c, mix]);
    w.chain(&[first, early, mix]);
    w.cable(a, early, Goes::Sound);
    w.cable(second, mix, Goes::Sound);
    let send = w.node("test_later", &[]);
    let out = w.node("in", &[]);
    w.chain(&[mix, send, out]);
    w.cable(mix, out, Goes::Sound);
    let sound = w.hear(tempo(97.31), out, Start::at(Ticks(0)), 170_000);
    assert_eq!(clicks(&sound), wanted(97.31)); // and nowhere else
    assert!(wanted(97.31).iter().all(|&i| sound[i] == [8.0; 2]));
}

#[test]
fn live_it_is_all_later_by_just_as_much_as_it_says() {
    let mut w = Write::default();
    let click = click(&mut w);
    let [late, later] = ["test_late", "test_later"].map(|is| w.node(is, &[]));
    w.chain(&[click, late, later]);
    let (late, sound) = live(w, later);
    assert_eq!(late, 144 + 373); // 3 ms and 7.77 ms
    assert_eq!(clicks(&sound), wanted(400.0).map(|at| at + late));
}

#[test]
fn a_trigger_waits_for_late_sound_and_late_sound_for_a_trigger() {
    for late in [["test_later", "in"], ["in", "test_later"]] {
        let mut w = Write::default();
        let clicks = [click(&mut w), click(&mut w)];
        let [sound, trigger] = late.map(|is| w.node(is, &[]));
        // It turns down only what comes at the very moment of its trigger, all of it by a lot.
        let set = [
            ("threshold", -60.0),
            ("ratio", 20.0),
            ("attack", 0.1),
            ("release", 5.0),
        ];
        let duck = w.node("compressor", &set.map(|(id, x)| (id, Set::Still(x))));
        w.chain(&[clicks[0], sound, duck]);
        w.chain(&[clicks[1], trigger]);
        w.cable(trigger, duck, Goes::Trigger);
        let heard = w.hear(tempo(400.0), duck, Start::at(Ticks(0)), 45_000);
        for at in wanted(400.0) {
            let x = heard[at][0];
            assert!((0.01..0.5).contains(&x), "it gave {x} at {at}");
        }
    }
}

/// A plan with something late in the middle of everything sounds as it would if that were on time.
#[test]
fn settings_switches_controls_and_the_song_keep_time_with_late_sound() {
    let hear = |late: &str| {
        let mut w = Write::default();
        let click = click(&mut w);
        let late = w.node(late, &[]);
        let lfo = w.node("lfo", &[("cycle", Set::Still(1.3))]);
        let sine = w.node("test_tone", &[]);
        let up = curve(&[(700, 0.0), (4_000, 100.0)], Then::Line);
        let knob = w.node("macro", &[("value", up)]);
        let up = curve(&[(0, 90.0), (5_000, 900.0)], Then::Line);
        let hz = w.node("test_hz_fast", &[("x", up)]);
        let place = w.node("test_place", &[]);
        let muted = curve(&[(0, 0.0), (3_001, 1.0), (4_444, 0.0)], Then::Hold);
        let mute = w.node("mute", &[("mute", muted)]);
        let mix = w.node("in", &[]);
        w.chain(&[click, late, hz, mix]);
        w.chain(&[late, place, mix]);
        w.chain(&[sine, mute, mix]);
        w.cable(late, mute, Goes::Sound);
        w.cable(lfo, hz, Goes::Setting("x", 5.0));
        w.cable(sine, hz, Goes::Setting("x", 3.0));
        w.cable(knob, hz, Goes::Setting("x", 12.0));
        w.hear(tempo(97.31), mix, Start::at(Ticks(33)), 170_000)
    };
    let on_time = hear("in");
    // A mute's fade is over by the start of its block, and late sound has its blocks elsewhere. So the fades themselves
    // are up to a block apart, and only the 300 samples before each change are left out.
    let fades = [3_001, 4_444].map(|tick| {
        let change = (tick - 33) as f64 / 960.0 * 60.0 / 97.31 * RATE as f64;
        change as usize - 300..change as usize + 1
    });
    for late in ["test_late", "test_later"] {
        let heard = hear(late);
        // The first block is where the place says it jumped.
        for i in (32..heard.len()).filter(|i| !fades.iter().any(|fade| fade.contains(i))) {
            for side in 0..2 {
                // What moves slowly is a straight line through other points, so it may be out by a hair.
                let (a, b) = (heard[i][side], on_time[i][side]);
                let fair = b.abs().max(1.0) * 1e-3;
                assert!((a - b).abs() <= fair, "{late}, {i}: {a} and {b}");
            }
        }
    }
}

#[test]
fn a_control_made_from_late_sound_is_waited_for() {
    // The same sound moves a setting, and goes where that setting is.
    for follow in ["test_follow", "test_follow_fast"] {
        let mut w = Write::default();
        let tone = w.node("test_tone", &[("pitch", Set::Still(5.0))]);
        let late = w.node("test_later", &[]);
        let follow = w.node(follow, &[]);
        let probe = w.node("test_semitones", &[]);
        w.chain(&[tone, late, follow]);
        w.cable(follow, probe, Goes::Setting("x", 1.0));
        w.cable(tone, probe, Goes::Sound);
        let heard = w.hear(tempo(400.0), probe, Start::at(Ticks(0)), 48_000);
        for [set, sound] in &heard[64..] {
            near(*set, *sound, 1e-3);
        }
    }
}

#[test]
fn a_node_that_is_off_lets_sound_through_just_as_late() {
    let hear = |on: bool| {
        let mut w = Write::default();
        let click = click(&mut w);
        let late = w.node("test_later", &[]);
        w.find(late).on = on;
        w.chain(&[click, late]);
        live(w, late).1
    };
    assert_eq!(clicks(&hear(false)), clicks(&hear(true)));
}

#[test]
fn off_means_silent_untouched_or_unmoved() {
    let mut w = Write::default();
    let tone = w.node("test_tone", &[]);
    w.find(tone).on = false;
    let sound = w.hear(tempo(400.0), tone, Start::at(Ticks(0)), 999);
    assert!(sound == vec![[0.0; 2]; 999]);

    let mut w = Write::default();
    let tone = w.node("test_tone", &[]);
    let level = w.node("level", &[("level", Set::Still(-60.0))]);
    let half = w.node("macro", &[("value", Set::Still(50.0))]);
    let probe = w.node("test_semitones", &[]);
    w.chain(&[tone, level, probe]);
    w.cable(half, probe, Goes::Setting("x", 12.0));
    (w.find(level).on, w.find(half).on) = (false, false);
    let heard = w.hear(tempo(400.0), probe, Start::at(Ticks(0)), 1_000);
    assert!(heard.iter().all(|x| x[0] == 0.0)); // a control moves nothing
    assert!(heard.iter().any(|x| x[1] > 0.9)); // an effect lets the sound through
}

#[test]
fn whatever_way_sound_takes_through_a_random_patch_it_is_on_time() {
    let mut seed = 1;
    let mut any = |below: usize| {
        seed = kit::engine::mix(seed, 77);
        seed as usize % below
    };
    for _ in 0..40 {
        let mut w = Write::default();
        let mut nodes = vec![click(&mut w)];
        for _ in 0..12 {
            if any(3) == 0 {
                w.track();
            }
            let node = w.node(["in", "test_late", "test_later", "level"][any(4)], &[]);
            w.find(node).on = any(4) > 0;
            for _ in 0..2 {
                w.cable(nodes[any(nodes.len())], node, Goes::Sound);
            }
            nodes.push(node);
        }
        let sound = w.hear(tempo(400.0), nodes[12], Start::at(Ticks(0)), 40_000);
        assert_eq!(clicks(&sound), wanted(400.0));
    }
}

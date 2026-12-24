use kit::*;

node! {
    id: "level", name: "Level",
    about: "Sets the volume: how loud the sound is, and where it is in stereo, between left and right.",
    takes: [sound],
    gives: Sound,
    settings: {
        level: Level(-60.0..6.0) fast      = 0.0, "How loud it is.";
        pan:   Percent(-100.0..100.0) fast = 0.0, "Left or right. It only turns the other side down.";
    }
}

pub struct State<const V: usize>;

/// What the far side is multiplied by, this far from the middle: a quarter of a cosine. Written as a sine from the other
/// end, because that's exactly 1 in the middle and exactly 0 at the end.
fn far_side<const V: usize>(away: Wide<V>) -> Wide<V> {
    let left_to_go = 1.0 - away.max(0.0).min(100.0) / 100.0;
    (left_to_go * (PI / 2.0)).sin()
}

impl<const V: usize> Node<V> for State<V> {
    type Settings<'a> = Settings<'a, V>;

    fn new(_: SampleRate) -> Self {
        State
    }

    fn run(&mut self, set: &Settings<V>, io: &mut Io<V>) {
        for i in 0..BLOCK {
            let (level, pan) = (set.level.at(i), set.pan.at(i));
            io.sound[i].left *= level * far_side(pan);
            io.sound[i].right *= level * far_side(-pan);
        }
    }
}

/// A low, loud tone, so a click has nothing to hide behind. It's at its loudest at beat 1.01, on sample 24,240.
#[cfg(test)]
fn tone(t: f64) -> f32 {
    ((t * 50.0).fract() as f32 * TAU).sin()
}

/// The furthest the sound jumps from one sample to the next. The tone by itself never goes further than 0.0066.
#[cfg(test)]
fn jump(sound: &[f32]) -> f32 {
    sound
        .windows(2)
        .fold(0.0, |most, w| most.max((w[1] - w[0]).abs()))
}

#[test]
fn in_the_middle_it_changes_nothing() {
    let heard = Try::node("level")
        .stereo(|t| [tone(t), tone(t * 31.7)])
        .play(4.0);
    for (i, (left, right)) in heard.sound.iter().zip(&heard.right).enumerate() {
        let t = i as f64 / 48_000.0;
        assert_eq!((*left, *right), (tone(t), tone(t * 31.7)));
    }
}

#[test]
fn off_is_real_silence() {
    let track = Try::node("level").wave(tone);
    let off = track.set("level", -60.0).play(1.0);
    assert!(off.sound.iter().chain(&off.right).all(|x| *x == 0.0));
    let turned_off = track.then(1.01, "level", -60.0).play(2.0);
    assert!(turned_off.sound[24_240 + 272..].iter().all(|x| *x == 0.0)); // 5 ms later, and the rest of that block
}

#[test]
fn pan_only_turns_the_other_side_down() {
    let track = Try::node("level").sound(0.5);
    for (pan, left, right) in [
        (-100.0, 1.0, 0.0),
        (-50.0, 1.0, 0.5f32.sqrt()), // 45 degrees, 3 dB down
        (50.0, 0.5f32.sqrt(), 1.0),
        (100.0, 0.0, 1.0),
    ] {
        let heard = track.set("pan", pan).play(1.0);
        for (sound, by) in [(&heard.sound, left), (&heard.right, right)] {
            if by == 0.0 || by == 1.0 {
                assert!(sound.iter().all(|x| *x == 0.5 * by), "pan {pan}");
            } else {
                assert!(sound.iter().all(|x| (x - 0.5 * by).abs() < 1e-6));
            }
        }
    }
}

/// Both are worked out here from what each should be at that sample, over a thousand times a second and past both ends.
#[test]
fn a_sound_moves_both_at_every_sample() {
    let turn = |t: f64, hz: f64| (t * hz * f64::from(TAU)).sin();
    let track = Try::node("level").stereo(move |t| [turn(t, 210.0) as f32, turn(t, 330.0) as f32]);
    let track = |id: &str, from: f32, by: f32| {
        let moved = track.set(id, from);
        moved
            .moves(id, by, move |t| turn(t, 1_100.0) as f32)
            .play(1.0)
    };
    // The kit's powers of 2 are up to 1.5e-5 off at 6 dB, where `level` stops. Read once in a block, it would be off by far more.
    // What came in, what came out, and how far it's moved by then, for every sample.
    let compare = |heard: &Heard, right: &dyn Fn(f64) -> [f64; 2], what: &str| {
        for (i, out) in heard.sound.iter().zip(&heard.right).enumerate() {
            let t = i as f64 / 48_000.0;
            let [left, other] = right(turn(t, 1_100.0));
            let wanted = [turn(t, 210.0) * left, turn(t, 330.0) * other];
            for (out, wanted) in [*out.0, *out.1].map(f64::from).into_iter().zip(wanted) {
                assert!(
                    (out - wanted).abs() < 3e-5,
                    "{what}, sample {i}: {out}, not {wanted}"
                );
            }
        }
    };
    for (from, by) in [(-6.0, 15.0), (-50.0, 21.0)] {
        let right = |moved: f64| {
            let db = (f64::from(from) + f64::from(by) * moved).min(6.0);
            [if db <= -60.0 {
                0.0
            } else {
                10f64.powf(db / 20.0)
            }; 2]
        };
        compare(
            &track("level", from, by),
            &right,
            &format!("level at {from} dB"),
        );
    }
    let right = |moved: f64| {
        let pan = (20.0 + 130.0 * moved).clamp(-100.0, 100.0);
        [pan, -pan].map(|away| (away.max(0.0) / 100.0 * f64::from(PI / 2.0)).cos())
    };
    compare(&track("pan", 20.0, 130.0), &right, "pan");
}

#[test]
fn changes_without_a_click() {
    let track = Try::node("level").wave(tone);
    // It slides over 5 ms, so this is as far as each may jump. A cut would jump by 1.
    for (id, from, to, most) in [
        ("level", 0.0, -60.0, 0.009),
        ("level", -60.0, 0.0, 0.009),
        ("pan", 0.0, -100.0, 0.011),
        ("pan", 100.0, -100.0, 0.018),
    ] {
        let heard = track.set(id, from).then(1.01, id, to).play(2.0);
        let furthest = jump(&heard.sound).max(jump(&heard.right));
        assert!(furthest < most, "{id} jumped by {furthest}");
        // It was at the tone's top, or a click could hide: halfway there, one side is already far from where it was.
        let still = track.set(id, from).play(2.0);
        let moved = (heard.sound[24_360] - still.sound[24_360]).abs();
        let moved = moved.max((heard.right[24_360] - still.right[24_360]).abs());
        assert!(moved > 0.15, "{id} hardly changed: {moved}");
    }
}

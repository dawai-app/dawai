//! What some nodes promise that `Try`, or a node file with nothing but the kit, can't look at.
use ebur128::{EbuR128, Mode};
use kit::describe::find;
use kit::engine::{Cell, Given, Row};
use kit::*;
use nodes as _;
use std::f64::consts::TAU as TURN;

/// The same noise every time, from -1 to 1.
fn noise(t: f64) -> f64 {
    let i = (t * 48_000.0).round() as u32;
    kit::engine::mix(3, i) as f64 / u32::MAX as f64 * 2.0 - 1.0
}

/// Noise that starts eight times a second and dies away.
fn noise_bursts(t: f64) -> f32 {
    (noise(t) * (-(t % 0.125) * 40.0).exp() * 0.9) as f32
}

/// A tone near the top, whose peaks mostly fall between samples, switched on and off.
fn high_bursts(t: f64) -> f32 {
    ((t * 11_000.0 * TURN).sin() * if t * 7.0 % 1.0 < 0.3 { 0.9 } else { 0.05 }) as f32
}

/// A kick on every beat, a low note under it, and hats.
fn drum_loop(t: f64) -> f32 {
    let beat = t % 0.5;
    let kick =
        (TURN * (50.0 * beat + 6.0 * (1.0 - (-beat * 30.0).exp()))).sin() * (-beat * 7.0).exp();
    let low = (t * 43.65 * TURN).sin() * 0.4;
    let hat = noise(t) * (-(t % 0.125) * 60.0).exp() * 0.25;
    (kick * 0.9 + low + hat) as f32
}

/// The highest it gets, in dB, between its samples too.
fn peak(sound: &[f32]) -> f64 {
    let mut meter = EbuR128::new(1, 48_000, Mode::TRUE_PEAK).unwrap();
    meter.add_frames_f32(sound).unwrap();
    20.0 * meter.true_peak(0).unwrap().log10()
}

#[test]
fn never_more_than_a_tenth_of_a_db_over_between_samples_either() {
    let sounds: [(&str, fn(f64) -> f32); 3] = [
        ("noise bursts", noise_bursts),
        ("11 kHz bursts", high_bursts),
        ("a drum loop", drum_loop),
    ];
    for (name, sound) in sounds {
        for push in [0.0, 6.0, 12.0] {
            let heard = Try::node("limiter").set("push", push).wave(sound).play(8.0);
            let peak = peak(&heard.sound);
            println!("{name}, pushed {push} dB: {peak:.2} dB");
            assert!(
                peak <= -0.9,
                "{name} pushed by {push} dB gets to {peak:.2} dB, and the ceiling is -1"
            );
            assert!(
                push < 12.0 || peak > -1.5,
                "{name} only gets to {peak:.2} dB: it's turned down too far"
            );
        }
    }
}

/// A note on a node by itself, block by block: `change` may change what each one is given.
fn blocks(
    id: &str,
    count: usize,
    mut each: impl FnMut(usize, &mut Io<1>, &mut Vec<Cell<'static>>),
) -> Vec<f32> {
    let def = find(id).unwrap();
    let mut runner = (def.one)(SampleRate(48_000.0));
    let given: Vec<_> = (def.settings.iter())
        .map(|s| Given::still(s.gets(Wide([s.start]))))
        .collect();
    let mut values: Vec<_> = (def.list.iter().flat_map(|list| list.each))
        .map(|s| Cell::Number(s.start))
        .collect();
    let mut sound = vec![];
    for b in 0..count {
        let mut io = Io::quiet();
        io.started = Which([b == 0]);
        io.note.held = Which::ALL;
        each(b, &mut io, &mut values);
        runner.play(
            &given,
            &[Row {
                id: 1,
                values: &values,
            }],
            &mut io,
        );
        sound.extend(io.sound.map(|x| x.left.0[0]));
    }
    sound
}

#[test]
fn a_recording_that_loads_during_a_note_waits_for_the_next() {
    let ones = Box::leak(Box::new(Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: vec![[1.0; 2]; 9600].into(),
    }));
    let ones: &'static Audio = ones;
    // It's there from block 10 on, and another note begins in block 20.
    let sound = blocks("sampler", 30, |b, io, values| {
        values[0] = Cell::Sample((b >= 10).then_some(ones));
        io.started = Which([b == 0 || b == 20]);
    });
    assert!(sound[..20 * BLOCK].iter().all(|x| *x == 0.0));
    assert!(sound[20 * BLOCK..].iter().all(|x| *x == 1.0));
    // One that goes while it plays is silent, and doesn't come back in the middle.
    let sound = blocks("sampler", 30, |b, _, values| {
        values[0] = Cell::Sample((!(10..20).contains(&b)).then_some(ones))
    });
    assert!(sound[..10 * BLOCK].iter().all(|x| *x == 1.0));
    assert!(sound[10 * BLOCK..].iter().all(|x| *x == 0.0));
}

#[test]
fn a_saw_outside_a_notes_box_carries_on_through_a_new_note() {
    let saw = |again: usize| {
        blocks("saw", 40, |b, io, _| {
            io.started = Which([b == 0 || b == again]);
            io.note.luck = Wide([if b < 20 { 0.1 } else { 0.8 }]);
        })
    };
    assert!(saw(20) == saw(99));
}

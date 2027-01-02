//! What some nodes promise that `Try`, or a node file with nothing but the kit, can't look at.
use ebur128::{EbuR128, Mode};
use kit::describe::{Def, Gives, Input, find};
#[cfg(debug_assertions)]
use kit::engine::Left;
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

/// A note on a node by itself, block by block: `each` may change what a block is given.
fn blocks(
    id: &str,
    count: usize,
    each: impl FnMut(usize, &mut Io<1>, &mut Vec<Cell<'static>>),
) -> Vec<f32> {
    blocks_set(id, count, None, each)
}

/// The same, with the first setting changed to something else from a block on.
fn blocks_set(
    id: &str,
    count: usize,
    first: Option<(usize, f32)>,
    mut each: impl FnMut(usize, &mut Io<1>, &mut Vec<Cell<'static>>),
) -> Vec<f32> {
    let def = find(id).unwrap();
    let mut runner = (def.one)(SampleRate(48_000.0));
    let start = |s: &kit::describe::Setting| {
        let set = def.test_with.iter().find(|set| set.0 == s.id);
        Given::still(s.gets(Wide([set.map_or(s.start, |set| set.1())])))
    };
    let mut given: Vec<_> = def.settings.iter().map(start).collect();
    let mut values: Vec<_> = (def.list.iter().flat_map(|list| list.each))
        .map(|s| Cell::Number(s.start))
        .collect();
    let mut sound = vec![];
    for b in 0..count {
        let mut io = Io::quiet();
        io.started = Which([b == 0]);
        io.note.held = Which::ALL;
        if let Some((_, x)) = first.filter(|(from, _)| *from == b) {
            given[0] = Given::still(def.settings[0].gets(Wide([x])));
        }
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
fn a_samplers_list_can_be_turned_while_it_sounds() {
    // A steady 1, but for its last quarter, so that anything read from elsewhere shows.
    let one = |i: usize| if i < 7200 { [1.0; 2] } else { [0.25; 2] };
    let audio: &'static Audio = Box::leak(Box::new(Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: (0..9600).map(one).collect(),
    }));
    let list = kit::describe::find("sampler")
        .unwrap()
        .list
        .as_ref()
        .unwrap();
    let place = |id| list.each.iter().position(|s| s.id == id).unwrap();
    let turned = |id, x| {
        blocks("sampler", 100, |b, _, values| {
            values[0] = Cell::Sample(Some(audio));
            if b >= 10 {
                values[place(id)] = Cell::Number(x);
            }
        })
    };
    // These get to where they're going, and take their time.
    for (id, x, there) in [
        ("trim", -24.0, 0.063),
        ("pan", 100.0, 0.0),
        ("trim", 12.0, 3.98),
    ] {
        let sound = turned(id, x);
        let far = (there - 1.0f32).abs();
        let step = sound
            .windows(2)
            .fold(0f32, |most, w| most.max((w[1] - w[0]).abs()));
        assert!(step < far / 200.0, "{id}: a step of {step}");
        assert!(
            (sound[60 * BLOCK] - there).abs() < 0.02 * far,
            "{id}: {}",
            sound[60 * BLOCK]
        );
    }
    // These wait for the next note.
    for (id, x) in [("start", 80.0), ("end", 5.0), ("backwards", 1.0)] {
        assert!(turned(id, x).iter().all(|x| *x == 1.0), "{id}");
    }
}

/// A sampler outside a Notes box, which nothing fades but itself. A note begins in each of these blocks, so many seconds into
/// itself. In the others that are named, the song jumps.
fn sampler_outside(notes: &[(usize, f64)], jumps: &[usize]) -> Vec<f32> {
    let audio: &'static Audio = Box::leak(Box::new(Audio {
        rate: 48_000.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: (0..48_000).map(|i| [loud_and_low(i); 2]).collect(),
    }));
    blocks("sampler", 100, |b, io, values| {
        values[0] = Cell::Sample(Some(audio));
        let begins = notes.iter().find(|(block, _)| *block == b);
        io.started = Which([begins.is_some()]);
        io.note.since = [begins.map_or(0.0, |note| note.1)];
        io.jumped = jumps.contains(&b);
    })
}

/// 100 Hz, at its loudest where it begins, so a click has nothing to hide behind.
fn loud_and_low(i: usize) -> f32 {
    (i as f32 / 480.0 * TAU).cos()
}

#[test]
fn outside_a_notes_box_a_sampler_fades_what_a_new_note_cuts_off() {
    // Also with notes far closer together than a fade is long.
    let notes = [
        (0, 0.0),
        (20, 0.0),
        (47, 0.0),
        (48, 0.0),
        (49, 0.0),
        (52, 0.0),
    ];
    let sound = sampler_outside(&notes, &[]);
    for (i, x) in sound.iter().enumerate() {
        // Each is whole from its first sample until the next, and then goes on for 240 samples.
        let mut wants = 0.0;
        for (n, (block, _)) in notes.iter().enumerate().filter(|(_, n)| n.0 * BLOCK <= i) {
            let cut = notes.get(n + 1).map_or(usize::MAX, |next| next.0 * BLOCK);
            let left = if i < cut {
                1.0
            } else {
                1.0 - (i - cut + 1) as f32 / 240.0
            };
            wants += loud_and_low(i - block * BLOCK) * left.max(0.0);
        }
        assert!((x - wants).abs() < 1e-4, "at {i} it's {x}, not {wants}");
    }
}

#[test]
fn outside_a_notes_box_a_sampler_fades_when_the_song_jumps_into_a_note() {
    // Where nothing begins, it plays on: a launched clip does, wherever the song goes.
    let sound = sampler_outside(&[(0, 0.0)], &[20]);
    let step = |sound: &[f32]| {
        let steps = sound.windows(2).map(|w| (w[1] - w[0]).abs());
        steps.fold(0.0, f32::max)
    };
    for (i, x) in sound.iter().enumerate() {
        assert!((x - loud_and_low(i)).abs() < 1e-4, "at {i} it's {x}");
    }
    // A held note goes on elsewhere: one fades while the other comes in, and that one is where it should be.
    for jumps in [&[20][..], &[]] {
        let sound = sampler_outside(&[(0, 0.0), (20, 0.25)], jumps);
        assert!(step(&sound) < 0.03, "{}", step(&sound));
        for i in 240..1000 {
            assert!((sound[640 + i] - loud_and_low(12_000 + i)).abs() < 1e-4);
        }
    }
    // The song starts in the middle of one.
    let sound = sampler_outside(&[(0, 0.25)], &[0]);
    for (i, x) in sound.iter().enumerate().take(1000) {
        let wants = loud_and_low(12_000 + i) * ((i + 1) as f32 / 240.0).min(1.0);
        assert!((x - wants).abs() < 1e-4, "at {i} it's {x}, not {wants}");
    }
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

#[test]
fn a_stutter_keeps_to_the_beat_while_the_tempo_changes() {
    // Steady, then slowing down for four seconds, then steady again. The sound says how many seconds have gone by.
    let bpm = |b: usize| 140.0 - (b as f64 - 1000.0).clamp(0.0, 6000.0) / 100.0;
    let mut beats = vec![]; // each sample's
    let sound = blocks("stutter", 10_000, |b, io, _| {
        let each = bpm(b) / 60.0 / 48_000.0;
        let beat = beats.last().map_or(0.0, |last| last + each);
        io.song = Clock { beat: [beat], each };
        beats.extend((0..BLOCK).map(|i| beat + each * i as f64));
        io.sound = std::array::from_fn(|i| Stereo::both(Wide([(b * BLOCK + i) as f32 / 48_000.0])));
    });
    let mut checked = 0;
    for quarter in 1.. {
        // Where a repeat is due, and 5 ms into it, once the step there is smoothed over.
        let due = beats.partition_point(|beat| *beat < quarter as f64 / 4.0 - 1e-9);
        let Some(heard) = sound.get(due + 240) else {
            break;
        };
        let into = heard * 48_000.0;
        assert!(
            (into - 240.0).abs() < 1.1,
            "at beat {} it's {into} samples into its slice",
            quarter as f64 / 4.0
        );
        checked += 1;
    }
    assert!(checked > 40);
}

#[test]
fn a_stutter_catches_new_sound_when_the_song_jumps() {
    // Held all along, with the song going back to its start after 1,000 blocks.
    let sound = blocks("stutter", 2_000, |b, io, _| {
        let each = 90.0 / 60.0 / 48_000.0;
        io.jumped = b == 0 || b == 1_000;
        io.song = Clock {
            beat: [(b % 1_000 * BLOCK) as f64 * each],
            each,
        };
        io.sound = std::array::from_fn(|i| Stereo::both(Wide([(b * BLOCK + i) as f32])));
    });
    // A quarter of a beat is 8,000 samples. After the jump that much comes as it is, and then again.
    let jump = 1_000 * BLOCK;
    for i in 240..8_000 {
        assert_eq!(sound[8_000 + i], i as f32);
        assert_eq!(sound[jump + i], (jump + i) as f32);
        assert_eq!(sound[jump + 8_000 + i], (jump + i) as f32);
    }
}

#[test]
fn a_stutter_never_clicks_when_the_song_jumps() {
    // A low tone that carries on through the jump, which comes at different moments of a repeat.
    let tone = |i: usize| (i as f64 / 48_000.0 * 97.0 * TURN).sin() as f32;
    let mut most = [0f32; 2];
    for jump in 400..440 {
        // Held all along, or let go as it jumps.
        for (let_go, most) in [None, Some((jump, 0.0))].into_iter().zip(&mut most) {
            let sound = blocks_set("stutter", 600, let_go, |b, io, _| {
                let each = 120.0 / 60.0 / 48_000.0;
                io.jumped = b == 0 || b == jump;
                let block = if b < jump { b } else { b - jump };
                io.song = Clock {
                    beat: [(block * BLOCK) as f64 * each],
                    each,
                };
                io.sound = std::array::from_fn(|i| Stereo::both(Wide([tone(b * BLOCK + i)])));
            });
            let step = |w: &[f32]| (w[1] - w[0]).abs();
            *most = sound.windows(2).map(step).fold(*most, f32::max);
        }
    }
    // The tone alone gets to 0.0127, and a step of its whole height smoothed over 3 ms adds 0.028.
    assert!(most.iter().all(|most| *most < 0.042), "{most:?}");
}

#[test]
fn a_stutter_repeats_what_it_has_when_the_song_stands_still() {
    let sound = blocks("stutter", 20_000, |b, io, _| {
        io.song.each = 0.0;
        io.sound = std::array::from_fn(|i| Stereo::both(Wide([(b * BLOCK + i) as f32])));
    });
    let longest = 12 * 48_000;
    assert!((240..60_000).all(|i| sound[longest + i] == i as f32));
}

/// The LFO's own test plays it for a minute.
#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn an_lfo_never_drifts_in_full() {
    let lfo = Try::node("lfo").set("cycle", 4.0);
    let long = lfo.play(1200.0).control; // ten minutes
    assert_near(*long.last().unwrap(), 0.0);
}

/// A sound that dies away never gets to 0 by itself, and some processors take up to 15 times as long for numbers that small
/// (#2404). So each node that takes sound has to put them away, a new one too. What it gives doesn't tell: an echo with its
/// tone all the way up gave exactly 0 and still cost 5 times as much. So this also asks what its lines and filters held at
/// the end. It can't see numbers that a node keeps itself.
///
/// What comes in is already very quiet, or this would have to wait for minutes.
#[test]
#[cfg(debug_assertions)]
fn a_sound_that_dies_away_leaves_nothing_behind() {
    let takes_sound = |def: &&Def| def.takes(Input::Sound) && def.gives == Gives::Sound;
    let nodes = kit::describe::nodes().into_iter().filter(takes_sound);
    let with = [
        ("echo", "tone", 20_000.0),
        ("drive", "tone", 3000.0),
        ("phaser", "feedback", 50.0),
    ];
    // Whether a filter gets stuck on its way to 0 or happens to get there is down to rounding, so each of these has a few goes.
    let with = with.into_iter().flat_map(|(id, setting, x)| {
        [1.0, 1.3, 1.7, 2.3, 2.9].map(|loud| {
            let name = format!("{id} with {setting} {x}, {loud} times as loud");
            (name, Try::node(id).set(setting, x), loud)
        })
    });
    let as_it_comes = nodes.map(|def| {
        let node = Try::node(def.id);
        let node = match def.id {
            "stutter" => node.set("hold", false), // or it plays what it caught for ever
            _ => node,
        };
        (def.id.to_string(), node, 1.0)
    });
    let (mut silent, mut looked_into) = (vec![], 0);
    for (name, node, loud) in with.chain(as_it_comes) {
        let quiet = |t: f64| {
            if t < 0.1 {
                noise(t) as f32 * loud * 1e-15
            } else {
                0.0
            }
        };
        // A room takes 3 s to fade by the 100 dB from there to 1e-20.
        let heard = node.wave(quiet).play(12.0);
        let left = Left::take();
        assert_eq!(left.held, 0, "{name}: of {} that it had", left.done);
        looked_into += left.done;

        let all = || heard.sound.iter().zip(&heard.right);
        let sounds = |x: &(&f32, &f32)| *x != (&0.0, &0.0);
        assert_eq!(all().skip(5 * 48_000).find(sounds), None, "{name}");
        if all().find(sounds).is_none() {
            silent.push(name);
        }
    }
    assert_eq!(silent, ["gate"], "these gave nothing at all");
    assert!(looked_into > 30, "{looked_into}");
}

//! The song starts partway through a held note, or goes back there: the rest of the note plays, and not its beginning again.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use kit::describe::{Unit, find};
use std::sync::Arc;
use time::*;

/// How many samples the recording has. Each says how far in it is, so a sound can say what it plays.
const LONG: usize = 400_000;

/// A sampler that plays that recording, an A3, at its own speed for its own key.
fn sampler(w: &mut Write, in_box: bool) -> NodeId {
    let sound = (0..LONG).map(|i| [i as f32 / LONG as f32, 1.0]).collect();
    let audio = kit::Audio {
        rate: 48_000.0,
        root: 57.0,
        beats: None,
        loops: None,
        sound,
    };
    let notes = in_box.then(|| w.notes_box(&[("release", Set::Still(1.0))]));
    let node = match notes {
        Some(notes) => w.inside(notes, "sampler", &[]),
        None => w.node("sampler", &[]),
    };
    let audio = Arc::new(audio);
    let list = find("sampler").unwrap().list.as_ref().unwrap();
    let values = list.each.iter().map(|s| match s.unit {
        Unit::Sample => EntryValue::Sample(Some(audio.clone())),
        _ => EntryValue::Number(s.start),
    });
    let values = values.collect();
    w.find(node).list.push(Entry { id: 1, values });
    let Some(notes) = notes else {
        return node;
    };
    w.chain(&[node, notes]);
    notes
}

/// How many samples into the recording each sample of the sound is.
fn place(x: [f32; 2]) -> f32 {
    x[0] * LONG as f32
}

fn at(at: i64) -> Start {
    Start {
        at: Ticks(at),
        round: None,
    }
}

/// Speeding up from one tempo to another between two ticks.
fn faster() -> TimeMap {
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = |at, bpm, glides| TempoChange {
        at: Ticks(at),
        bpm,
        glides,
    };
    let tempos = [
        tempo(0, 90.0, false),
        tempo(2_000, 100.0, true),
        tempo(4_000, 170.0, false),
    ];
    TimeMap::new(&[signature], &tempos).unwrap()
}

#[test]
fn a_recording_goes_on_where_it_would_be() {
    goes_on(&[60]);
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn a_recording_goes_on_where_it_would_be_in_full() {
    goes_on(&[57, 60, 45]);
}

fn goes_on(keys: &[u8]) {
    for (which, map) in [tempo(120.0), tempo(93.7), faster()]
        .into_iter()
        .enumerate()
    {
        for &key in keys {
            let play = |start| {
                let mut w = Write::default();
                let notes = sampler(&mut w, true);
                w.plays(once([note(500, 6_000, key, 127)]));
                w.hear(map.clone(), notes, start, 220_000)
            };
            let whole = play(at(0));
            for from in [501, 1_777, 3_100, 4_900] {
                let rest = play(at(from));
                let first = (map.seconds(Ticks(from)).0 * 48_000.0).round() as usize;
                // It comes in from silence over 5 ms.
                assert!(rest[0][1] < 0.01 && rest[238][1] < 0.9999);
                let steps = rest[..300].windows(2).map(|w| (w[1][1] - w[0][1]).abs());
                assert!(steps.fold(0.0, f32::max) < 1.5 / 240.0);
                for i in (300..220_000 - first).step_by(97) {
                    let (a, b) = (place(rest[i]), place(whole[first + i]));
                    if whole[first + i][1] < 0.999 || rest[i][1] < 0.999 {
                        continue; // it's let go
                    }
                    assert!(
                        (a - b).abs() < 3.0,
                        "map {which}, key {key}, {from}, {i}: {a}, not {b}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_loop_over_the_song_goes_back_into_the_middle_of_it() {
    let mut w = Write::default();
    let notes = sampler(&mut w, true);
    w.plays(once([note(500, 6_000, 57, 127)]));
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(1_500), Ticks(3_000))),
    };
    let heard = w.hear(tempo(120.0), notes, start, 200_000);
    // It begins at 12,500 and goes back at 75,000, to 25,000 samples in, and then every 37,500.
    near(place(heard[74_000]), 61_500.0, 3.0);
    for time in 0..3 {
        let back = 75_000 + time * 37_500;
        for i in [400, 10_000, 37_000] {
            near(place(heard[back + i]), (25_000 + i) as f32, 3.0);
        }
    }
}

#[test]
fn a_clip_that_is_trimmed_into_a_note_plays_the_rest_of_it() {
    let mut w = Write::default();
    let notes = sampler(&mut w, true);
    // The clip begins at 960 with what was written 700 ticks into it. One note is over by then, and one is still held.
    w.plays(vec![Pattern {
        counts: Clock::Song,
        from: Ticks(960),
        to: Some(Ticks(1_960)),
        round: Ticks(5_000),
        into: Ticks(700),
        notes: [note(0, 600, 57, 127), note(100, 1_000, 57, 127)].into(),
    }]);
    let heard = w.hear(tempo(120.0), notes, at(0), 48_000);
    assert!(heard[..24_000].iter().all(|x| *x == [0.0; 2]));
    // 600 ticks in, for 400 more.
    for i in [400, 5_000, 9_900] {
        near(place(heard[24_000 + i]), (15_000 + i) as f32, 3.0);
        near(heard[24_000 + i][1], 1.0, 1e-4);
    }
    assert_eq!(heard[34_200], [0.0; 2]);
}

#[test]
fn both_envelopes_are_where_they_would_be() {
    // The box's own is heard on the right, and one in the box moves what's on the left.
    let still = Set::Still;
    let shape = |sustain| {
        [
            ("attack", still(300.0)),
            ("decay", still(900.0)),
            ("sustain", still(sustain)),
        ]
    };
    let play = |start| {
        let mut w = Write::default();
        let notes = w.notes_box(&shape(40.0));
        let on = [("on", still(1.0))];
        let count = w.inside(notes, "test_count_up", &on);
        let probe = w.inside(notes, "test_semitones", &[]);
        let envelope = w.inside(notes, "envelope", &shape(20.0));
        w.chain(&[count, probe, notes]);
        w.cable(envelope, probe, Goes::Setting("x", 40.0));
        w.plays(once([note(0, 5_000, 60, 127)]));
        w.hear(tempo(120.0), notes, start, 100_000)
    };
    let whole = play(at(0));
    for from in [200, 576, 700, 1_500, 3_500] {
        let rest = play(at(from));
        let first = from as usize * 25;
        for i in (300..80_000).filter(|i| first + i < 100_000).step_by(31) {
            near(rest[i][0], whole[first + i][0], 0.03);
            near(rest[i][1], whole[first + i][1], 2e-3);
        }
    }
}

#[test]
fn an_ordinary_note_is_never_partway() {
    // It starts just where the song does, or where a loop goes back to: the box's attack is as short as ever.
    let mut w = Write::default();
    let notes = sampler(&mut w, true);
    w.plays(once([note(960, 400, 57, 127)]));
    let start = Start {
        at: Ticks(960),
        round: Some((Ticks(960), Ticks(1_960))),
    };
    let heard = w.hear(tempo(120.0), notes, start, 60_000);
    for first in [0, 25_000, 50_000] {
        assert_eq!(heard[first + 5], [5.0 / LONG as f32, 1.0]);
    }
}

#[test]
fn outside_a_box_it_plays_the_rest_too() {
    let mut w = Write::default();
    let node = sampler(&mut w, false);
    w.plays(once([note(500, 6_000, 57, 127)]));
    let heard = w.hear(tempo(120.0), node, at(1_500), 20_000);
    for i in [300, 1_000, 19_000] {
        near(place(heard[i]), (25_000 + i) as f32, 3.0);
    }
    // No box fades it in, so it does so itself, over 5 ms.
    let step = |heard: &[[f32; 2]]| {
        let steps = heard.windows(2).map(|w| (w[1][1] - w[0][1]).abs());
        steps.fold(0.0, f32::max)
    };
    assert!(heard[0][1] < 0.01 && step(&heard) < 1.5 / 240.0);
    // And where a loop over the song goes back into the middle of it, one fades while the other comes in.
    let mut w = Write::default();
    let node = sampler(&mut w, false);
    w.plays(once([note(500, 6_000, 57, 127)]));
    let start = Start {
        at: Ticks(1_500),
        round: Some((Ticks(1_500), Ticks(3_000))),
    };
    let heard = w.hear(tempo(120.0), node, start, 60_000);
    assert!(step(&heard) < 1.5 / 240.0, "{}", step(&heard));
    // Outside a box a note begins with its block, so up to 32 samples early.
    near(place(heard[37_500 + 300]), 25_316.0, 19.0);
}

/// The middle of each eighth of a beat, for two beats, in ticks.
fn eighths() -> impl Iterator<Item = i64> {
    (0..16).map(|count| count * 120 + 60)
}

#[test]
fn a_random_number_for_a_count_is_the_same_wherever_the_song_starts() {
    // 481 and 1,003 are in the middle of a block, counted from the song's start.
    let hear = |rate: u32, start: i64, another: bool| {
        let mut w = Write::default();
        if another {
            w.node("test_counts", &[]);
        }
        let node = w.node("test_counts", &[]);
        let sample = |tick: i64| ((tick - start) as f64 * rate as f64 / 1_920.0) as usize;
        let sound = hear_at(rate, w.plan(tempo(120.0), node), at(start), sample(1_920));
        let heard = eighths().filter(|tick| *tick > start);
        heard.map(|tick| sound[sample(tick)]).collect::<Vec<_>>()
    };
    let whole = hear(48_000, 0, false);
    assert_eq!(whole.len(), 16);
    for (i, x) in whole.iter().enumerate() {
        assert!(!whole[..i].contains(x), "{whole:?}");
    }
    for (rate, start) in [
        (48_000, 481),
        (48_000, 1_003),
        (44_100, 481),
        (96_000, 1_003),
    ] {
        let part = hear(rate, start, false);
        assert!(part.len() > 6);
        let same = &whole[whole.len() - part.len()..];
        assert_eq!(part, same, "at {rate}, from tick {start}");
    }
    let other = hear(48_000, 0, true);
    assert!(whole.iter().zip(&other).all(|(a, b)| a != b));
}

#[test]
fn a_note_that_starts_partway_has_the_random_numbers_it_has_when_whole() {
    // The note begins at tick 100. What's heard is at the same ticks, wherever the song starts.
    let hear = |start: i64, key: u8, second: bool| {
        let mut w = Write::default();
        let notes = w.notes_box(&[]);
        let nodes = ["test_counts"; 2].map(|is| w.inside(notes, is, &[]));
        w.chain(&[nodes[second as usize], notes]);
        w.plays(once([note(100, 1_800, key, 127)]));
        let sound = w.hear(
            tempo(120.0),
            notes,
            at(start),
            (1_920 - start as usize) * 25,
        );
        // An eighth of the song changes 60 ticks from here, and one of the note 20 ticks from here.
        let heard = eighths().filter(|tick| *tick > start.max(100) + 20);
        heard
            .map(|tick| sound[(tick - start) as usize * 25])
            .collect::<Vec<_>>()
    };
    let whole = hear(0, 60, false);
    assert_eq!(whole.len(), 15);
    for (i, x) in whole.iter().enumerate() {
        let before = &whole[..i];
        assert!(before.iter().all(|y| y[0] != x[0] && y[1] != x[1]));
    }
    for start in [481, 1_003] {
        let part = hear(start, 60, false);
        assert!(part.len() > 6);
        assert_eq!(part, whole[whole.len() - part.len()..], "from tick {start}");
    }
    for other in [hear(0, 61, false), hear(0, 60, true)] {
        assert!((0..15).all(|i| whole[i][0] != other[i][0] && whole[i][1] != other[i][1]));
    }
}

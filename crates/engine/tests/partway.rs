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
    for i in [0, 100, 19_000] {
        near(place(heard[i]), (25_000 + i) as f32, 3.0);
    }
}

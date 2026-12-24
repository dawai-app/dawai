//! Notes reach nodes: each begins on its sample, and none hears another.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use kit::Try;
use kit::describe::{Unit, find};
use std::sync::Arc;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// Where the first note of many tests begins: tick 41 is sample 1,025, one into a block.
const AT: i64 = 41;
const ON: usize = 1_025;

/// Where notes begin, and how many at once.
fn pings(sound: &[[f32; 2]]) -> Vec<(usize, usize)> {
    let these = sound.iter().enumerate().filter(|(_, x)| x[0].abs() > 0.5);
    these
        .map(|(i, x)| (i - 10, x[0].round() as usize))
        .collect()
}

#[test]
fn every_note_is_heard_once_on_its_sample_and_on_every_loop() {
    // A clip that goes round inside a loop over the song, which begins hours in, at tempos where nothing is whole.
    let hours = 40_000 * 960;
    for (bpm, from, long) in [(133.7, 13, 3_001), (97.31, hours, 2_111), (240.0, 7, 960)] {
        let round = 701;
        let at = [0, 1, 9, 333, 334, 700];
        let mut w = Write::default();
        let set = [("voices", Set::Still(64.0)), ("release", Set::Still(1.0))];
        let notes = w.notes_box(&set);
        let ping = w.inside(notes, "test_ping", &[]);
        w.chain(&[ping, notes]);
        w.plays(vec![Pattern {
            counts: Clock::Song,
            from: Ticks(from),
            to: None,
            round: Ticks(round),
            into: Ticks(0),
            notes: at.map(|at| note(at, 40, 60, 100)).into(),
        }]);
        let start = Start {
            at: Ticks(from),
            round: Some((Ticks(from), Ticks(from + long))),
        };
        let sound = w.hear(tempo(bpm), notes, start, 40 * 48_000);
        let each = pings(&sound).into_iter();
        let heard: Vec<_> = each.flat_map(|(at, count)| vec![at; count]).collect();
        let mut wanted = (0..).flat_map(|time| {
            let ticks = (0..long).filter(move |tick| at.contains(&(tick % round)));
            ticks.map(move |tick| (time * long + tick) as f64 / 960.0 * 60.0 / bpm * 48_000.0)
        });
        assert!(heard.len() > 150, "{}", heard.len());
        for heard in heard {
            let out = heard as f64 - wanted.next().unwrap();
            assert!(out.abs() <= 1.5, "at {bpm}, a note was {out} samples out");
        }
        let next = wanted.next().unwrap() + 12.0;
        assert!(next > sound.len() as f64, "one was lost at the end");
    }
}

#[test]
fn a_node_hears_from_the_box_what_try_gives_it() {
    let one = once([note(AT, 480, 57, 100)]);
    let real = play(&[], &[("test_told", &[])], one, START, 14_000);
    let tried = Try::node("test_told").note(57.0, 0.5).play(1.0);
    assert!(real[..ON].iter().all(|x| *x == [0.0; 2]));
    // Until the box fades it, once it's let go.
    for i in 5..12_000 {
        near(real[ON + i][0], tried.sound[i], 1e-5);
        assert_eq!(real[ON + i][1], tried.right[i], "at {i}");
    }
    assert!(real[ON + 12_000..][..32].iter().all(|x| x[1] < 0.99));
}

fn recording() -> kit::Audio {
    let sample = |i: usize| (i as f32 * 0.031).sin() * (1.0 - i as f32 / 30_000.0);
    kit::Audio {
        rate: 44_100.0,
        root: 60.0,
        beats: None,
        loops: None,
        sound: (0..30_000).map(|i| [sample(i), -sample(i)]).collect(),
    }
}

#[test]
fn the_real_sampler_sounds_as_it_does_in_try() {
    let sampler = Try::node("sampler").recording(recording());
    let audio = Arc::new(recording());
    for (key, at) in [(48, AT), (67, 200), (60, 201)] {
        let mut w = Write::default();
        let notes = w.notes_box(&[]);
        let node = w.inside(notes, "sampler", &[]);
        let list = find("sampler").unwrap().list.as_ref().unwrap();
        let values = list.each.iter().map(|s| match s.unit {
            Unit::Sample => EntryValue::Sample(Some(audio.clone())),
            _ => EntryValue::Number(s.start),
        });
        let values = values.collect();
        w.find(node).list.push(Entry { id: 1, values });
        w.chain(&[node, notes]);
        w.plays(once([note(at, 960, key, 100)]));
        let real = w.hear(tempo(120.0), notes, START, 30_000);
        let tried = sampler.note(key as f32, 1.0).play(1.0);
        for i in 5..20_000 {
            let x = real[at as usize * 25 + i];
            assert_eq!(x, [tried.sound[i], tried.right[i]], "{key} at {i}");
        }
    }
}

/// A saw through a filter that an envelope opens in each voice, with the box's own envelope on top.
fn synth(notes: &[Note], voices: f32) -> Vec<[f32; 2]> {
    let mut w = Write::default();
    let still = Set::Still;
    let set = [
        ("voices", still(voices)),
        ("sustain", still(60.0)),
        ("release", still(90.0)),
        ("velocity", still(100.0)),
    ];
    let notes_box = w.notes_box(&set);
    let saw = w.inside(notes_box, "saw", &[]);
    let cutoff = curve(&[(0, 300.0), (4_000, 900.0)], Then::Line);
    let filter = w.inside(notes_box, "filter", &[("cutoff", cutoff)]);
    let opens = w.inside(notes_box, "envelope", &[]);
    let lfo = w.inside(notes_box, "lfo", &[("cycle", still(0.7))]);
    w.chain(&[saw, filter, notes_box]);
    w.cable(opens, filter, Goes::Setting("cutoff", 30.0));
    w.cable(lfo, saw, Goes::Setting("tune", 0.4));
    w.plays(once(notes.iter().copied()));
    w.hear(tempo(120.0), notes_box, START, 60_000)
}

#[test]
fn one_note_never_changes_another() {
    let mine = note(501, 700, 52, 90);
    let other = |i: i64| {
        note(
            100 + i * 97,
            150 + i * 60,
            40 + i as u8 * 3,
            60 + i as u8 * 4,
        )
    };
    let others: Vec<_> = (0..14).map(other).collect();
    let alone = synth(&[mine], 24.0);
    let all = synth(&[&others[..], &[mine]].concat(), 24.0);
    let rest = synth(&others, 24.0);
    assert!(alone.iter().any(|x| x[0].abs() > 0.05));
    for (i, x) in alone.iter().enumerate() {
        for side in 0..2 {
            near(all[i][side] - rest[i][side], x[side], 3e-6);
        }
    }
}

#[test]
fn a_note_sounds_the_same_whatever_its_voice_played_before() {
    let mine = note(1_700, 500, 52, 90);
    // Four voices and eight or more to spare, so that every one of them has been used many times.
    let before = (0..60).map(|i| note(i * 20, 17, 30 + i as u8, 127));
    let before: Vec<_> = before.collect();
    let alone = synth(&[mine], 4.0);
    let after = synth(&[&before[..], &[mine]].concat(), 4.0);
    let from = 1_700 * 25;
    assert!(after[..from].iter().any(|x| x[0].abs() > 0.05));
    assert!(alone[from..] == after[from..], "it wasn't the same");
}

#[test]
fn a_chord_can_be_wider_than_eight() {
    let keys = once((0..20).map(|i| note(AT, 300, 40 + i, 127)));
    let set = [("voices", Set::Still(20.0))];
    let heard = play(&set, &[("test_ping", &[])], keys, START, 9_000);
    assert_eq!(pings(&heard), [(ON, 20)]);
}

#[test]
fn a_voice_that_is_taken_fades_in_5_ms_and_the_new_note_is_on_time() {
    // Each voice gives 1 on the right, so how much of each is left can be read off.
    let on = [("on", Set::Still(1.0))];
    let one = [("voices", Set::Still(1.0))];
    for at in 400..432 {
        let two = once([note(0, 2_000, 60, 127), note(at, 2_000, 62, 127)]);
        let heard = play(&one, &[("test_count_up", &on)], two, START, 24_000);
        let new = at as usize * 25;
        assert_eq!(heard[new - 1][1], 1.0);
        // The new note rises within 5 samples. The old one falls for 240, and may begin to up to a block late.
        for i in 5..240 {
            let left = heard[new + i][1] - 1.0;
            let should = 1.0 - (i + 1) as f32 / 240.0;
            let late = left - should;
            assert!((-0.001..0.134).contains(&late), "{left} at {i}");
        }
        assert_eq!(
            heard[new + 272],
            [273.0, 1.0],
            "it didn't begin at its start"
        );
        let steps = heard[new + 6..]
            .windows(2)
            .map(|w| (w[1][1] - w[0][1]).abs());
        assert!(steps.fold(0.0, f32::max) < 1.05 / 240.0);
    }
}

#[test]
fn more_notes_than_can_fade_are_still_all_on_time() {
    let fast = once((0..60).map(|i| note(100 + i, 900, 30 + i as u8, 127)));
    let one = [("voices", Set::Still(1.0))];
    let heard = play(&one, &[("test_ping", &[])], fast, START, 9_000);
    let wanted: Vec<_> = (0..60).map(|i| (2_500 + i * 25, 1)).collect();
    assert_eq!(pings(&heard), wanted);
}

#[test]
fn a_soft_note_is_softer_and_makes_room_first() {
    let on = [("on", Set::Still(1.0))];
    let set = [
        ("voices", Set::Still(2.0)),
        ("velocity", Set::Still(100.0)),
        ("release", Set::Still(400.0)),
    ];
    let heard = |notes: &[Note]| {
        let notes = once(notes.iter().copied());
        play(&set, &[("test_count_up", &on)], notes, START, 24_000)
    };
    // Both are let go together, and then a third begins.
    let loud = note(0, 400, 60, 127);
    let soft = note(8, 392, 62, 40);
    let third = note(480, 400, 64, 127);
    let (all, alone) = (heard(&[loud, soft, third]), heard(&[loud]));
    near(all[9_000][1], 1.0 + (40.0_f32 / 127.0).powi(2), 1e-5);
    for i in 12_300..18_000 {
        assert!(alone[i][1] > 0.02);
        near(all[i][1], 1.0 + alone[i][1], 1e-5);
    }
}

#[test]
fn a_sustain_that_moves_is_smooth() {
    let on = [("on", Set::Still(1.0))];
    let down = curve(&[(0, 100.0), (960, 0.0)], Then::Line);
    let set = [("sustain", down), ("decay", Set::Still(5.0))];
    let one = once([note(0, 960, 60, 127)]);
    let heard = play(&set, &[("test_count_up", &on)], one, START, 24_000);
    near(heard[12_000][1], 0.5, 2e-3);
    let steps = heard[1_000..23_000]
        .windows(2)
        .map(|w| (w[1][1] - w[0][1]).abs());
    let most = steps.fold(0.0, f32::max);
    assert!(most < 1.2 / 24_000.0, "it jumped by {most}");
}

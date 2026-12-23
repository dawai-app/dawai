//! Notes that slide into each other, or take each other's place.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

const MONO: f32 = 1.0;
const LEGATO: f32 = 2.0;

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// These notes through a node that gives its pitch on the left, and how long its voice has played on the right.
fn keys(set: &[(&'static str, Set)], notes: &[Note], start: Start) -> Vec<[f32; 2]> {
    let notes = once(notes.iter().copied());
    play(set, &[("test_key", &[])], notes, start, 60_000)
}

#[test]
fn in_mono_a_new_note_takes_the_old_one_and_nothing_comes_back() {
    let set = [("play", still(MONO)), ("release", still(1.0))];
    let two = [note(0, 1_600, 60, 127), note(401, 400, 67, 127)];
    let heard = keys(&set, &two, START);
    assert_eq!(heard[10_000][0], 60.0);
    // 5 ms later there's only the new one, which began afresh on its sample.
    let new = 401 * 25;
    assert_eq!(heard[new + 300], [67.0, 301.0]);
    assert_eq!(heard[801 * 25 - 1][0], 67.0);
    assert!(heard[801 * 25 + 100..].iter().all(|x| *x == [0.0; 2]));
}

#[test]
fn in_legato_notes_that_overlap_are_one_sound() {
    let set = [("play", still(LEGATO)), ("velocity", still(100.0))];
    // The second is softer, and is over while the first is still held.
    let two = [note(0, 1_600, 60, 127), note(401, 400, 67, 64)];
    let heard = keys(&set, &two, START);
    let soft = (64.0_f32 / 127.0).powi(2);
    let told = |i: usize, key: f32, loud: f32| {
        near(heard[i][0], key * loud, 1e-3);
        // Its voice has played from the very start.
        near(heard[i][1], (i + 1) as f32 * loud, 0.01);
    };
    told(10_000, 60.0, 1.0);
    told(401 * 25 + 300, 67.0, soft);
    told(20_000, 67.0, soft);
    // Back to the first, with its pitch and its velocity.
    told(801 * 25 + 300, 60.0, 1.0);
    told(39_990, 60.0, 1.0);
    // Its loudness slides over 5 ms.
    let loud = |i: usize| heard[i][1] / (i + 1) as f32;
    let steps = (9_000..39_000).map(|i| (loud(i + 1) - loud(i)).abs());
    assert!(steps.fold(0.0, f32::max) < 1.1 / 240.0);
}

#[test]
fn an_envelope_goes_on_through_a_legato_line() {
    let set = [
        ("play", still(LEGATO)),
        ("attack", still(100.0)),
        ("sustain", still(50.0)),
    ];
    let on = [("on", still(1.0))];
    let sound = |notes: &[Note]| {
        let notes = once(notes.iter().copied());
        play(&set, &[("test_count_up", &on)], notes, START, 60_000)
    };
    let line = [
        note(0, 500, 60, 127),
        note(100, 500, 62, 127),
        note(350, 900, 64, 127),
        note(1_249, 351, 65, 127),
    ];
    assert!(sound(&line) == sound(&[note(0, 1_600, 60, 127)]));
}

#[test]
fn a_plucked_line_written_end_to_end_is_heard_on_every_round() {
    // The sound of each is over long before its end, so one that slid on would be silent.
    let pattern = Pattern {
        from: Ticks(0),
        to: None,
        round: Ticks(960),
        into: Ticks(0),
        notes: [0, 240, 480, 720].map(|at| note(at, 240, 60, 127)).into(),
    };
    let set = [("play", still(LEGATO))];
    let heard = play(&set, &[("test_ping", &[])], vec![pattern], START, 100_000);
    let wants: Vec<_> = (0..17).map(|i| i * 6_000 + 10).collect();
    assert_eq!(clicks(&heard), wants);
}

#[test]
fn two_that_begin_together_in_legato_are_the_last_one() {
    let set = [("play", still(LEGATO)), ("glide", still(100.0))];
    let both = [note(AT, 400, 60, 127), note(AT, 400, 67, 127)];
    let heard = keys(&set, &both, START);
    let on = AT as usize * 25;
    assert!((5..9_000).all(|i| heard[on + i] == [67.0, (i + 1) as f32]));
}

const AT: i64 = 41;

#[test]
fn a_glide_is_a_straight_line_that_arrives_when_it_says() {
    // 100 ms is 4,800 samples. The notes begin 401 ticks apart.
    for (how, long) in [(MONO, 300), (MONO, 1_600), (LEGATO, 1_600)] {
        for glide in [100.0, 0.1] {
            let set = [("play", still(how)), ("glide", still(glide))];
            let two = [note(0, long, 60, 127), note(401, 800, 48, 127)];
            let heard = keys(&set, &two, START);
            // The first one has nothing to glide from.
            assert!((5..7_000).all(|i| heard[i][0] == 60.0));
            let new = 401 * 25;
            for i in 300..10_000 {
                let gone = if glide > 1.0 {
                    (i as f32 / 4_800.0).min(1.0)
                } else {
                    1.0
                };
                // In Legato it begins at the voice's next block.
                near(
                    heard[new + i][0],
                    60.0 - 12.0 * gone,
                    32.0 / 4_800.0 * 12.0 + 1e-3,
                );
            }
            assert_eq!(heard[new + 4_840][0], 48.0);
        }
    }
}

#[test]
fn a_chord_glides_from_the_last_note_together() {
    let set = [("glide", still(100.0)), ("release", still(1.0))];
    let notes = [
        note(0, 300, 60, 127),
        note(400, 800, 48, 127),
        note(400, 800, 72, 127),
    ];
    let heard = keys(&set, &notes, START);
    // One goes down as the other goes up, so together they stay where they are.
    let mut one = heard[10_005..19_000].iter();
    assert!(one.all(|x| (x[0] - 120.0).abs() < 1e-3));
    let alone = keys(&set, &notes[..2], START);
    near(alone[10_000 + 2_400][0], 54.0, 0.01);
}

#[test]
fn nothing_glides_after_the_song_goes_back() {
    let set = [("glide", still(200.0)), ("release", still(1.0))];
    let notes = [note(100, 300, 60, 127), note(500, 400, 48, 127)];
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(100), Ticks(1_000))),
    };
    let heard = keys(&set, &notes, start);
    // It goes back at 25,000, right onto the first note.
    for on in [2_500, 25_000, 47_500] {
        assert!((5..7_000).all(|i| heard[on + i][0] == 60.0));
    }
    near(heard[500 * 25 + 4_800][0], 54.0, 0.01);
    // Starting partway through a held note, that one has done its glide.
    let partway = keys(&set, &notes, Start::at(Ticks(510)));
    assert!((300..9_000).all(|i| partway[i][0] == 48.0));
}

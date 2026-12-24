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
    // Not before it begins, though that's partway through a block.
    told(401 * 25 - 1, 60.0, 1.0);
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
        counts: Clock::Song,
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
    // With nothing before it, a chord doesn't glide, from its own notes either.
    let first = keys(&set, &[note(0, 800, 48, 127), note(0, 800, 72, 127)], START);
    assert!(first[5..19_000].iter().all(|x| x[0] == 120.0));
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

#[test]
fn a_glide_that_is_caught_on_its_way_goes_on_from_there() {
    for how in [MONO, LEGATO] {
        let set = [("play", still(how)), ("glide", still(100.0))];
        // The third begins 2,400 samples after the second: halfway.
        let three = [
            note(0, 1_600, 60, 127),
            note(401, 1_100, 72, 127),
            note(497, 900, 60, 127),
        ];
        let heard = keys(&set, &three, START);
        for i in 300..4_700 {
            let wants = 66.0 - 6.0 * i as f32 / 4_800.0;
            near(heard[497 * 25 + i][0], wants, 0.17);
        }
    }
}

#[test]
fn loudness_caught_on_its_way_goes_on_from_there() {
    let set = [("play", still(LEGATO)), ("velocity", still(100.0))];
    // 100 samples apart, and each change takes 240.
    let three = [
        note(0, 1_600, 60, 127),
        note(401, 1_100, 60, 20),
        note(405, 900, 60, 127),
    ];
    let heard = keys(&set, &three, START);
    let loud: Vec<_> = (9_000..12_000)
        .map(|i| heard[i][1] / (i + 1) as f32)
        .collect();
    let steps = loud.windows(2).map(|w| (w[1] - w[0]).abs());
    assert!(steps.fold(0.0, f32::max) < 1.1 / 240.0);
    assert!(loud.iter().fold(1.0, |a: f32, b| a.min(*b)) < 0.8);
}

#[test]
fn the_velocity_is_that_of_the_note_that_is_held() {
    // It gives 1 over its velocity. The key stays the same.
    let two = [note(0, 1_600, 60, 127), note(401, 400, 60, 64)];
    let set = [("play", still(LEGATO))];
    let heard = play(&set, &[("test_upset", &[])], once(two), START, 40_000);
    for (at, velocity) in [
        (10_000, 127.0),
        (10_300, 64.0),
        (20_000, 64.0),
        (20_300, 127.0),
    ] {
        near(heard[at][0], 127.0 / velocity, 1e-3);
    }
}

#[test]
fn a_legato_note_after_a_gap_or_right_after_another_does_not_glide() {
    for long in [300, 401] {
        let set = [
            ("play", still(LEGATO)),
            ("glide", still(100.0)),
            ("release", still(1.0)),
        ];
        let heard = keys(
            &set,
            &[note(0, long, 60, 127), note(401, 800, 48, 127)],
            START,
        );
        let on = 401 * 25;
        assert!((300..9_000).all(|i| heard[on + i] == [48.0, (i + 1) as f32]));
    }
}

#[test]
fn a_mono_note_that_was_let_go_keeps_its_pitch() {
    let set = [("play", still(MONO)), ("release", still(100.0))];
    // The first is written to be held for longer than the second.
    let two = [note(0, 1_600, 60, 127), note(401, 400, 67, 127)];
    let heard = keys(&set, &two, START);
    for i in 10_000..13_000 {
        let [pitch, count] = heard[401 * 25 + i];
        near(pitch / count * (i + 1) as f32, 67.0, 0.01);
    }
}

#[test]
fn nothing_slides_over_a_jump() {
    let set = [("play", still(LEGATO)), ("release", still(1.0))];
    // The second is still held as the song goes back, at 25,000, right onto the first.
    let notes = [note(100, 300, 60, 127), note(700, 2_000, 67, 127)];
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(100), Ticks(1_000))),
    };
    let heard = keys(&set, &notes, start);
    assert!((300..7_000).all(|i| heard[25_000 + i] == [60.0, (i + 1) as f32]));
}

#[test]
fn a_clip_trimmed_into_a_note_does_not_glide_to_it() {
    let clip = |from, to: Option<i64>, into, one| Pattern {
        from: Ticks(from),
        to: to.map(Ticks),
        into: Ticks(into),
        ..once([one])[0].clone()
    };
    let clips = vec![
        clip(0, Some(400), 0, note(0, 200, 60, 127)),
        clip(400, None, 100, note(50, 800, 48, 127)),
    ];
    let set = [("glide", still(100.0)), ("release", still(1.0))];
    let heard = play(&set, &[("test_key", &[])], clips, START, 20_000);
    assert!(heard[10_300..19_000].iter().all(|x| x[0] == 48.0));
}

#[test]
fn more_held_notes_than_it_remembers_are_still_played() {
    let mut notes: Vec<_> = (0..128)
        .map(|i| note(i * 2, 1_600, i as u8 % 100, 127))
        .collect();
    notes.push(note(300, 100, 120, 127));
    let heard = keys(&[("play", still(LEGATO))], &notes, START);
    // The newest, and then back to the one before it.
    assert_eq!(
        [290, 310, 390, 410].map(|at| heard[at * 25][0]),
        [27.0, 120.0, 120.0, 27.0]
    );
}

#[test]
fn a_late_node_is_told_everything_as_late() {
    let set = [
        ("play", still(LEGATO)),
        ("glide", still(20.0)),
        ("velocity", still(100.0)),
        ("release", still(1.0)),
    ];
    // Two that slide, and after a gap one more, for the same voice.
    let notes = [
        note(0, 400, 60, 127),
        note(100, 100, 67, 40),
        note(600, 300, 48, 90),
    ];
    let sound = |late: bool, notes: &[Note]| {
        let nodes: &[(&str, &[_])] = match late {
            true => &[("test_click", &[]), ("test_late", &[]), ("test_sums", &[])],
            false => &[("test_click", &[]), ("test_sums", &[])],
        };
        play(&set, nodes, once(notes.iter().copied()), START, 24_000)
    };
    let (on_time, late) = (sound(false, &notes), sound(true, &notes));
    // Rendering takes the wait out again, but the late one has run some blocks before its note began.
    assert!(late[100][1] > on_time[100][1] + 60.0);
    // The key, as loud as it is at that moment.
    assert!((0..24_000).all(|i| (on_time[i][0] - late[i][0]).abs() < 1e-3));
    let mut keys: Vec<_> = [2_000, 4_000, 6_000].map(|i| on_time[i][0]).into();
    keys.dedup();
    assert_eq!(keys.len(), 3);
    // What the voice played before makes no difference, even to the blocks before the late one begins.
    let fresh = sound(true, &notes[2..]);
    assert!(fresh[15_000..] == late[15_000..]);
}

#[test]
fn the_number_is_the_new_key_while_the_pitch_glides() {
    for how in [0.0, MONO, LEGATO] {
        let set = [
            ("play", still(how)),
            ("glide", still(500.0)),
            ("release", still(1.0)),
        ];
        // Only in Legato do they overlap, because only there are both one sound.
        let long = if how == LEGATO { 800 } else { 400 };
        let two = [note(0, long, 60, 127), note(401, 800, 72, 127)];
        let heard = play(&set, &[("test_sums", &[])], once(two), START, 20_000);
        assert!((300..5_000).all(|i| heard[401 * 25 + i][0] == 72.0));
    }
}

#[test]
fn a_glide_begins_where_a_slide_has_got_to_whatever_play_is_by_then() {
    // 60 slides to 72. Then the box plays in another way, and the next note glides from there.
    for how in [0.0, MONO] {
        let play_as = curve(&[(0, LEGATO), (300, how)], Then::Hold);
        let set = [
            ("play", play_as),
            ("glide", still(100.0)),
            ("release", still(1.0)),
        ];
        let notes = [
            note(0, 350, 60, 127),
            note(100, 250, 72, 127),
            note(401, 800, 48, 127),
        ];
        let heard = keys(&set, &notes, START);
        near(heard[401 * 25 + 2_400][0], 60.0, 0.1);
        assert_eq!(heard[401 * 25 + 4_900][0], 48.0);
    }
}

#[test]
fn a_glide_begins_at_the_newest_note_whichever_voice_that_is_in() {
    // The third takes over the first one's voice, so it comes before the second, which is still held.
    let set = [("glide", still(100.0)), ("release", still(1.0))];
    let notes = [
        note(0, 100, 50, 127),
        note(50, 1_200, 60, 127),
        note(200, 1_000, 72, 127),
        note(401, 800, 48, 127),
    ];
    let heard = keys(&set, &notes, START);
    // Halfway from 72 to 48.
    near(heard[401 * 25 + 2_400][0], 60.0 + 72.0 + 60.0, 0.1);
}

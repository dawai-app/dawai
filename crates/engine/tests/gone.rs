//! Notes that a new plan takes away, that are over when it comes, or that it brings too late.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// How many samples a note fades for that's taken away.
const FADE: usize = 240;

fn still(x: f32) -> Set {
    Set::Still(x)
}

/// A box in which every voice gives 1, at 120 beats a minute: 25 samples to a tick.
fn ones(set: &[(&'static str, Set)], patterns: Vec<Pattern>) -> Plan {
    let mut w = Write::default();
    let holds = w.notes_box(set);
    let gives = w.inside(holds, "test_ends", &[("blocks", still(512.0))]);
    w.chain(&[gives, holds]);
    w.plays(patterns);
    w.plan(tempo(120.0), holds)
}

/// The largest step from one sample to the next.
fn step(sound: &[[f32; 2]]) -> f32 {
    let steps = sound.windows(2).map(|two| (two[1][0] - two[0][0]).abs());
    steps.fold(0.0, f32::max)
}

#[test]
fn a_deleted_note_fades_whatever_it_was_doing() {
    let the_end = [("until", still(1.0)), ("release", still(1.0))];
    let rings = [("release", still(4_000.0))];
    // It's deleted on tick 200: once it's over, and while it's still held.
    for set in [&the_end[..], &rings[..]] {
        for long in [20, 300] {
            let hit = || ones(set, once([note(0, long, 60, 100)]));
            let left = play_on(hit(), START, &[], 9_000);
            assert!(left[5_500][0] > 0.1, "{long} ticks: nothing rang");

            let asks = [change(4_000, ones(set, once([])), When::At(5_000))];
            let heard = play_on(hit(), START, &asks, 9_000);
            assert_eq!(heard[..5_000], left[..5_000], "{long} ticks");
            assert!(
                heard[5_000 + FADE..].iter().all(|x| *x == [0.0; 2]),
                "{long} ticks: it was still heard"
            );
            let turned = step(&heard[4_900..5_400]);
            assert!(
                turned < 1.2 / FADE as f32,
                "{long} ticks: a click of {turned}"
            );
        }
    }
}

#[test]
fn a_deleted_note_fades_too_where_the_song_goes_back() {
    let rings = [("release", still(4_000.0))];
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(0), Ticks(200))),
    };
    // It goes back on sample 5,000, right as the plan takes over.
    let asks = [change(4_000, ones(&rings, once([])), When::At(5_000))];
    let hit = ones(&rings, once([note(10, 20, 60, 100)]));
    let heard = play_on(hit, round, &asks, 9_000);
    assert!(heard[4_999][0] > 0.1);
    // Its voice began in the middle of a block, and what it had given already can't fade. So it's over up to a block later.
    let over = 5_000 + FADE + 31;
    assert!(heard[over..].iter().all(|x| *x == [0.0; 2]));
    assert!(step(&heard[4_900..5_400]) < 1.2 / FADE as f32);
}

/// The same notes with one more, far ahead.
fn and(mut patterns: Vec<Pattern>, at: i64) -> Vec<Pattern> {
    let last = patterns.last_mut().unwrap();
    let mut notes = last.notes.to_vec();
    notes.push(note(at, 10, 90, 100));
    last.notes = notes.into();
    patterns
}

#[test]
fn a_note_that_is_only_behind_us_goes_on_ringing_as_it_did() {
    let round = |from, to| Start {
        at: Ticks(0),
        round: Some((Ticks(from), Ticks(to))),
    };
    let hit = |at, long| once([note(at, long, 60, 100)]);
    // The clip begins on tick 100, in the middle of its note.
    let mut trimmed = hit(50, 100);
    (trimmed[0].from, trimmed[0].into) = (Ticks(100), Ticks(100));
    // The next clip has begun on sample 5,000, with nothing in it yet.
    let mut two_clips = hit(0, 100);
    let next = Pattern {
        from: Ticks(200),
        notes: [].into(),
        ..two_clips[0].clone()
    };
    two_clips[0].to = Some(Ticks(200));
    two_clips.push(next);
    let cases = [
        // What plays, from where, the sample another plan takes over on, and the note it adds: its
        // tick in the clip, and its sample.
        ("a hit", hit(0, 100), START, 5_000, (400, 10_000)),
        ("a trimmed clip", trimmed, START, 5_000, (400, 10_000)),
        ("the clip before", two_clips, START, 6_000, (200, 10_000)),
        // Going round every 5,000 samples. What rings is from the time round before.
        ("a loop", hit(100, 50), round(0, 200), 5_600, (190, 9_750)),
        // It begins on tick 100 each time, but is written before it.
        (
            "held into a loop",
            hit(50, 100),
            round(100, 300),
            12_600,
            (280, 17_000),
        ),
    ];
    let the_end = [("until", still(1.0)), ("release", still(4_000.0))];
    let rings = [("release", still(4_000.0))];
    for set in [&the_end[..], &rings[..]] {
        for (what, plays, start, moment, (tick, sample)) in &cases {
            let left = play_on(ones(set, plays.clone()), *start, &[], *sample);
            assert!(left[*moment as usize][0] > 0.1, "{what}: nothing rang");
            let more = ones(set, and(plays.clone(), *tick));
            let asks = [change(*moment as usize - 500, more, When::At(*moment))];
            let heard = play_on(ones(set, plays.clone()), *start, &asks, *sample);
            assert!(heard == left, "{what}: it sounded otherwise");
        }
    }
}

/// Other notes in the same place each time round, as a player's code gives them. What rings is from the time round before.
#[test]
fn what_the_plan_says_is_over_rings_out_though_its_gone() {
    let round = Start {
        at: Ticks(0),
        round: Some((Ticks(0), Ticks(200))),
    };
    let running = |patterns: Vec<Pattern>| -> Vec<Pattern> {
        let runs = |pattern| Pattern {
            counts: Clock::Running,
            ..pattern
        };
        patterns.into_iter().map(runs).collect()
    };
    let the_end = [("until", still(1.0)), ("release", still(4_000.0))];
    let rings = [("release", still(4_000.0))];
    for set in [&the_end[..], &rings[..]] {
        for (start, runs) in [(round, false), (START, false), (START, true)] {
            let plan = |notes: &[Note], over: Option<i64>| {
                let plays = once(notes.iter().copied());
                let mut plan = ones(set, if runs { running(plays) } else { plays });
                for track in &mut plan.tracks {
                    track.over = over.map(Ticks);
                }
                plan
            };
            let first = [note(100, 50, 60, 100)];
            let other = [note(190, 10, 72, 100)];
            // Tick 200 is on sample 5,000. The first note comes again on sample 7,500.
            let until = 7_400;
            let left = play_on(plan(&first, None), start, &[], until);
            assert!(left[6_000][0] > 0.1, "nothing rang");
            // The song goes back right there, or another plan comes a little after.
            for moment in [5_000, 6_000] {
                let next = |over| change(4_000, plan(&other, over), When::At(moment));
                let heard = play_on(plan(&first, None), start, &[next(Some(200))], until);
                let same = heard
                    .iter()
                    .zip(&left)
                    .all(|(a, b)| (a[0] - b[0]).abs() < 1e-6);
                assert!(same, "{start:?}, running: {runs}, on {moment}");
                // What isn't over is taken out, as ever.
                for over in [None, Some(100)] {
                    let heard = play_on(plan(&first, None), start, &[next(over)], until);
                    let after = moment as usize + FADE + 31;
                    let silent = heard[after..].iter().all(|x| *x == [0.0; 2]);
                    assert!(silent, "{start:?}, running: {runs}, over {over:?}");
                }
            }
        }
    }
}

/// A player gave other notes than what's written, up to the end of its clip on tick 200. The next clip holds a note that's written
/// on tick 150. What was given is let go there, and the rest of what's held is played once, also if the plan that says so is late.
#[test]
fn a_clip_that_begins_where_all_is_over_plays_the_rest_of_whats_held() {
    let rings = [("release", still(4_000.0))];
    let held = [note(150, 150, 60, 100)];
    let plan = |first: &[Note], over: Option<i64>, runs: bool| {
        let piece = |from, to, notes: &[Note]| Pattern {
            counts: if runs { Clock::Running } else { Clock::Song },
            from: Ticks(from),
            to: Some(Ticks(to)),
            round: Ticks(400),
            into: Ticks(from),
            notes: notes.into(),
        };
        let mut plan = ones(&rings, vec![piece(0, 200, first), piece(200, 400, &held)]);
        for track in &mut plan.tracks {
            track.over = over.map(Ticks);
        }
        plan
    };
    let nothing = [];
    for runs in [false, true] {
        let heard = |given: &[Note], written: &[Note], asked: usize, over| {
            let next = change(asked, plan(written, over, runs), When::At(5_000));
            play_on(plan(given, Some(0), runs), START, &[next], 7_400)
        };
        let alone = heard(&nothing, &nothing, 4_000, Some(200));
        let one = alone[6_500][0];
        assert!(alone[4_990] == [0.0; 2] && one > 0.1);
        // Given is nothing, the same note, or another. Written is nothing or the same note.
        let other = [note(150, 50, 64, 100)];
        for (given, voices) in [(&nothing[..], 1.0), (&held[..], 2.0), (&other[..], 2.0)] {
            for written in [&nothing[..], &held[..]] {
                for asked in [4_000, 5_300] {
                    let sound = heard(given, written, asked, Some(200))[6_500][0] / one;
                    // What was let go gets softer meanwhile.
                    let what = format!("{given:?}, {written:?}, asked on {asked}, running {runs}");
                    assert!(
                        sound > voices - 0.7 && sound < voices + 0.05,
                        "{sound}: {what}"
                    );
                }
            }
        }
        // If it isn't over, it goes on as one note.
        let sound = heard(&held, &held, 4_000, Some(0))[6_500][0] / one;
        assert!(sound < 1.05, "{sound}, running {runs}");
    }
}

#[test]
fn what_a_launch_let_go_rings_out_whatever_plan_comes() {
    let set = [("release", still(4_000.0))];
    let old = || ones(&set, once([note(0, 300, 60, 100)]));
    let new = || once([note(400, 10, 64, 100)]);
    // Another clip is launched on sample 5,000, and its track's notes don't have the old one any more.
    let launch = |next: Option<Plan>| {
        let begins = |remote: &mut Remote| {
            (remote.change(ones(&set, new()), When::At(5_000), &[0])).unwrap();
        };
        let launches: Ask = (4_000, Box::new(begins));
        let mut asks = vec![launches];
        asks.extend(next.map(|next| change(5_500, next, When::At(6_000))));
        play_on(old(), START, &asks, 10_000)
    };
    let left = launch(None);
    assert!(left[8_000][0] > 0.1, "nothing rang");
    assert!(launch(Some(ones(&set, and(new(), 500)))) == left);
}

/// A box that says on the right how many voices sound.
fn counts(play: f32, notes: &[Note]) -> Plan {
    let mut w = Write::default();
    let holds = w.notes_box(&[("release", still(1.0)), ("play", still(play))]);
    let count = w.inside(holds, "test_count_up", &[("on", still(1.0))]);
    w.chain(&[count, holds]);
    w.plays(once(notes.iter().copied()));
    w.plan(tempo(120.0), holds)
}

/// The first and the last sample that something is heard on.
fn heard_in(sound: &[[f32; 2]]) -> (i64, i64) {
    let on = |x: &[f32; 2]| x[1] > 0.5;
    let first = sound.iter().position(on).expect("nothing was heard");
    let last = sound.iter().rposition(on).unwrap();
    (first as i64, last as i64)
}

/// A voice is let go at the start of one of its blocks, and fades for a millisecond.
fn near(a: i64, b: i64) -> bool {
    (a - b).abs() <= 80
}

#[test]
fn a_late_note_sounds_as_long_as_it_is_written_or_to_its_end() {
    // It's written on sample 10,000. How many ticks it lasts, the sample its plan is taken on, and the one it ends on.
    for (long, taken, ends) in [
        (40, 10_016, 11_016),
        (40, 10_976, 11_976), // right before its end
        (40, 11_008, 12_008), // right after it
        (40, 12_000, 13_000),
        (100, 12_000, 14_400), // no more than 50 ms
        (200, 11_008, 15_000), // there's enough left of it
    ] {
        let hit = counts(0.0, &[note(400, long, 60, 100)]);
        let asks = [change(taken, hit, When::At(9_990))];
        let heard = play_on(counts(0.0, &[]), START, &asks, 18_000);
        let (first, last) = heard_in(&heard);
        assert!(near(first, taken as i64), "{long}: from {first}");
        assert!(near(last, ends), "{long}, taken on {taken}: to {last}");
    }
}

#[test]
fn only_deleting_a_late_note_cuts_it_short() {
    let hit = note(400, 40, 60, 100);
    let far = note(900, 40, 61, 100);
    let heard_to = |next: &[Note]| {
        let asks = [
            change(11_008, counts(0.0, &[hit]), When::At(9_990)),
            change(11_200, counts(0.0, next), When::At(11_300)),
        ];
        heard_in(&play_on(counts(0.0, &[]), START, &asks, 18_000)).1
    };
    assert!(near(heard_to(&[hit, far]), 12_008));
    let deleted = heard_to(&[far]);
    assert!(
        (11_300..11_300 + FADE as i64).contains(&deleted),
        "{deleted}"
    );
}

#[test]
fn a_late_note_leaves_the_next_one_with_its_key_alone() {
    // The first is written on sample 10,000 and heard from 10,400 to 10,650. The next begins on 10,500, to 13,000.
    let notes = [note(400, 10, 60, 100), note(420, 100, 60, 100)];
    for (play, both) in [(0.0, 2.0), (2.0, 1.0)] {
        let asks = [change(10_400, counts(play, &notes), When::At(9_990))];
        let heard = play_on(counts(play, &[]), START, &asks, 16_000);
        let voices = |at: usize| heard[at][1];
        let sounds = [10_580, 11_500, 12_900, 13_200].map(voices);
        assert_eq!(sounds, [both, 1.0, 1.0, 0.0], "play {play}");
    }
}

#[test]
fn a_new_tempo_can_come_right_where_the_song_goes_back() {
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(200), Ticks(600))),
    };
    // One is held into what goes round, one begins there, and one is held over its end.
    let into = note(100, 300, 40, 100);
    let there = note(200, 100, 41, 100);
    let over = note(500, 400, 43, 100);
    let plan = |notes: &[Note], bpm| {
        let mut w = Write::default();
        let holds = w.notes_box(&[("release", still(1.0))]);
        let count = w.inside(holds, "test_count_up", &[("on", still(1.0))]);
        w.chain(&[count, holds]);
        w.plays(once(notes.iter().copied()));
        w.plan(tempo(bpm), holds)
    };
    // The last tick is on sample 14,975, and it goes back on 15,000.
    for at in 14_976..=15_000 {
        // Samples a tick from there on.
        for (tick, bpm) in [(50, 60.0), (20, 150.0)] {
            let all = [into, there, over];
            // It's on the same part of a tick, so what's left of the last one takes as much longer or shorter.
            let back = at + ((15_000 - at) as f64 * tick as f64 / 25.0).round() as i64;
            let again = back + 400 * tick;
            let asks = [
                change(12_000, plan(&all, bpm), When::At(at)),
                change(
                    again as usize - 2_000,
                    plan(&[into, over], bpm),
                    When::At(again + 1_200),
                ),
            ];
            let heard = play_on(plan(&all, 120.0), start, &asks, again as usize + 3_000);
            let two = [2.0 * 1_001.0, 2.0];
            assert_eq!(heard[back as usize + 1_000], two, "at {at}, {bpm}");
            // The next time round it's all where it should be, and each note is still known.
            assert_eq!(heard[again as usize + 1_000], two, "at {at}, {bpm}, again");
            let one = [1_801.0, 1.0];
            assert_eq!(
                heard[again as usize + 1_800],
                one,
                "at {at}, {bpm}, deleted"
            );
        }
    }
}

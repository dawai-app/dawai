//! A launched clip goes by the running clock. So whatever the song does, going round or going elsewhere, the clip plays on as if
//! nothing had happened. At 120 beats a minute a tick is 25 samples, and then it's the same to the sample.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

type Round = Option<(Ticks, Ticks)>;

fn from_the_start(round: Option<(i64, i64)>) -> Start {
    Start {
        at: Ticks(0),
        round: round.map(|(from, to)| (Ticks(from), Ticks(to))),
    }
}

/// Each voice counts up for as long as it rings, and says on the right whether it's held.
fn plan(patterns: Vec<Pattern>) -> Plan {
    let mut w = Write::default();
    let holds = w.notes_box(&[("release", Set::Still(1.0))]);
    let count = w.inside(holds, "test_count_up", &[("on", Set::Still(1.0))]);
    w.chain(&[count, holds]);
    w.plays(patterns);
    w.plan(tempo(120.0), holds)
}

/// Three beats, launched on tick 500. One note is held to the end of it, and one is short.
fn three_beats() -> Vec<Pattern> {
    let notes = [
        note(0, 700, 50, 100),
        note(960, 100, 52, 100),
        note(1_500, 1_380, 60, 100),
    ];
    let clip = launched(once(notes)).remove(0);
    vec![Pattern {
        from: Ticks(500),
        round: Ticks(2_880),
        ..clip
    }]
}

#[test]
fn a_clip_of_three_beats_plays_evenly_while_four_go_round() {
    let play = |round| play_on(plan(three_beats()), from_the_start(round), &[], 300_000);
    let evenly = play(None);
    let held = evenly.iter().filter(|x| x[1] > 0.0).count();
    assert!(held > 150_000, "there's hardly anything to hear");
    for round in [(0, 3_840), (960, 2_400), (510, 733)] {
        assert!(play(Some(round)) == evenly, "going round {round:?}");
    }
}

/// A box that runs later or earlier is another one. The old one holds its notes on over the place where the song goes back, and
/// the new one takes those that come.
#[test]
fn a_box_that_gets_later_just_before_the_song_goes_back_leaves_nothing_out() {
    let song = |later: bool| {
        let mut w = Write::default();
        let holds = w.notes_box(&[("release", Set::Still(1.0))]);
        let count = w.inside(holds, "test_count_up", &[("on", Set::Still(1.0))]);
        w.chain(&[count, holds]);
        let notes = [
            note(300, 200, 50, 100),
            note(395, 40, 55, 100),
            note(401, 60, 60, 100),
            note(700, 300, 52, 100),
        ];
        w.plays(launched(once(notes)));
        if later {
            let tone = w.node("test_tone", &[]);
            let late = w.node("test_later", &[]);
            let follow = w.node("test_follow", &[]);
            w.chain(&[tone, late, follow]);
            w.cable(follow, holds, Goes::Setting("release", 1.001));
        }
        w.plan(tempo(120.0), holds)
    };
    // It goes back on sample 10,000. The box delays 373 samples, so what it plays gets there later.
    for at in [9_300, 9_640, 9_990, 10_000, 10_200] {
        for later in [true, false] {
            let play = |round| {
                let asks = [change(9_000, song(later), When::At(at))];
                play_on(song(!later), from_the_start(round), &asks, 30_000)
            };
            let evenly = play(None);
            assert!(evenly[10_800][1] > 0.0, "nothing is held over it");
            assert!(play(Some((0, 400))) == evenly, "on {at}, later: {later}");
        }
    }
}

/// Past what goes round the song is half as fast. Nobody knows while the note begins that it'll go back before that.
#[test]
fn a_held_note_ends_by_the_tempo_of_where_the_song_goes_back_to() {
    let mut song = plan(launched(once([note(300, 200, 50, 100)])));
    song.time = tempos(&[(0, 120.0, false), (400, 60.0, false)]);
    let heard = play_on(song, from_the_start(Some((0, 400))), &[], 16_000);
    // It goes back on sample 10,000, and 100 ticks are left.
    let held = |sample: usize| heard[sample][1] == 1.0;
    assert!(held(7_600) && held(10_000) && held(12_400));
    assert!(!held(12_600));
}

/// The clip is three quarters as long as what goes round, and that has another tempo from its middle on.
#[test]
fn a_clips_curve_goes_on_evenly_over_the_end_of_what_goes_round() {
    let line = |x: f64| (24.0 * x / 2_879.0).min(24.0);
    let mut set = around(
        0.0,
        Then::Line,
        &[(0, None, 2_880, 0, &[(0, 0.0), (2_879, 24.0)])],
    );
    if let Set::Curve(curve) = &mut set {
        curve.patterns[0].counts = Clock::Running;
    }
    let mut w = Write::default();
    let probe = w.node("test_semitones", &[("x", set)]);
    let time = tempos(&[(0, 120.0, false), (2_000, 150.0, false)]);
    let heard = w.hear(time, probe, from_the_start(Some((0, 3_840))), 340_000);
    // 25 samples to a tick, and then 20.
    let (slow, long) = (2_000 * 25, 2_000 * 25 + 1_840 * 20);
    let mut seen = 0;
    for (i, x) in heard.iter().enumerate() {
        let into = i % long;
        let tick = match into < slow {
            true => into as f64 / 25.0,
            false => 2_000.0 + (into - slow) as f64 / 20.0,
        };
        let there = ((i / long) as f64 * 3_840.0 + tick) % 2_880.0;
        // It slides from the end of the clip to its start in the last 6 ms.
        if there > 2_860.0 || there < 2.0 {
            continue;
        }
        near(x[0], line(there) as f32, 0.06);
        seen += 1;
    }
    assert!(seen > 330_000, "only {seen}");
}

/// Then the setting's own curve counts, and that goes by the song.
#[test]
fn once_a_clip_is_over_going_back_is_a_step_that_is_seen_coming() {
    let play = |clip: bool| {
        let own = curve(&[(0, 0.0), (1_499, 12.0)], Then::Line);
        let clip = around(
            0.0,
            Then::Hold,
            &[(0, Some(1_000), 960, 0, &[(0, 10.0)][..])][..clip as usize],
        );
        let (Set::Curve(own), Set::Curve(clip)) = (own, clip) else {
            unreachable!()
        };
        let patterns = clip.patterns.into_iter().map(|pattern| CurvePattern {
            counts: Clock::Running,
            ..pattern
        });
        let set = Set::Curve(Curve {
            patterns: patterns.collect(),
            ..own
        });
        let mut w = Write::default();
        let probe = w.node("test_semitones", &[("x", set)]);
        w.hear(
            tempo(120.0),
            probe,
            from_the_start(Some((0, 1_500))),
            120_000,
        )
    };
    let (with, without) = (play(true), play(false));
    assert_eq!(with[20_000][0], 10.0);
    // From a little after the clip's end, over three times that it goes back.
    for i in 26_000..120_000 {
        assert!((with[i][0] - without[i][0]).abs() < 1e-4, "at {i}");
    }
}

/// The song goes elsewhere on this sample, asked for once so many have been played.
fn jumps(plan: Plan, (at, asked): (i64, i64), to: i64, round: Round) -> Ask<'static> {
    let map = tempo(120.0);
    let start = Course::begin(Ticks(0), round, (0, Ticks(0)), &map, RATE.into());
    let running = start.running_tick(at, &map);
    let course = Course::begin(Ticks(to), round, (at, running), &map, RATE.into());
    let ask = move |remote: &mut Remote| {
        let asked = remote.change_course(plan.clone(), running, &[], course);
        asked.unwrap();
    };
    (asked as usize, Box::new(ask))
}

#[test]
fn a_launched_clip_goes_on_without_a_break_when_the_song_goes_elsewhere() {
    let evenly = play_on(plan(three_beats()), from_the_start(None), &[], 150_000);
    // While its first note is held, and right in its last. In time, and late.
    for (at, late) in [(20_000, -1_500), (20_025, 700), (70_000, -1_500)] {
        for (to, round) in [(0, None), (9_000, None), (300, Some((0, 1_100)))] {
            let start = from_the_start(round);
            let round = start.round;
            let asks = [jumps(plan(three_beats()), (at, at + late), to, round)];
            let heard = play_on(plan(three_beats()), start, &asks, 150_000);
            assert!(heard == evenly, "on {at}, {late} late, to {to}");
        }
    }
    // What's on the timeline is let go there.
    let notes = || once([note(700, 300, 50, 100)]);
    let asks = [jumps(plan(notes()), (20_000, 18_500), 3_000, None)];
    let heard = play_on(plan(notes()), from_the_start(None), &asks, 30_000);
    assert_eq!((heard[19_900][1], heard[20_100][1]), (1.0, 0.0));
}

/// The song has gone back in between, and that's nothing to a launched clip.
#[test]
fn a_note_from_just_before_the_song_went_back_still_begins_with_a_late_plan() {
    let first = [note(100, 100, 50, 100)];
    let more = [first[0], note(390, 100, 60, 100)];
    let play = |round| {
        let next = plan(launched(once(more)));
        let asks = [change(10_100, next, When::At(9_700))];
        play_on(
            plan(launched(once(first))),
            from_the_start(round),
            &asks,
            14_000,
        )
    };
    let evenly = play(None);
    // It goes back on sample 10,000. The note is written to end on 12,250, but a late one sounds for 50 ms at least.
    assert_eq!((evenly[10_200][1], evenly[12_600][1]), (1.0, 0.0));
    assert!(play(Some((0, 400))) == evenly);
}

#[test]
fn a_track_that_goes_over_to_the_other_clock_has_to_begin_afresh() {
    let notes = || once([note(0, 5_000, 50, 100)]);
    let ready = Ready::new(plan(notes()), RATE).unwrap();
    let (mut player, mut remote) = Player::new(ready, from_the_start(None)).unwrap();
    let mut fill = |samples: usize| {
        let mut sound = vec![[0.0; 2]; samples];
        player.fill(&mut sound);
        sound[samples - 1]
    };
    fill(1_000);
    let why = remote.change(plan(launched(notes())), When::Now, &[]);
    assert!(why.unwrap_err().contains("begin afresh"));
    // Nothing has changed, so what's on the song's clock still is.
    remote.change(plan(notes()), When::Now, &[]).unwrap();
    assert_eq!(fill(1_000), [2_000.0, 1.0]);
    remote
        .change(plan(launched(notes())), When::Now, &[0])
        .unwrap();
    // The rest of the note, as if the song had started there.
    let [count, held] = fill(1_000);
    assert!(held == 1.0 && count <= 1_000.0, "{count} {held}");
    // Two clocks at once are refused.
    let both = [notes(), launched(notes())].concat();
    assert!(Ready::new(plan(both), RATE).is_err());
}

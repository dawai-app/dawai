//! The song goes elsewhere or stops because of a cue, on the exact sample. At 120 beats a minute a tick is 25 samples.
mod common;
use common::notes::*;
use common::*;
use engine::*;
use time::*;

const START: Start = Start {
    at: Ticks(0),
    round: None,
};

/// A plan with everything `late` by what a node delays, or not at all.
fn plan(notes: &[Note], inside: &str, release: f32, late: bool) -> Plan {
    let mut w = Write::default();
    let holds = w.notes_box(&[("release", Set::Still(release))]);
    let on: &[_] = match inside {
        "test_count_up" => &[("on", Set::Still(1.0))],
        _ => &[],
    };
    let sound = w.inside(holds, inside, on);
    w.chain(&[sound, holds]);
    w.plays(once(notes.iter().copied()));
    if !late {
        return w.plan(tempo(120.0), holds);
    }
    let out = w.node("test_late", &[]);
    w.chain(&[holds, out]);
    w.plan(tempo(120.0), out)
}

/// A click 10 samples after each of these ticks.
fn pings(ticks: &[i64], late: bool) -> Plan {
    let notes: Vec<_> = ticks.iter().map(|at| note(*at, 1, 60, 100)).collect();
    plan(&notes, "test_ping", 1.0, late)
}

fn delay(late: bool) -> usize {
    let (player, _) = Player::new(Ready::new(pings(&[], late), RATE).unwrap(), START).unwrap();
    player.late()
}

/// So many samples after the start, which is on tick 0, the song goes to this tick.
fn goes(at: i64, to: i64, round: Option<(Ticks, Ticks)>) -> (Course, Ticks) {
    let map = tempo(120.0);
    let start = Course::begin(Ticks(0), round, (0, Ticks(0)), &map, RATE as f64);
    let running = start.running_tick(at, &map);
    let course = Course::begin(Ticks(to), round, (at, running), &map, RATE as f64);
    (course, running)
}

fn follow<'a>(played: usize, plan: Plan, from: Ticks, course: Course) -> Ask<'a> {
    let ask = move |remote: &mut Remote| {
        let asked = remote.change_course(plan.clone(), from, &[], course);
        asked.unwrap();
    };
    (played, Box::new(ask))
}

#[test]
fn it_goes_elsewhere_right_on_its_sample_and_every_note_there_is_heard_once() {
    let ticks: Vec<i64> = (0..100).map(|i| i * 40).collect();
    let round = Some((Ticks(800), Ticks(2_000)));
    for late in [false, true] {
        let by = delay(late) as i64;
        // Back, forward, into what goes round, and back by as much as that is long.
        for (at, to, round) in [
            (10_000, 0, None),
            (10_007, 2_400, None),
            (10_031, 960, round),
            (35_000, 200, round),
        ] {
            let (course, from) = goes(at, to, round);
            let start = Start {
                at: Ticks(0),
                round,
            };
            let asks = [follow(
                at as usize - 1_500,
                pings(&ticks, late),
                from,
                course,
            )];
            let heard = play_on(pings(&ticks, late), start, &asks, 60_000);
            let clicks: Vec<i64> = (clicks(&heard).iter().map(|x| *x as i64 - 10 - by)).collect();
            // A walk over every tick, by the sample it's on.
            let before = (0..)
                .map(|tick| (tick, tick * 25))
                .take_while(|(_, sample)| *sample < at);
            let mut next = to;
            let after = (0..).map(|count| {
                if let Some((from, end)) = round.filter(|(_, end)| next == end.0) {
                    next -= end.0 - from.0;
                }
                next += 1;
                (next - 1, at + count * 25)
            });
            let should: Vec<i64> = before
                .chain(after.take_while(|(_, sample)| sample + 10 + by < 60_000))
                .filter(|(tick, _)| tick % 40 == 0 && *tick < 4_000)
                .map(|(_, sample)| sample)
                .collect();
            assert_eq!(clicks, should, "{at} to {to}, late: {late}");
        }
    }
}

/// The song is then where it would have been with a plan in time, and nothing is made up for.
#[test]
fn a_plan_that_comes_late_goes_to_where_the_song_would_be_by_then() {
    let ticks: Vec<i64> = (0..100).map(|i| i * 40).collect();
    for (at, to) in [(10_000, 0), (10_007, 2_400)] {
        let (course, from) = goes(at, to, None);
        let play = |played: i64| {
            let asks = [follow(played as usize, pings(&ticks, false), from, course)];
            let heard = play_on(pings(&ticks, false), START, &asks, 40_000);
            clicks(&heard)
        };
        let in_time = play(at - 1_500);
        for late in [1, 32, 1_000, 5_000] {
            let gone = (at + late + kit::BLOCK as i64 + 10) as usize;
            let after = |all: Vec<usize>| -> Vec<usize> {
                all.into_iter().filter(|click| *click > gone).collect()
            };
            assert_eq!(
                after(play(at + late)),
                after(in_time.clone()),
                "{late} late"
            );
        }
    }
}

#[test]
fn what_sounds_is_let_go_and_what_is_held_there_plays_the_rest() {
    // One is held as it goes away, one is held over the place it goes to, and that's also where the song goes round from.
    let notes = [note(300, 300, 50, 100), note(1_900, 300, 60, 100)];
    let round = Some((Ticks(2_000), Ticks(3_000)));
    let start = Start {
        at: Ticks(0),
        round,
    };
    let (course, from) = goes(10_000, 2_000, round);
    let play = |release: f32, next: &[(usize, i64)]| {
        let all = |more: &[Note]| {
            plan(
                &[&notes[..], more].concat(),
                "test_count_up",
                release,
                false,
            )
        };
        let mut asks = vec![follow(8_000, all(&[]), from, course)];
        for (played, tick) in next {
            // An edit that nobody hears.
            let more = [note(*tick, 1, 90, 100)];
            asks.push(change(*played, all(&more), When::At(*played as i64 + 500)));
        }
        play_on(all(&[]), start, &asks, 45_000)
    };
    let short = play(1.0, &[]);
    // The first is let go there, and the second begins there and ends 200 ticks later.
    assert_eq!(short[9_999][1], 1.0);
    assert_eq!(short[10_500][1], 1.0);
    assert_eq!(short[14_900][1], 1.0);
    assert_eq!(short[15_200][1], 0.0);
    // The first one's long tail isn't cut by a later edit, and what's held is still held.
    let left = play(2_000.0, &[]);
    assert!(play(2_000.0, &[(11_000, 3_500)]) == left);
    // Also once it has gone round.
    assert!(play(2_000.0, &[(11_000, 3_500), (36_000, 3_600)]) == left);
}

#[test]
fn a_stop_leaves_out_what_is_due_on_its_sample_and_nothing_before_it() {
    // A note on every tick.
    let ticks: Vec<i64> = (0..800).collect();
    for late in [false, true] {
        let by = delay(late);
        for stops in [10_000, 10_001, 10_013, 10_031] {
            let stop: Ask = (
                8_000,
                Box::new(move |remote| remote.stop_at(stops).unwrap()),
            );
            let heard = play_on(pings(&ticks, late), START, &[stop], 20_000);
            let last = clicks(&heard).last().unwrap() - 10 - by;
            // The last tick before that.
            assert_eq!(last as i64, (stops - 1) / 25 * 25, "{stops}, late: {late}");
        }
    }
    // It's asked too late, so it stops as soon as it can.
    let stop: Ask = (8_000, Box::new(|remote| remote.stop_at(4_000).unwrap()));
    let heard = play_on(pings(&ticks, false), START, &[stop], 20_000);
    let last = *clicks(&heard).last().unwrap();
    assert!((8_000..8_600).contains(&last), "{last}");
}

#[test]
fn a_held_note_is_let_go_right_where_the_song_stops() {
    let stop: Ask = (8_000, Box::new(|remote| remote.stop_at(10_013).unwrap()));
    let held = plan(&[note(0, 900, 60, 100)], "test_count_up", 1.0, false);
    // The same note, written to end there or a tick later.
    let ends = |long| plan(&[note(0, long, 60, 100)], "test_count_up", 1.0, false);
    let over = |sound: &[[f32; 2]]| sound.iter().rposition(|x| *x != [0.0; 2]).unwrap();
    let heard = over(&play_on(held, START, &[stop], 20_000));
    let [before, after] = [400, 401].map(|long| over(&hear(ends(long), START, 20_000)));
    assert!(
        (before..=after + 32).contains(&heard),
        "{before} {heard} {after}"
    );
}

type Round = Option<(Ticks, Ticks)>;

/// Asked for once `played`, the song begins again on tick `to` once `at` have been played, and may go round. As the running clock
/// counts that's tick 380, and it had got further.
fn begins<'a>(played: usize, plan: Plan, at: i64, to: i64, round: Round) -> Ask<'a> {
    let map = tempo(120.0);
    let course = Course::begin(Ticks(to), round, (at, Ticks(380)), &map, RATE as f64);
    let ask = move |remote: &mut Remote| {
        remote.begin_again(plan.clone(), course, &[]).unwrap();
    };
    (played, Box::new(ask))
}

/// The samples on which there's a click, one every 40 ticks up to 4,000, if the song begins on tick `to` at sample `at`.
fn from_there(at: i64, to: i64, round: Round, samples: i64) -> Vec<i64> {
    let mut tick = to;
    let mut clicks = vec![];
    for sample in (at..samples).step_by(25) {
        if let Some((from, _)) = round.filter(|(_, end)| tick == end.0) {
            tick = from.0;
        }
        if tick % 40 == 0 && tick < 4_000 {
            clicks.push(sample);
        }
        tick += 1;
    }
    clicks
}

/// It stopped on tick 400. The first of these places is where it would go on by both clocks. The last two are inside what goes
/// round, and it's heard over the place where it goes back.
#[test]
fn after_a_stop_it_begins_again_right_on_its_sample_wherever_that_is() {
    let ticks: Vec<i64> = (0..100).map(|i| i * 40).collect();
    let round = Some((Ticks(200), Ticks(600)));
    let places = [
        (380, None),
        (400, None),
        (0, None),
        (2_400, None),
        (380, round),
        (590, round),
    ];
    for late in [false, true] {
        let by = delay(late) as i64;
        for (to, round) in places {
            for at in [10_040, 10_500, 14_007] {
                let stop: Ask = (8_000, Box::new(|remote| remote.stop_at(10_000).unwrap()));
                let again = begins(at as usize - 1_500, pings(&ticks, late), at, to, round);
                let heard = play_on(pings(&ticks, late), START, &[stop, again], 40_000);
                let clicks = clicks(&heard).into_iter().map(|x| x as i64 - 10 - by);
                let mut should = from_there(0, 0, None, 10_000);
                should.extend(from_there(at, to, round, 40_000 - 10 - by));
                let clicks: Vec<i64> = clicks.collect();
                assert_eq!(clicks, should, "{to} at {at}, {round:?}, late: {late}");
            }
        }
    }
}

#[test]
fn a_stop_takes_back_a_start_that_was_asked_for_before_it() {
    let ticks: Vec<i64> = (0..100).map(|i| i * 40).collect();
    let plan = || pings(&ticks, false);
    // The song would begin at 12,000, and it's stopped again before that, right around it and after it.
    for again in [
        10_000, 11_000, 11_600, 11_700, 11_720, 11_999, 12_100, 13_000,
    ] {
        let stop = |played| -> Ask { (played, Box::new(|remote| remote.stop().unwrap())) };
        let asks = [
            stop(8_000),
            begins(10_000, plan(), 12_000, 0, None),
            stop(again),
            begins(18_000, plan(), 20_000, 0, None),
        ];
        let heard = play_on(plan(), START, &asks, 30_000);
        let clicks: Vec<i64> = clicks(&heard).iter().map(|x| *x as i64 - 10).collect();
        let (before, after) = clicks.split_at(clicks.partition_point(|x| *x < 20_000));
        assert_eq!(after, from_there(20_000, 0, None, 29_990), "{again}");
        // It gets as far as what the settings slide to already.
        let most = again as i64 + 600;
        let wrong = before.iter().filter(|x| **x > 8_600 && **x > most);
        assert_eq!(wrong.count(), 0, "{again}: {before:?}");
        assert!(
            again > 11_600 || before.iter().all(|x| *x < 8_600),
            "{again}"
        );
    }
}

/// What was let go at the stop only rings out. It isn't held again besides the same note begun anew, which would be twice as loud.
#[test]
fn what_rings_out_after_a_stop_is_not_held_again_when_the_song_begins() {
    let held = || plan(&[note(0, 900, 60, 100)], "test_count_up", 2_000.0, false);
    let stop = || -> Ask { (8_000, Box::new(|remote| remote.stop_at(10_000).unwrap())) };
    // The start of a block, 125 ms later.
    let at = 16_000;
    let rings = play_on(held(), START, &[stop()], 60_000);
    assert!(rings[at][1] > 0.05, "it still rings: {}", rings[at][1]);
    for to in [380, 400, 0] {
        let again = begins(12_000, held(), at as i64, to, None);
        let heard = play_on(held(), START, &[stop(), again], 60_000);
        let from = Start {
            at: Ticks(to),
            round: None,
        };
        let anew = hear(held(), from, 60_000 - at);
        for (i, new) in anew.iter().enumerate() {
            let (is, should) = (heard[at + i][1], rings[at + i][1] + new[1]);
            assert!((is - should).abs() < 1e-3, "{to}, {i}: {is}, not {should}");
        }
    }
}

/// Somebody deletes the note in the pause. Its tail rings out all the same, wherever the song begins: also right where it stopped.
#[test]
fn a_tail_rings_out_after_a_stop_also_if_its_note_is_deleted() {
    let with = |notes: &[Note]| plan(notes, "test_count_up", 2_000.0, false);
    let held = || with(&[note(0, 900, 60, 100)]);
    let stop = || -> Ask { (8_000, Box::new(|remote| remote.stop_at(10_000).unwrap())) };
    let rings = play_on(held(), START, &[stop()], 60_000);
    for to in [380, 400, 0] {
        let again = begins(12_000, with(&[]), 16_000, to, None);
        let heard = play_on(held(), START, &[stop(), again], 60_000);
        let off = (0..60_000).find(|&i| (heard[i][1] - rings[i][1]).abs() > 1e-3);
        assert_eq!(off, None, "{to}");
    }
}

/// It stops shortly before it would go back. If it had gone on, it would be at the start of what goes round when it begins again,
/// inside a block. Nothing between there and where it stopped is played.
#[test]
fn a_song_that_goes_round_stands_still_until_it_begins_again() {
    let ticks: Vec<i64> = (0..600).collect();
    let start = Start {
        at: Ticks(0),
        round: Some((Ticks(200), Ticks(600))),
    };
    for at in [15_261, 15_301, 16_011] {
        let stop: Ask = (13_000, Box::new(|remote| remote.stop_at(14_750).unwrap()));
        let again = begins(14_900, pings(&ticks, false), at, 2_400, None);
        let heard = play_on(pings(&ticks, false), start, &[stop, again], 20_000);
        let last = *clicks(&heard).last().unwrap() - 10;
        assert_eq!(last, 14_725, "{at}");
    }
}

/// A block that has both in it would play on from the one to the other.
#[test]
fn it_begins_again_a_whole_block_after_it_stopped_at_the_earliest() {
    let ticks: Vec<i64> = (2_000..2_800).collect();
    for asked in [10_014, 10_020, 10_044, 10_045] {
        let stop: Ask = (8_000, Box::new(|remote| remote.stop_at(10_013).unwrap()));
        let again = begins(9_000, pings(&ticks, false), asked, 2_000, None);
        let heard = play_on(pings(&ticks, false), START, &[stop, again], 12_000);
        let first = clicks(&heard)[0] - 10;
        assert!((10_045..10_045 + 25).contains(&first), "{asked}: {first}");
    }
}

/// Somebody changes the tempo in a pause, presses Play and at once Pause. When the song begins after that, it has stood still where
/// it stopped all along, and not gone on to where the level is up.
#[test]
fn a_new_tempo_that_never_began_leaves_the_song_where_it_stopped() {
    let levels = [(0, -20.0), (440, 0.0), (2_000, -20.0)];
    let plan = |bpm| {
        let mut w = Write::default();
        let level = w.node("test_level", &[("x", curve(&levels, Then::Hold))]);
        w.plan(tempo(bpm), level)
    };
    let begins = |played, at| -> Ask {
        let (plan, map) = (plan(60.0), tempo(60.0));
        let course = Course::begin(Ticks(0), None, (at, Ticks(400)), &map, RATE as f64);
        let ask = move |remote: &mut Remote| {
            remote.begin_again(plan.clone(), course, &[]).unwrap();
        };
        (played, Box::new(ask))
    };
    // On tick 400. If it hadn't stood still, it would be on tick 560 at 14,000.
    let asks: [Ask; 4] = [
        (8_000, Box::new(|remote| remote.stop_at(10_000).unwrap())),
        begins(10_500, 14_000),
        (13_000, Box::new(|remote| remote.stop().unwrap())),
        // Inside a block, and the part of it before that stands still too.
        begins(18_000, 20_013),
    ];
    let heard = play_on(plan(120.0), START, &asks, 45_000);
    // At 60 beats a minute a tick is 50 samples, so the level goes up at 42,013.
    let moved = heard.iter().position(|x| (x[0] - heard[0][0]).abs() > 1e-6);
    let moved = moved.expect("the level goes up");
    assert!((41_000..=42_013).contains(&moved), "{moved}");
}

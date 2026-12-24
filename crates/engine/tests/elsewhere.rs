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

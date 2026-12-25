//! Where a playing song is, through new tempos, going round, and for a player that takes one late.
use time::*;

const RATE: f64 = 48_000.0;

fn map(tempos: &[(i64, f64, bool)]) -> TimeMap {
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = |&(at, bpm, glides): &(i64, f64, bool)| TempoChange {
        at: Ticks(at),
        bpm,
        glides,
    };
    let tempos: Vec<_> = tempos.iter().map(tempo).collect();
    TimeMap::new(&[signature], &tempos).unwrap()
}

fn steady(bpm: f64) -> TimeMap {
    map(&[(0, bpm, false)])
}

fn begin(at: i64, round: Option<(i64, i64)>, map: &TimeMap) -> Course {
    let round = round.map(|(from, to)| (Ticks(from), Ticks(to)));
    Course::begin(Ticks(at), round, (0, Ticks(0)), map, RATE)
}

/// Numbers that look random, the same every time.
struct Random(u64);

impl Random {
    fn below(&mut self, end: i64) -> i64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as i64 % end
    }
}

/// How many ticks go by in a sample.
fn ticks_a_sample(bpm: f64) -> f64 {
    bpm * TICKS_PER_QUARTER as f64 / 60.0 / RATE
}

#[test]
fn sixty_new_tempos_a_second_for_a_minute_never_add_up_to_a_drift() {
    for round in [None, Some((960, 2_000)), Some((0, 60))] {
        let mut r = Random(1);
        let mut bpm = 120.0;
        let mut now = steady(bpm);
        let mut course = begin(0, round, &now);
        // The exact sum, in running ticks.
        let (mut ticks, mut played) = (0.0, 0);
        for _ in 0..3_600 {
            let samples = 700 + r.below(200);
            let next = 40.0 + r.below(3_000) as f64 / 10.0;
            played += samples;
            ticks += samples as f64 * ticks_a_sample(bpm);
            let new = steady(next);
            course = course.go_on(played, &now, &new);
            // Which tick is next was rounded twice by the tempo before: to a sample, and where it went back. Once by this one.
            let sample = ticks_a_sample(bpm) + ticks_a_sample(next) / 2.0;
            (now, bpm) = (new, next);
            let is = course.running_tick(played, &now).0 as f64;
            // It's the first tick that hasn't been played, so it's up to one after the exact place.
            let out = is - ticks;
            assert!(
                out > -sample - 1e-6 && out < 1.0 + sample + 1e-6,
                "{out} ticks out after {played}, round {round:?}"
            );
        }
        assert!(ticks > 50_000.0);
    }
}

#[test]
fn no_tick_is_left_out_or_played_twice_where_a_new_tempo_comes() {
    let mut r = Random(2);
    for _ in 0..300 {
        let from = r.below(500);
        let round = (r.below(3) > 0).then(|| (from, from + 60 + r.below(400)));
        let mut now = steady(60.0 + r.below(300) as f64);
        let mut course = begin(r.below(500), round, &now);
        let (mut next, mut song) = (Ticks(0), None);
        for sample in 0..20_000 {
            if r.below(700) == 0 {
                let new = map(&[
                    (0, 60.0 + r.below(300) as f64, r.below(2) == 0),
                    (400, 60.0 + r.below(300) as f64, false),
                ]);
                course = course.go_on(sample, &now, &new);
                now = new;
            }
            let after = course.running_tick(sample + 1, &now);
            assert!(
                (next.0..=next.0 + 1).contains(&after.0),
                "{next:?} {after:?}"
            );
            if after > next {
                let (on, tick) = course.place_of(next, &now);
                assert_eq!(on, sample, "{next:?}");
                // One after the other, or back to where it goes round from.
                if let Some(song) = song {
                    let back = round.is_some_and(|(from, to)| song == to - 1 && tick.0 == from);
                    assert!(tick.0 == song + 1 || back, "{song} and then {tick:?}");
                }
                song = Some(tick.0);
                next = after;
            }
        }
        assert!(next.0 > 300);
    }
}

#[test]
fn the_part_of_a_tick_is_kept() {
    // A tick is 150 samples long, and then 15.
    let (slow, quick) = (steady(20.0), steady(200.0));
    let course = begin(0, None, &slow).go_on(150 * 7 + 100, &slow, &quick);
    // A third of tick 7 is still to come: 5 samples.
    assert_eq!(course.place_of(Ticks(8), &quick), (1_155, Ticks(8)));
    // At the end of what goes round too.
    let course = begin(0, Some((0, 600)), &slow).go_on(150 * 599 + 100, &slow, &quick);
    assert_eq!(course.place_of(Ticks(599), &slow).1, Ticks(599));
    assert_eq!(course.place_of(Ticks(600), &quick), (89_955, Ticks(0)));
}

/// The music is elsewhere in the song now, with its tempos, and the song goes along: every running tick stays on its sample.
#[test]
fn a_song_that_goes_along_with_its_music_is_on_the_same_sample() {
    let mut r = Random(9);
    for n in 0..400 {
        let (slow, quick) = (60.0 + r.below(100) as f64, 200.0 + r.below(90) as f64);
        let was = map(&[(0, slow, false), (1_000, quick, false)]);
        let now = map(&[(0, slow, false), (1_600, quick, false)]);
        let mut course = begin(1_000 + r.below(300), None, &was);
        if n % 3 == 0 {
            course = course.moves(133.0, Ticks(400), 5_000, &was);
        }
        let played = 5_000 + r.below(9_000);
        let along = course.goes_along(600, played, &was, &now);
        for more in [0, 1, 37, 20_000] {
            let [is, should] = [(&along, &now), (&course, &was)]
                .map(|(course, map)| course.next(played + more, map));
            // One that's right between two samples can go to either.
            assert!((is.running.0 - should.running.0).abs() <= 1);
            let apart = |next: Next| next.running.0 - next.tick.0;
            assert_eq!(apart(is), apart(should) - 600);
        }
        let back = along.goes_along(-600, played + 9_000, &now, &was);
        let [is, should] = [&back, &course].map(|course| course.place_of(Ticks(9_000), &was));
        assert!((is.0 - should.0).abs() <= 1 && is.1 == should.1);
    }
}

#[test]
fn what_goes_round_goes_on_doing_so_once_it_is_long_enough_again() {
    // 60 ticks at 400 a minute last 9.4 ms, 20 ticks 3.1 ms.
    let (slow, quick) = (steady(100.0), steady(400.0));
    let short = begin(0, Some((960, 980)), &slow);
    assert_eq!(short.goes_round(), Some((Ticks(960), Ticks(980))));
    let straight = short.go_on(500, &slow, &quick);
    assert_eq!(straight.goes_round(), None);
    assert_eq!(straight.round(), short.round());
    let again = straight.go_on(600, &quick, &slow);
    assert!(again.goes_round().is_some());
    // Once it has gone past the end, it never does.
    let past = straight.go_on(20_000, &quick, &slow);
    assert_eq!(past.goes_round(), None);
    assert!(begin(0, Some((0, 60)), &quick).goes_round().is_some());
}

#[test]
fn a_player_that_comes_late_plays_no_tick_twice_and_is_then_where_the_course_is() {
    let mut r = Random(3);
    let (mut waited, mut skipped, mut across) = (0, 0, 0);
    for _ in 0..5_000 {
        let round = (r.below(4) > 0).then(|| (100, 160 + r.below(300)));
        let was = steady(40.0 + r.below(360) as f64);
        let now = steady(40.0 + r.below(360) as f64);
        let old = begin(r.below(200), round, &was);
        let on = r.below(30_000);
        let new = old.go_on(on, &was, &now);
        let late = on + r.below(2_000);
        let heard = old.next(late, &was).running;
        let taken = new.taken_at(late, heard, &now);
        let (is, should) = (taken.next(late, &now).running, new.next(late, &now).running);
        assert_eq!(is, should.max(heard));
        waited += i32::from(should < heard);
        skipped += i32::from(should > heard);
        across += i32::from(new.pass(late).number != new.pass_of(heard).number);
        // From where the course has got to that tick, both are the same, also after going round again and again.
        let (from, _) = new.place_of(heard, &now);
        for played in (from.max(late) + 1..from.max(late) + 60_000).step_by(977) {
            let [a, b] = [&taken, &new].map(|course| course.next(played, &now));
            assert!((a.running.0 - b.running.0).abs() <= 1, "{a:?} and {b:?}");
            assert!(taken.agrees(&new, played, &now));
        }
    }
    assert!(
        waited > 500 && skipped > 500 && across > 20,
        "{waited} {skipped} {across}"
    );
}

#[test]
fn another_count_is_the_same_place() {
    let mut r = Random(4);
    let now = steady(133.7);
    for rate in [48_000.0, 44_100.0, 96_000.0] {
        for _ in 0..200 {
            let old = steady(90.0);
            let course = begin(r.below(900), Some((1_000, 1_500)), &old);
            let course = course.go_on(10_000 + r.below(9_000), &old, &now);
            let own = course.counted_from((9_000, Ticks(300)), rate, &now);
            for second in [0.3, 1.0, 7.7, 3_600.0] {
                let played = 9_000 + (second * RATE) as i64;
                let there = course.running_tick(played, &now).0 - 300;
                let is = own.running_tick((second * rate) as i64, &now).0;
                let most = i64::from(rate != RATE);
                assert!((is - there).abs() <= most, "{is} and {there} at {rate}");
            }
        }
    }
}

/// It's a whole time round back, and before what goes round. So the running ticks alone don't tell the two apart.
#[test]
fn a_jump_back_by_as_much_as_goes_round_is_another_place() {
    let map = TimeMap::new(
        &[SignatureChange {
            at: Ticks(0),
            top: 4,
            bottom: 4,
        }],
        &[TempoChange {
            at: Ticks(0),
            bpm: 120.0,
            glides: false,
        }],
    )
    .unwrap();
    let round = Some((Ticks(3_840), Ticks(7_680)));
    let course = Course::begin(Ticks(4_000), round, (0, Ticks(0)), &map, 48_000.0);
    let there = |at| Course::begin(Ticks(at), round, (20_000, Ticks(800)), &map, 48_000.0);
    assert!(course.agrees(&there(4_800), 20_000, &map));
    assert!(!course.agrees(&there(960), 20_000, &map));
    assert!(!there(960).agrees(&course, 20_000, &map));
}

#[test]
fn whether_something_is_too_short_to_go_round_is_the_same_at_every_rate() {
    // 5 ms is 10 ticks at 125.
    for (bpm, ticks) in [
        (125.0, 10),
        (62.5, 5),
        (250.0, 20),
        (126.0, 10),
        (124.0, 10),
    ] {
        for from in [0, 1, 77, 960, 123_457] {
            let map = steady(bpm);
            let goes = [8_000.0, 44_100.0, 48_000.0, 88_200.0, 96_000.0].map(|rate| {
                let round = Some((Ticks(from), Ticks(from + ticks)));
                let course = Course::begin(Ticks(from), round, (0, Ticks(0)), &map, rate);
                course.goes_round().is_some()
            });
            assert!(
                goes.iter().all(|x| *x == goes[0]),
                "{bpm}, from {from}: {goes:?}"
            );
        }
    }
}

#[test]
fn turning_a_loop_on_and_off_leaves_the_song_where_it_is() {
    // A tick is 7.6 samples, so it soon shows if a part of a sample is lost at each change.
    let map = steady(397.0);
    let alone = begin(0, None, &map);
    let mut course = begin(0, None, &map);
    let (mut r, mut played, mut went) = (Random(3), 0, 0);
    for i in 0..5_000 {
        played += r.below(5_000);
        let before = course.next(played, &map);
        let from = (before.tick.0 - r.below(500)).max(0);
        let to = before.tick.0 + 1 + r.below(300);
        let round = (i % 3 > 0).then_some((Ticks(from), Ticks(to)));
        course = course.go_round(round, played, &map);
        assert_eq!(course.next(played, &map), before, "change {i}");
        assert_eq!(course.round(), round);
        // Going back a sample early or late never adds up.
        let apart = before.running.0 - alone.next(played, &map).running.0;
        assert!(apart.abs() <= 1, "{apart} ticks out after {i} changes");
        went = went.max(before.running.0 - before.tick.0);
    }
    assert!(went > 100_000, "{went}");
}

#[test]
fn right_at_its_end_the_song_goes_round_the_same_end_and_not_an_earlier_one() {
    // A tick is 25 samples, and the last one before the end is being played.
    let map = steady(120.0);
    let course = begin(0, Some((0, 100)), &map);
    let at = 99 * 25 + 10;
    let later = |round: Option<(i64, i64)>| {
        let round = round.map(|(from, to)| (Ticks(from), Ticks(to)));
        let running = Ticks(103);
        course.go_round(round, at, &map).place_of(running, &map).1
    };
    assert_eq!(later(Some((50, 100))), Ticks(53));
    assert_eq!(later(Some((0, 90))), Ticks(103));
    assert_eq!(later(None), Ticks(103));
}

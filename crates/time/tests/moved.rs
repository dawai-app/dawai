//! A tempo that someone moves while the song plays, against a sum that goes on sample by sample.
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

fn begin(at: i64, round: Option<(i64, i64)>, map: &TimeMap) -> Course {
    let round = round.map(|(from, to)| (Ticks(from), Ticks(to)));
    Course::begin(Ticks(at), round, (0, Ticks(0)), map, RATE)
}

/// The song's own tempo, up to 60 moves a second with ramps among them, the way back, jumps and another stretch that goes
/// round. From a sample to its tick and from a tick to its sample always agree, and no tick is left out or played twice.
#[test]
fn a_tick_and_its_sample_agree_on_every_sample() {
    let mut r = Random(1);
    let (mut backs, mut given) = (0, 0);
    for _ in 0..150 {
        let map = map(&[
            (0, 40.0 + r.below(300) as f64, r.below(2) == 0),
            (700, 40.0 + r.below(300) as f64, false),
        ]);
        let from = r.below(500);
        let mut round = (r.below(4) > 0).then(|| (from, from + 60 + r.below(400)));
        let mut course = begin(r.below(500), round, &map);
        let (mut next, mut song) = (Ticks(0), None);
        for sample in 0..20_000 {
            if r.below(800) == 0 {
                let long = [2, 30, 700][r.below(3) as usize];
                let until = Ticks(course.running_tick(sample, &map).0 + r.below(long));
                let to = 20.0 + r.below(3_800) as f64 / 10.0;
                course = course.moves(to, until, sample, &map);
            }
            if r.below(3_000) == 0 {
                given += i64::from(course.is_moved());
                course = course.given_back(sample, &map);
            }
            if r.below(6_000) == 0 {
                let at = course.running_tick(sample, &map);
                let to = Ticks(r.below(600));
                let ticks = round.map(|(from, to)| (Ticks(from), Ticks(to)));
                let jumped = Course::begin(to, ticks, (sample, at), &map, RATE);
                course = jumped.as_fast_as(&course, &map);
                song = None;
            }
            if r.below(6_000) == 0 {
                let here = course.next(sample, &map).tick.0;
                round = (r.below(2) == 0).then(|| (here / 2, here + 100 + r.below(200)));
                let ticks = round.map(|(from, to)| (Ticks(from), Ticks(to)));
                course = course.go_round(ticks, sample, &map);
            }
            let after = course.running_tick(sample + 1, &map);
            // At 20 a minute a tick is 150 samples long, and at 400 it's 7.5.
            assert!(
                (next.0..=next.0 + 1).contains(&after.0),
                "{next:?} {after:?}"
            );
            if after > next {
                let (on, tick) = course.place_of(next, &map);
                assert_eq!(on, sample, "{next:?}");
                if let Some(song) = song {
                    let back = round.is_some_and(|(from, to)| song == to - 1 && tick.0 == from);
                    assert!(tick.0 == song + 1 || back, "{song} and then {tick:?}");
                    backs += i64::from(back && course.is_moved());
                }
                song = Some(tick.0);
                next = after;
            }
        }
    }
    assert!(backs > 200 && given > 200, "{backs} {given}");
}

#[test]
fn an_hour_of_moves_is_where_the_sum_of_all_the_tempos_is() {
    let map = map(&[(0, 120.0, false)]);
    for round in [None, Some((960, 2_000))] {
        let mut r = Random(2);
        let mut course = begin(0, round, &map);
        let (mut bpm, mut played, mut ticks) = (120.0, 0, 0.0);
        for _ in 0..60 * 3_600 {
            let samples = 700 + r.below(200);
            let to = 40.0 + r.below(3_000) as f64 / 10.0;
            // On a line over ticks, the tempo nears its end as a curve in time.
            let until = course.running_tick(played, &map).0 + r.below(40);
            course = course.moves(to, Ticks(until), played, &map);
            let part = samples as f64 / RATE / 60.0 * 960.0;
            let long = until as f64 - ticks;
            let slope = (to - bpm) / long;
            let glides = match long > 0.0 && to != bpm {
                true => (to / bpm).ln() / slope,
                false => 0.0,
            };
            ticks = match glides >= part {
                true => ticks + bpm / slope * (part * slope).exp_m1(),
                false if glides > 0.0 => until as f64 + (part - glides) * to,
                false => ticks + part * to,
            };
            bpm = match glides >= part {
                true => bpm * (part * slope).exp(),
                false => to,
            };
            played += samples;
            let is = course.running_tick(played, &map).0 as f64;
            let out = is - ticks;
            assert!((-0.3..1.3).contains(&out), "{out} ticks out after {played}");
        }
    }
}

#[test]
fn a_ramp_arrives_on_its_tick_and_stays_there_wherever_the_song_goes() {
    // The song would be at 90 from tick 960 on.
    let map = map(&[(0, 120.0, false), (960, 90.0, false)]);
    // It goes round every 500 ticks, and the ramp is three times as long.
    let course = begin(0, Some((0, 500)), &map).moves(90.0, Ticks(1_500), 0, &map);
    let on = |running| course.place_of(Ticks(running), &map).0;
    assert!((course.bpm(0, &map) - 120.0).abs() < 1e-9);
    assert!((course.bpm(on(750), &map) - 105.0).abs() < 0.05);
    assert!((course.bpm(on(1_500), &map) - 90.0).abs() < 0.05);
    assert_eq!(course.bpm(on(9_000), &map), 90.0);
    // A tick at 90 is 100 samples / 3.
    assert_eq!(on(9_000) - on(6_000), 100_000);
    // Each time round is longer than the one before, until it's there.
    let long: Vec<_> = (0..5).map(|i| on(500 * i + 500) - on(500 * i)).collect();
    assert!(long[0] < long[1] && long[1] < long[2] && long[2] < long[3]);
    assert!(long[3].abs_diff(long[4]) <= 1);
}

#[test]
fn the_part_of_a_tick_is_kept_both_ways() {
    // A tick is 150 samples long, and then 15.
    let map = map(&[(0, 20.0, false)]);
    let on = 150 * 7 + 100;
    let quick = begin(0, None, &map).moves(200.0, Ticks(0), on, &map);
    // A third of tick 7 is still to come: 5 samples.
    assert_eq!(quick.place_of(Ticks(8), &map), (on + 5, Ticks(8)));
    let back = quick.given_back(on + 5 + 15 + 9, &map);
    // Six samples of the fifteen are left, and that's 60 at 20 a minute.
    assert_eq!(back.place_of(Ticks(10), &map).0, on + 29 + 60);
    assert!(!back.is_moved());
}

#[test]
fn whoever_takes_it_late_or_counts_otherwise_is_in_the_same_place() {
    let map = map(&[(0, 133.0, false)]);
    let mut r = Random(4);
    let (mut waited, mut skipped) = (0, 0);
    for _ in 0..2_000 {
        let round = (r.below(4) > 0).then(|| (100, 160 + r.below(300)));
        let old = begin(r.below(200), round, &map);
        let on = r.below(30_000);
        let until = Ticks(old.running_tick(on, &map).0 + r.below(300));
        let new = old.moves(20.0 + r.below(380) as f64, until, on, &map);
        assert!(!new.agrees(&old, on + 5_000, &map) || (new.bpm(on, &map) - 133.0).abs() < 1.0);
        let late = on + r.below(2_000);
        let heard = old.next(late, &map).running;
        let taken = new.taken_at(late, heard, &map);
        let (is, should) = (taken.next(late, &map).running, new.next(late, &map).running);
        assert_eq!(is, should.max(heard));
        waited += i32::from(should < heard);
        skipped += i32::from(should > heard);
        let (from, _) = new.place_of(heard, &map);
        for played in (from.max(late) + 1..from.max(late) + 60_000).step_by(977) {
            let [a, b] = [&taken, &new].map(|course| course.next(played, &map));
            assert!((a.running.0 - b.running.0).abs() <= 1, "{a:?} and {b:?}");
            assert!(taken.agrees(&new, played, &map));
        }
        for rate in [48_000.0, 44_100.0, 96_000.0] {
            let own = new.counted_from((on - 500, Ticks(-300)), rate, &map);
            for second in [0.3, 1.0, 77.7] {
                let played = on - 500 + (second * RATE) as i64;
                let there = new.running_tick(played, &map).0 + 300;
                let is = own.running_tick((second * rate) as i64, &map).0;
                let most = i64::from(rate != RATE);
                assert!((is - there).abs() <= most, "{is} and {there} at {rate}");
            }
        }
    }
    assert!(waited > 200 && skipped > 200, "{waited} {skipped}");
}

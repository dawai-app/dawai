use super::*;
use song::random::Dice;
use time::{SignatureChange, TempoChange};

fn map(dice: &mut Dice) -> TimeMap {
    let bpm = |dice: &mut Dice| dice.whole(20, 400) as f64;
    let mut tempos = vec![];
    for at in [0, dice.whole(1, 5_000), dice.whole(5_001, 20_000)] {
        tempos.push(TempoChange {
            at: Ticks(at),
            bpm: bpm(dice),
            glides: dice.one_in(2),
        });
    }
    let signature = |at, top| SignatureChange {
        at: Ticks(at),
        top,
        bottom: 4,
    };
    let signatures = [signature(0, 4), signature(dice.whole(1, 9_000), 3)];
    TimeMap::new(&signatures, &tempos).unwrap()
}

/// A few in the quick check, and all of them in the full and the deep one.
fn times(few: usize, all: usize) -> usize {
    if std::env::var("STAGE_SESSIONS").is_ok() {
        all
    } else {
        few
    }
}

/// Going through it tick by tick, adding up the time, says the same.
#[test]
fn every_tick_is_on_one_sample_and_in_order() {
    let mut dice = Dice::new(1);
    for _ in 0..times(30, 150) {
        let map = map(&mut dice);
        let rate = dice.pick([44_100.0, 48_000.0, 96_000.0]).unwrap();
        let start = Ticks(dice.whole(0, 6_000));
        let from = dice.whole(0, 6_000);
        let round = (Ticks(from), Ticks(from + dice.whole(50, 3_000)));
        let round = (!dice.one_in(4)).then_some(round);
        let mut clock = Clock::new(&Records::new(song::Nodes::new(vec![]).into()), rate);
        clock.playing = true;
        clock.played_to(dice.whole(0, 100_000));
        clock.use_map(map.clone(), clock.now());
        clock.jump(start, round);
        let begins = clock.now();
        assert_eq!(begins.song, start);

        let (mut song, mut seconds) = (start, 0.0);
        let mut last = begins.sample;
        for running in begins.running.0..begins.running.0 + 10_000 {
            let place = clock.place(Ticks(running));
            assert_eq!((place.running, place.song), (Ticks(running), song));
            let exact = begins.sample as f64 + seconds * rate;
            let off = (place.sample as f64 - exact).abs();
            assert!(off < 2.0, "{off} samples off at {song:?}, round {round:?}");
            assert!(place.sample >= last);
            // A block has it if it has its sample.
            assert!(clock.first_tick(place.sample) <= Ticks(running));
            assert!(clock.first_tick(place.sample + 1) > Ticks(running));
            last = place.sample;
            let next = Ticks(song.0 + 1);
            seconds += map.seconds(next).0 - map.seconds(song).0;
            song = match round {
                Some((from, to)) if next == to => from,
                _ => next,
            };
        }
    }
}

#[test]
fn the_next_line_is_the_first_one_that_comes() {
    let mut dice = Dice::new(2);
    for _ in 0..times(60, 300) {
        let map = map(&mut dice);
        let from = dice.whole(0, 9_000);
        let round = (Ticks(from), Ticks(from + dice.whole(400, 9_000)));
        let mut clock = Clock::new(&Records::new(song::Nodes::new(vec![]).into()), 48_000.0);
        clock.use_map(map.clone(), clock.now());
        clock.jump(Ticks(dice.whole(0, 9_000)), Some(round));
        let line = dice.pick([Line::Beat, Line::Bar]).unwrap();
        let start = Ticks(dice.whole(0, 9_000));
        let found = clock.next_line(line, start);
        let is_line = |running| {
            let at = clock.place(Ticks(running)).song;
            map.next(line, at) == at
        };
        let first = (start.0..start.0 + 40_000).find(|at| is_line(*at));
        match first {
            Some(first) => assert_eq!(found, Ticks(first)),
            // No line in the whole stretch: going back counts as one.
            None => assert_eq!(clock.place(found).song, round.0),
        }
    }
}

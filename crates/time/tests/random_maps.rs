//! Thousands of random maps, checked there and back, and against slower, simpler ways to count.
use time::*;

/// The same numbers every run, so a failure can be found again.
struct Random(u64);

impl Random {
    /// From `low` up to and including `high`.
    fn whole(&mut self, low: i64, high: i64) -> i64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut n = self.0;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        low + ((n ^ (n >> 31)) % (high - low + 1) as u64) as i64
    }
}

struct Song {
    signatures: Vec<SignatureChange>,
    tempos: Vec<TempoChange>,
    /// Somewhat past the last change.
    length: i64,
    map: TimeMap,
}

/// A song with up to `most` changes of each kind, up to `gap` ticks apart.
fn song(random: &mut Random, most: i64, gap: i64) -> Song {
    let places = |random: &mut Random| {
        let mut at = 0;
        let mut places = vec![Ticks(0)];
        for _ in 1..random.whole(1, most) {
            at += random.whole(1, gap);
            places.push(Ticks(at));
        }
        places
    };
    let signatures: Vec<_> = places(random)
        .into_iter()
        .map(|at| SignatureChange {
            at,
            top: random.whole(1, 32) as u32,
            bottom: 1 << random.whole(0, 5),
        })
        .collect();
    let tempos: Vec<_> = places(random)
        .into_iter()
        .map(|at| TempoChange {
            at,
            bpm: random.whole(20_000, 400_000) as f64 / 1000.0,
            glides: random.whole(0, 1) == 1,
        })
        .collect();
    let last = signatures[signatures.len() - 1]
        .at
        .max(tempos[tempos.len() - 1].at);

    // The order they're given in shouldn't matter.
    let (mut mixed_signatures, mut mixed_tempos) = (signatures.clone(), tempos.clone());
    mixed_signatures.reverse();
    mixed_tempos.rotate_left(tempos.len() / 2);
    let map = TimeMap::new(&mixed_signatures, &mixed_tempos).unwrap();
    Song {
        signatures,
        tempos,
        length: last.0 + gap,
        map,
    }
}

#[test]
fn there_and_back_is_the_same_position() {
    there_and_back(1_000);
}

fn there_and_back(songs: usize) {
    let random = &mut Random(1);
    for n in 0..songs {
        // Some songs have changes a few ticks apart, and some last for days.
        let song = song(random, 30, [50, 5_000, 200_000, 50_000_000][n % 4]);
        let map = &song.map;
        for _ in 0..20 {
            let ticks = Ticks(random.whole(0, song.length));
            let place = map.bar_beat(ticks);
            assert_eq!(
                map.ticks_at_bar_beat(place),
                Ok(ticks),
                "{place:?} in {map:?}"
            );

            let back = map.ticks_at_seconds(map.seconds(ticks));
            assert_eq!(
                (back.nearest(), back.next_whole()),
                (ticks, ticks),
                "{back:?} in {map:?}"
            );

            let fine = FineTicks(ticks.0 as f64 + random.whole(0, 999) as f64 / 1000.0);
            let back = map.ticks_at_seconds(map.seconds(fine));
            assert!(
                (back.0 - fine.0).abs() < 1e-5,
                "{fine:?} came back as {back:?} in {map:?}"
            );
        }
    }
}

#[test]
fn a_sample_there_and_back_is_the_same_sample() {
    a_sample_there_and_back(400);
}

fn a_sample_there_and_back(songs: usize) {
    let random = &mut Random(2);
    for n in 0..songs {
        let song = song(random, 30, [500, 200_000, 5_000_000][n % 3]);
        let rate = [44_100.0, 48_000.0, 192_000.0][n % 3];
        let last = song.map.seconds(Ticks(song.length)).nearest_sample(rate);
        for _ in 0..20 {
            let sample = random.whole(0, last);
            let place = song.map.ticks_at_seconds(Seconds::of_sample(sample, rate));
            let back = song.map.seconds(place).0 * rate;
            assert!(
                (back - sample as f64).abs() < 0.001,
                "sample {sample} came back as {back}"
            );
        }
    }
}

/// Asks each block of samples afresh what's in it, as the engine does.
#[test]
fn playing_in_blocks_finds_every_line_once() {
    playing_in_blocks(20);
}

fn playing_in_blocks(songs: usize) {
    let random = &mut Random(5);
    let steady = |bpm| {
        let signature = SignatureChange {
            at: Ticks(0),
            top: 4,
            bottom: 4,
        };
        let tempo = TempoChange {
            at: Ticks(0),
            bpm,
            glides: false,
        };
        TimeMap::new(&[signature], &[tempo]).unwrap()
    };
    let mut maps = vec![(steady(133.7), 960 * 1_000), (steady(97.0), 960 * 1_000)];
    for _ in 0..songs {
        let song = song(random, 10, 3_000);
        maps.push((song.map, song.length));
    }
    for (n, (map, length)) in maps.iter().enumerate() {
        let rate = [48_000.0, 44_100.0, 192_000.0][n % 3];
        let block = [32, 32, 64, 480][n % 4];
        let (mut found, mut start) = (vec![], 0);
        while map.first_tick(start, rate) < Ticks(*length) {
            let after = map.first_tick(start + block, rate);
            let mut line = map.next(Line::Beat, map.first_tick(start, rate));
            while line < after {
                let sample = map.seconds(line).nearest_sample(rate);
                assert!(
                    (start..start + block).contains(&sample),
                    "{line:?} isn't in its block"
                );
                found.push(line);
                line = map.next(Line::Beat, Ticks(line.0 + 1));
            }
            start += block;
        }
        // The last block may reach past the end.
        found.retain(|line| line.0 < *length);
        let mut expected = vec![];
        let mut line = Ticks(0);
        while line.0 < *length {
            expected.push(line);
            line = map.next(Line::Beat, Ticks(line.0 + 1));
        }
        assert!(found == expected, "lost or doubled a line in {map:?}");
    }
}

/// The first tick of any sample is the first one that rounds to it or later, at any sample rate.
#[test]
fn the_first_tick_of_a_sample_is_the_first_that_rounds_to_it() {
    the_first_tick(400);
}

fn the_first_tick(songs: usize) {
    let random = &mut Random(6);
    for n in 0..songs {
        let song = song(random, 30, [5, 500, 5_000_000][n % 3]);
        let rate = [48_000.0, 44_100.0, 192_000.0, 1_000.0][n % 4];
        let sample_of = |tick| song.map.seconds(Ticks(tick)).nearest_sample(rate);
        for _ in 0..20 {
            // Half of them are a sample some tick is on.
            let mut sample = random.whole(0, sample_of(song.length));
            if random.whole(0, 1) == 0 {
                sample = sample_of(random.whole(0, song.length));
            }
            let first = song.map.first_tick(sample, rate).0;
            assert!(sample_of(first) >= sample && sample_of(first - 1) < sample);
        }
    }
}

struct Beat {
    at: i64,
    length: i64,
    bar: i64,
    beat: i64,
    /// Full bars since the last signature change.
    since: i64,
}

/// Every beat of a song, counted out one by one as a person would, and well past its end.
fn count_out(song: &Song) -> Vec<Beat> {
    let mut beats = vec![];
    let mut bar = 0;
    for (i, signature) in song.signatures.iter().enumerate() {
        let end = song
            .signatures
            .get(i + 1)
            .map_or(song.length + 3_000_000, |next| next.at.0);
        let length = 3840 / signature.bottom as i64;
        let (mut at, mut since) = (signature.at.0, 0);
        while at < end {
            bar += 1;
            for beat in 1..=signature.top as i64 {
                if at < end {
                    beats.push(Beat {
                        at,
                        length,
                        bar,
                        beat,
                        since,
                    });
                }
                at += length;
            }
            since += 1;
        }
    }
    beats
}

#[test]
fn bars_beats_and_lines_match_counting_them_out() {
    counting_out(200);
}

fn counting_out(songs: usize) {
    let random = &mut Random(3);
    for _ in 0..songs {
        let song = song(random, 8, 20_000);
        let beats = count_out(&song);
        let every = random.whole(1, 9);
        for n in 0..20 {
            // Half of them are exactly on a beat.
            let mut position = random.whole(0, song.length);
            let mut now = beats.partition_point(|b| b.at <= position) - 1;
            if n % 2 == 0 {
                position = beats[now].at;
            }
            let Beat {
                at,
                length,
                bar,
                beat,
                ..
            } = beats[now];
            let expected = beat as f64 + (position - at) as f64 / length as f64;
            let place = song.map.bar_beat(Ticks(position));
            assert_eq!(place.bar, bar);
            assert!(
                (place.beat - expected).abs() < 1e-9,
                "{place:?} should be beat {expected}"
            );

            if position > at {
                now += 1;
            }
            let first = |is_line: &dyn Fn(&Beat) -> bool| {
                Ticks(beats[now..].iter().find(|beat| is_line(beat)).unwrap().at)
            };
            let next = |line| song.map.next(line, Ticks(position));
            let bars = Line::Bars((every as u32).try_into().unwrap());
            assert_eq!(next(Line::Beat), first(&|_| true));
            assert_eq!(next(Line::Bar), first(&|b| b.beat == 1));
            assert_eq!(next(bars), first(&|b| b.beat == 1 && b.since % every == 0));
            let mut gone = beats[..=now].iter().rev().filter(|b| b.at <= position);
            let last = gone.find(|b| b.beat == 1 && b.since % every == 0).unwrap();
            let after = song.map.next(bars, Ticks(position + 1));
            assert_eq!(
                song.map.between(bars, Ticks(position)),
                (Ticks(last.at), after)
            );
        }
    }
}

/// Adds up the time in tenths of a tick, from nothing but what a tempo means.
#[test]
fn seconds_match_adding_up_every_tick() {
    adding_up(60);
}

fn adding_up(songs: usize) {
    let random = &mut Random(4);
    for _ in 0..songs {
        let song = song(random, 8, 1_000);
        let mut seconds = 0.0;
        for (i, tempo) in song.tempos.iter().enumerate() {
            let next = song.tempos.get(i + 1);
            let end = next.map_or(song.length, |next| next.at.0);
            let rise = match next {
                Some(next) if tempo.glides => (next.bpm - tempo.bpm) / (end - tempo.at.0) as f64,
                _ => 0.0,
            };
            for tenth in 0..(end - tempo.at.0) * 10 {
                let along = tenth as f64 / 10.0;
                let ticks = FineTicks(tempo.at.0 as f64 + along);
                let found = song.map.seconds(ticks).0;
                assert!(
                    (found - seconds).abs() < 1e-5,
                    "{ticks:?} of {:?}: {found}, added up {seconds}",
                    song.map
                );
                // The tempo in the middle of this tenth stands for all of it.
                seconds += 60.0 / (tempo.bpm + rise * (along + 0.05)) / 9600.0;
            }
        }
    }
}

#[test]
#[ignore = "checks/full/tests-in-full runs it"]
fn all_of_these_in_full() {
    there_and_back(5_000);
    a_sample_there_and_back(2_000);
    playing_in_blocks(100);
    the_first_tick(2_000);
    counting_out(1_000);
    adding_up(300);
}

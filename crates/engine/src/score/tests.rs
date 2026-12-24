use super::*;
use crate::place::{Both, Course, Place, Start};
use kit::BLOCK;
use time::{SignatureChange, TempoChange};

const RATE: f64 = 48_000.0;

fn map(bpm: f64) -> TimeMap {
    let signature = SignatureChange {
        at: Ticks(0),
        top: 4,
        bottom: 4,
    };
    let tempo = |at, bpm, glides| TempoChange {
        at: Ticks(at),
        bpm,
        glides,
    };
    let tempos = [
        tempo(0, bpm, true),
        tempo(9_000, (bpm * 1.6).min(390.0), false),
    ];
    TimeMap::new(&[signature], &tempos).unwrap()
}

/// Numbers that look random, the same every time.
struct Random(u32);

impl Random {
    fn below(&mut self, end: i64) -> i64 {
        self.0 += 1;
        mix(77, self.0) as i64 % end
    }
}

fn pattern(r: &mut Random, from: i64) -> Pattern {
    let round = 1 + r.below(3_000);
    let mut at: Vec<_> = (0..r.below(12)).map(|_| r.below(round + 200)).collect();
    at.sort();
    let note = |(i, at)| Note {
        at: Ticks(at),
        long: Ticks(1 + r.below(2_000)),
        key: r.below(128) as u8,
        velocity: i, // so that no two in it are the same
    };
    let notes: Vec<_> = (1..).zip(at).map(note).collect();
    Pattern {
        counts: Clock::Song,
        from: Ticks(from),
        to: Some(Ticks(from + 1 + r.below(6_000))),
        round: Ticks(round),
        into: Ticks(r.below(2) * r.below(4_000)),
        notes: notes.into(),
    }
}

/// Which note it is: its key and its velocity.
type Who = (u8, u8);

fn who(note: &Note) -> Who {
    (note.key, note.velocity)
}

/// The notes written on each tick from one to another, found by looking at every tick: the note, and where it ends.
fn written(patterns: &[Pattern], from: i64, to: i64) -> Vec<(i64, Who, i64)> {
    let mut all = vec![];
    for tick in from..to {
        for p in patterns {
            let end = p.to.unwrap().0;
            if !(p.from.0..end).contains(&tick) {
                continue;
            }
            let into = (tick - p.from.0 + p.into.0) % p.round.0;
            for note in p.notes.iter().filter(|n| n.at.0 == into) {
                let ends = (tick + note.long.0).min(tick - into + p.round.0).min(end);
                all.push((tick, who(note), ends));
            }
            // One that began before the pattern does, in the part that's cut away.
            if tick == p.from.0 {
                for note in p
                    .notes
                    .iter()
                    .filter(|n| n.at.0 < into && n.at.0 + n.long.0 > into)
                {
                    let ends = (note.at.0 + note.long.0).min(p.round.0) - into + tick;
                    all.push((tick, who(note), ends.min(end)));
                }
            }
        }
    }
    all.sort();
    all
}

/// What happens in a block with one plan alone.
fn play(score: &Score, place: &Place, time: &TimeMap, take: impl FnMut(Event)) {
    let scores = Scores {
        was: None,
        now: score,
        before: None,
        afresh: false,
    };
    let time = Both {
        was: time,
        now: time,
    };
    scores.block(&place.all_new(), time, RATE, take);
}

#[test]
fn every_note_begins_once_each_time_round_and_in_its_place() {
    let mut r = Random(0);
    let mut heard = 0;
    for song in 0..60 {
        let time = map(60.0 + r.below(200) as f64 + 0.37);
        let late = if song % 3 == 0 { 40_000 * 960 } else { 0 };
        let mut from = late + r.below(500);
        let mut patterns = vec![];
        for _ in 0..4 {
            let next = pattern(&mut r, from);
            from = next.to.unwrap().0 + r.below(2) * r.below(700);
            patterns.push(next);
        }
        let start = late + r.below(5_000);
        let back = start - r.below(300).min(start);
        let end = start + 100 + r.below(6_000);
        let round = (Ticks(back), Ticks(end));
        let start = Start {
            at: Ticks(start),
            round: Some(round),
        };
        let score = Score::new(patterns.clone()).unwrap();
        let course = Course::new(start, &time, RATE).unwrap();
        // What begins, on which sample, and when it's let go. And when the song goes back.
        let (mut begins, mut backs) = (vec![], vec![0]);
        for block in 0..6_000 {
            let first = block * BLOCK as i64;
            let place = course.block(first, &time);
            play(&score, &place, &time, |event| match event {
                Event::Turns(_) | Event::Afresh(_) => unreachable!("there is only one plan"),
                Event::Back(at) => backs.push(first + at as i64),
                Event::Begins(b) => {
                    assert!(b.sample < BLOCK);
                    let at = first + b.sample as i64;
                    begins.push((at, who(&b.note), first + b.ends, b.gone));
                }
            });
        }
        assert!(backs.len() > 1);
        for (i, back) in backs.windows(2).enumerate() {
            let from = if i == 0 { start.at } else { round.0 };
            let sample = |tick: i64| {
                let seconds = time.seconds(Ticks(tick)).0 - time.seconds(from).0;
                back[0] as f64 + seconds * RATE
            };
            let mut wanted = written(&patterns, from.0, end);
            // And those that are held already where it begins.
            for (tick, id, ends) in written(&patterns, late, from.0) {
                if ends > from.0 {
                    wanted.push((from.0, id, ends));
                    let _ = tick;
                }
            }
            wanted.sort();
            let mut found: Vec<_> = begins
                .iter()
                .filter(|b| (back[0]..back[1]).contains(&b.0))
                .collect();
            assert_eq!(found.len(), wanted.len(), "song {song}, time {i}");
            for (tick, id, ends) in wanted {
                let near = |a: i64, b: f64| (a as f64 - b).abs() <= 1.5;
                let place = found.iter().position(|(at, was, till, _)| {
                    *was == id && near(*at, sample(tick)) && near(*till, sample(ends))
                });
                found.remove(place.unwrap_or_else(|| panic!("song {song}: {id:?} at {tick}")));
                heard += 1;
            }
        }
    }
    assert!(heard > 2_000, "only {heard}");
}

#[test]
fn a_note_is_held_until_the_tick_it_ends_on() {
    let note = |key, at, long| Note {
        at: Ticks(at),
        long: Ticks(long),
        key,
        velocity: 100,
    };
    let score = Score::new(vec![Pattern {
        counts: Clock::Song,
        from: Ticks(0),
        to: None,
        round: Ticks(5_000),
        into: Ticks(0),
        notes: [note(1, 0, 100), note(2, 40, 10)].into(),
    }]);
    let score = score.unwrap();
    for (at, wanted) in [
        (1, vec![1]),
        (45, vec![1, 2]),
        (50, vec![1]),
        (99, vec![1]),
        (100, vec![]),
    ] {
        let mut held = vec![];
        score.sounding(Ticks(at), &mut |played| held.push(played.note.key));
        assert_eq!(held, wanted, "at {at}");
    }
}

#[test]
fn a_note_is_known_by_the_running_tick_it_was_written_on() {
    let note = |key, at, long| Note {
        at: Ticks(at),
        long: Ticks(long),
        key,
        velocity: 100,
    };
    let score = Score::new(vec![Pattern {
        counts: Clock::Song,
        from: Ticks(0),
        to: None,
        round: Ticks(50_000),
        into: Ticks(0),
        notes: [note(60, 50, 200), note(61, 150, 10)].into(),
    }]);
    // It starts at 120, plays to 300, and then goes round from 100. The first note is held all through where it goes back.
    let start = Start {
        at: Ticks(120),
        round: Some((Ticks(100), Ticks(300))),
    };
    let (score, time) = (score.unwrap(), map(120.0));
    let course = Course::new(start, &time, RATE).unwrap();
    let mut known = vec![];
    for block in 0..400 {
        let place = course.block(block * BLOCK as i64, &time);
        play(&score, &place, &time, |event| {
            if let Event::Begins(b) = event {
                known.push((b.note.key, b.written.at.0));
            }
        });
    }
    // 180 ticks are played before it first goes back, and then 200 each time round.
    let wants = [
        (60, -70),
        (61, 30),
        (60, 130),
        (61, 230),
        (60, 330),
        (61, 430),
    ];
    assert_eq!(known[..6], wants);
}

#[test]
fn a_mistake_in_the_notes_is_refused() {
    let note = Note {
        at: Ticks(0),
        long: Ticks(10),
        key: 60,
        velocity: 100,
    };
    let good = Pattern {
        counts: Clock::Song,
        from: Ticks(100),
        to: Some(Ticks(200)),
        round: Ticks(50),
        into: Ticks(0),
        notes: [note].into(),
    };
    let with = |notes: &[Note]| Pattern {
        notes: notes.into(),
        ..good.clone()
    };
    let later = Note {
        at: Ticks(9),
        ..note
    };
    assert!(Score::new(vec![with(&[note, later])]).is_ok());
    let (from, round, into) = (Ticks(199), Ticks(0), Ticks(-1));
    for (patterns, words) in [
        (
            vec![Pattern {
                to: Some(Ticks(100)),
                ..good.clone()
            }],
            "end before",
        ),
        (
            vec![
                good.clone(),
                Pattern {
                    from,
                    to: None,
                    ..good.clone()
                },
            ],
            "after the next",
        ),
        (
            vec![
                Pattern {
                    to: None,
                    ..good.clone()
                },
                Pattern {
                    from,
                    ..good.clone()
                },
            ],
            "after the next",
        ),
        (
            vec![Pattern {
                round,
                ..good.clone()
            }],
            "go round",
        ),
        (
            vec![Pattern {
                into,
                ..good.clone()
            }],
            "go round",
        ),
        (vec![with(&[later, note])], "aren't in order"),
        (
            vec![with(&[Note {
                long: Ticks(0),
                ..note
            }])],
            "can't be played",
        ),
        (vec![with(&[Note { key: 128, ..note }])], "can't be played"),
        (
            vec![with(&[Note {
                velocity: 0,
                ..note
            }])],
            "can't be played",
        ),
    ] {
        let said = Score::new(patterns).err().expect("it was allowed");
        assert!(said.contains(words), "{said}");
    }
}

#[test]
fn a_note_goes_on_through_a_cut_beside_a_shorter_one_with_its_key() {
    let note = |key, at, long| Note {
        at: Ticks(at),
        long: Ticks(long),
        key,
        velocity: 100,
    };
    // Both are written on the same tick, in either order. Only the long one gets to the cut.
    // The clip may have gone round twice before it gets here.
    for ([a, b], before) in [([300, 100], 0), ([100, 300], 0), ([300, 100], 2_000)] {
        let notes = [note(60, 0, 1_000), note(62, 50, a), note(62, 50, b)];
        let piece = |from, to| Pattern {
            counts: Clock::Song,
            from: Ticks(from),
            to: Some(Ticks(to)),
            round: Ticks(1_000),
            into: Ticks(before + from),
            notes: notes.into(),
        };
        let score = Score::new(vec![piece(0, 200), piece(200, 300), piece(300, 1_000)]).unwrap();
        let mut ends = vec![];
        score.begin(
            (Ticks(0), Ticks(1_000)),
            [Some(Ticks(0)), None],
            &mut |played| {
                ends.push((played.note.key, played.written.0, played.ends.0));
            },
        );
        ends.sort();
        assert_eq!(ends, [(60, 0, 1_000), (62, 50, 150), (62, 50, 350)]);
    }
}

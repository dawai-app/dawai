//! Turns a keep into the steps of one edit. The larger actions of #61 and #306 will do this.
use super::heard::{Placed, notes_of, timeline};
use super::keep::Answer;
use super::log::N;
use song::{Id, Kind, Records, Song, Step, Value};
use time::Ticks;

fn time(ticks: i64) -> Value {
    Value::Time(Ticks(ticks))
}

/// Which part of a clip that's cut in two keeps its id. The other is a copy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keeps {
    /// As agreed for #306.
    First,
    /// The one the song is in now, if it's in either.
    Playing(i64),
}

fn make(song: &mut Song, track: Id, name: &str, clip: Placed, notes: &[N], steps: &mut Vec<Step>) {
    let id = song.new_id(Kind::Clip);
    let fields = [
        ("in", track.into()),
        ("name", name.into()),
        ("loop", time(clip.long)),
        ("from", time(clip.into)),
        ("at", time(clip.at)),
        ("for", time(clip.much)),
    ];
    steps.push(Step::make(id, fields));
    for note in notes {
        let fields = [
            ("in", id.into()),
            ("at", time(note.at)),
            ("pitch", note.pitch.into()),
            ("len", time(note.len)),
            ("vel", note.vel.into()),
        ];
        steps.push(Step::make(song.new_id(Kind::Note), fields));
    }
}

/// `records` is what the answer was worked out on.
pub fn steps(song: &mut Song, records: &Records, answer: &Answer, keeps: Keeps) -> Vec<Step> {
    let mut steps = vec![];
    for (track, ranges) in &answer.over {
        for clip in timeline(records, *track) {
            let end = clip.at + clip.much;
            let mut left = vec![];
            let mut at = clip.at;
            for (from, to) in ranges.iter().filter(|(x, y)| *x < end && *y > clip.at) {
                if *from > at {
                    left.push((at, *from));
                }
                at = *to;
            }
            if at == clip.at && ranges.iter().all(|(x, y)| *x >= end || *y <= clip.at) {
                continue; // nothing goes over it
            }
            if at < end {
                left.push((at, end));
            }
            if left.is_empty() {
                steps.push(Step::Remove(clip.id));
                continue;
            }
            let here = |(x, y): &(i64, i64)| match keeps {
                Keeps::First => false,
                Keeps::Playing(now) => *x <= now && now < *y,
            };
            let stays = left.iter().position(here).unwrap_or(0);
            for (n, (x, y)) in left.into_iter().enumerate() {
                let part = Placed {
                    at: x,
                    much: y - x,
                    into: (clip.into + x - clip.at).rem_euclid(clip.long),
                    ..clip
                };
                if n == stays {
                    steps.push(Step::set(clip.id, "at", time(part.at)));
                    steps.push(Step::set(clip.id, "for", time(part.much)));
                    steps.push(Step::set(clip.id, "from", time(part.into)));
                } else {
                    let name = records.name(clip.id).unwrap_or("Clip");
                    let notes = notes_of(records, clip.id);
                    make(song, *track, name, part, &notes, &mut steps);
                }
            }
        }
    }
    for put in &answer.puts {
        let clip = Placed {
            id: put.from,
            at: put.at,
            much: put.much,
            long: put.long,
            into: put.into,
        };
        let name = records.name(put.from).unwrap_or("Kept");
        make(song, put.track, name, clip, &put.notes, &mut steps);
    }
    steps
}

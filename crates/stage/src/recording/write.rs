//! From what a hand did to points in a line: which stretch of the line each part of the time went into, and what goes there.
use super::Which;
use super::lines::Line;
use crate::Stage;
use crate::keep::{WITHIN, had_by_hand, part_of};
use crate::log::{Moves, SetBy};
use crate::taken::{Means, setting};
use song::{CurveOf, Id, MovedBars, Timed, few_points};
use time::Ticks;

/// One knob was written into one line for so long, and meanwhile the song went straight on or round the same bars.
#[derive(Clone, Debug)]
pub(super) struct Piece {
    pub which: Which,
    pub line: Line,
    pub moves: Moves,
    /// The running ticks: from, and the first that isn't in it any more.
    pub from: Ticks,
    pub until: Ticks,
    /// How many samples had been played when it began.
    pub sample: i64,
    /// Bars that were put into the sounding song or taken out of it since.
    pub bars: Vec<MovedBars>,
}

/// These running ticks go into the line from `at` on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Part {
    from: i64,
    to: i64,
    at: i64,
}

/// New points for a stretch of a line.
#[derive(Clone, Debug)]
pub(super) struct Stroke {
    pub which: Which,
    pub clip: Option<Id>,
    pub from: Ticks,
    pub until: Ticks,
    pub points: Vec<Timed>,
}

impl Stroke {
    pub fn of(&self) -> CurveOf {
        CurveOf {
            node: self.which.0,
            setting: self.which.1.clone(),
            clip: self.clip,
        }
    }
}

impl Piece {
    /// Where these running ticks of it go, the oldest first. If the line came round meanwhile, each place is in it once, and the
    /// last time round counts.
    fn parts(&self, (from, to): (i64, i64)) -> Vec<Part> {
        let mut all = vec![];
        match self.line.clip {
            Some((_, plays)) if plays.is_launched => {
                // What's older than its last time round is written over anyway.
                let from = from.max(to - plays.long);
                rounds((from, to, 0), (plays.zero, plays.long), &mut all);
            }
            clip => {
                for pass in self.moves.passes(from, to) {
                    match clip {
                        Some((_, plays)) => {
                            let from = pass.from.max(pass.to - plays.long);
                            let round = (plays.zero, plays.long);
                            rounds((from, pass.to, pass.apart), round, &mut all);
                        }
                        None => all.push(Part {
                            from: pass.from,
                            to: pass.to,
                            at: pass.from - pass.apart,
                        }),
                    }
                }
            }
        }
        the_last_counts(all)
    }
}

/// Cuts running ticks at each place where a clip begins again. The clip's clock is `apart` behind the running one.
fn rounds((from, to, apart): (i64, i64, i64), (zero, long): (i64, i64), all: &mut Vec<Part>) {
    let mut from = from;
    while from < to {
        let at = (from - apart - zero).rem_euclid(long);
        let end = to.min(from + long - at);
        all.push(Part { from, to: end, at });
        from = end;
    }
}

fn the_last_counts(all: Vec<Part>) -> Vec<Part> {
    let (mut left, mut taken) = (vec![], Vec::<(i64, i64)>::new());
    for part in all.into_iter().rev() {
        let mut free = vec![part];
        for (x, y) in &taken {
            let cut = |part: Part| {
                let long = part.to - part.from;
                let before = (x - part.at).clamp(0, long);
                let after = (y - part.at).clamp(0, long);
                let first = Part {
                    to: part.from + before,
                    ..part
                };
                let last = Part {
                    from: part.from + after,
                    at: part.at + after,
                    ..part
                };
                [first, last].into_iter().filter(|one| one.from < one.to)
            };
            free = free.into_iter().flat_map(cut).collect();
        }
        taken.push((part.at, part.at + part.to - part.from));
        left.extend(free.into_iter().rev());
    }
    left.reverse();
    left
}

/// Where a part is once these bars have moved: it can be cut in two there, and what was in bars that are gone is gone.
fn through(part: Part, bars: &MovedBars) -> Vec<Part> {
    let gone = (-bars.by.0).max(0);
    let long = part.to - part.from;
    let before = (bars.at.0 - part.at).clamp(0, long);
    let after = (bars.at.0 + gone - part.at).clamp(0, long);
    let first = Part {
        to: part.from + before,
        ..part
    };
    let last = Part {
        from: part.from + after,
        at: part.at + after + bars.by.0,
        ..part
    };
    let both = [first, last].into_iter();
    both.filter(|one| one.from < one.to).collect()
}

impl Stage {
    /// Whether this clip can have a line for a node, or the arrangement. A clip that's heard can be gone from the song, or the node on
    /// another track.
    pub(super) fn can_have_a_line(&self, node: Id, clip: Option<Id>) -> bool {
        let song = self.song.records();
        clip.is_none_or(|clip| {
            let track = song.get(clip).and_then(|clip| clip.owner());
            track.is_some() && track == song.track_of(node)
        })
    }

    /// What a piece puts into its line, by the song as it is with every edit: bars that still wait to be heard are in that already.
    pub(super) fn strokes(&self, piece: &Piece) -> Vec<Stroke> {
        let song = self.song.records();
        let (node, id) = &piece.which;
        let Some(of) = setting(song, *node, id).filter(|of| of.can_be_automated()) else {
            return vec![];
        };
        if !self.can_have_a_line(*node, piece.line.owner()) {
            return vec![];
        }
        let mut bars: Vec<&MovedBars> = vec![];
        if piece.line.clip.is_none() {
            let waiting = self.queue.iter().filter(|(_, item)| item.cue.is_none());
            let waiting = waiting.flat_map(|(number, _)| &self.change(*number).moved_bars);
            bars.extend(piece.bars.iter().chain(waiting));
        }
        let mut all = vec![];
        for was in self.was_set(*node, id) {
            // 90 % never becomes 90 dB.
            if was.by != SetBy::Hand || !was.means.is_like(Means::of(of)) {
                continue;
            }
            let x = was.from.max(piece.from).0;
            let y = was.until.map_or(piece.until, |to| to.min(piece.until)).0;
            if x >= y {
                continue;
            }
            let points = had_by_hand(song, &piece.which, of, was, (x, y));
            let mut parts = piece.parts((x, y));
            for bars in &bars {
                parts = parts
                    .into_iter()
                    .flat_map(|part| through(part, bars))
                    .collect();
            }
            for part in parts {
                let its = part_of(song, &piece.which, &points, (part.from - x, part.to - x));
                let its = few_points(of, &its, WITHIN).into_iter();
                all.push(Stroke {
                    which: piece.which.clone(),
                    clip: piece.line.owner(),
                    from: Ticks(part.at),
                    until: Ticks(part.at + part.to - part.from),
                    points: its
                        .map(|point| Timed {
                            at: Ticks(point.at.0 + part.at),
                            ..point
                        })
                        .collect(),
                });
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(from: i64, to: i64, at: i64) -> Part {
        Part { from, to, at }
    }

    #[test]
    fn each_place_is_written_once_and_the_last_time_counts() {
        // Taken at 10, round a clip of 40 from 0, and let go at 95.
        let mut all = vec![];
        rounds((10, 95, 0), (0, 40), &mut all);
        assert_eq!(all, [part(10, 40, 10), part(40, 80, 0), part(80, 95, 0)]);
        assert_eq!(the_last_counts(all), [part(55, 80, 15), part(80, 95, 0)]);
        // The middle of an older one is written over.
        let all = vec![part(0, 30, 0), part(50, 60, 10)];
        let left = [part(0, 10, 0), part(20, 30, 20), part(50, 60, 10)];
        assert_eq!(the_last_counts(all), left);
    }

    #[test]
    fn what_is_written_goes_along_with_its_music() {
        let bars = |at: i64, by: i64| MovedBars {
            at: Ticks(at),
            by: Ticks(by),
            bar: 1,
            bars: by.signum(),
        };
        let one = part(100, 130, 10);
        assert_eq!(
            through(one, &bars(20, 5)),
            [part(100, 110, 10), part(110, 130, 25)]
        );
        assert_eq!(
            through(one, &bars(20, -5)),
            [part(100, 110, 10), part(115, 130, 20)]
        );
        assert_eq!(through(one, &bars(10, 5)), [part(100, 130, 15)]);
        assert_eq!(through(one, &bars(0, -50)), []);
        assert_eq!(through(one, &bars(40, 5)), [one]);
    }
}

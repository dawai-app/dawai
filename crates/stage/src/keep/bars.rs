//! Which whole bars were heard, on the running clock, from the log.
use crate::log::Did;
use crate::{Stage, time_map};
use song::{Fact, Kind};
use std::collections::BTreeMap;
use std::sync::Arc;
use time::{BarBeat, Line, Ticks, TimeMap};

/// A stretch in which the song went straight on, by the same bars.
struct Piece {
    from: i64,
    to: i64,
    /// How much further the running clock is than the song.
    apart: i64,
    map: Arc<TimeMap>,
}

/// What was heard until some moment, as far back as that's known.
pub(super) struct Bars {
    /// The oldest first.
    pieces: Vec<Piece>,
    /// Whole bars, one right after the other, the newest first: from and to.
    pub whole: Vec<(i64, i64)>,
    /// There was at least a part of another before those, but it's too long ago.
    pub are_more: bool,
}

fn is_of_time(fact: &Fact) -> bool {
    matches!(fact.id().kind(), Kind::Tempo | Kind::Signature)
}

/// Walks back from now. What the clock went back over wasn't heard, so a stretch never goes past where a later one begins.
fn pieces(stage: &Stage, moment: Ticks, reach: i64) -> Vec<Piece> {
    // Only what bars go by: a copy of a whole song takes long.
    let (mut course, mut sound) = (stage.course_known(), stage.sound().only_the_bars());
    let mut to = moment.0.min(stage.now().running.0);
    let mut map = Arc::new(time_map(&sound));
    let mut pieces = vec![];
    let mut add = |course: &crate::Moves, map: &Arc<TimeMap>, from: i64, to: i64| {
        let passes = course.passes(from, to).into_iter().rev();
        pieces.extend(passes.map(|pass| Piece {
            from: pass.from,
            to: pass.to,
            apart: pass.apart,
            map: map.clone(),
        }));
    };
    for noted in stage.log_from_the_newest() {
        let from = noted.at.running.0.max(reach);
        add(&course, &map, from, to);
        to = to.min(from);
        if to <= reach {
            break;
        }
        for did in &noted.did {
            if let Did::Course { was, .. } = did {
                course = *was;
            }
        }
        let Some(facts) = noted.facts(stage) else {
            to = reach;
            break;
        };
        let facts = facts.into_iter().rev().filter(is_of_time);
        let facts: Vec<Fact> = facts.map(Fact::reversed).collect();
        if !facts.is_empty() {
            if sound.apply(facts).is_err() {
                to = reach;
                break;
            }
            map = Arc::new(time_map(&sound));
        }
    }
    add(&course, &map, reach, to);
    pieces.reverse();
    pieces
}

impl Bars {
    pub fn heard(stage: &Stage, moment: Ticks) -> Bars {
        let reach = stage.log_goes_back_to().0;
        let pieces = pieces(stage, moment, reach);
        // By where they end: where they begin, and since when the song had gone straight on.
        let mut ends: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
        let mut since = 0;
        for (n, piece) in pieces.iter().enumerate() {
            if n == 0 || pieces[n - 1].apart != piece.apart || pieces[n - 1].to != piece.from {
                since = piece.from;
            }
            let mut line = piece.map.next(Line::Bar, Ticks(piece.from - piece.apart)).0;
            while line + piece.apart <= piece.to {
                if line > 0 {
                    let bar = piece.map.bar_beat(Ticks(line - 1)).bar;
                    let start = piece.map.ticks_at_bar_beat(BarBeat { bar, beat: 1.0 });
                    let start = start.map_or(line, |start| start.0);
                    let known = ends.entry(line + piece.apart);
                    known.or_insert((start + piece.apart, since));
                }
                line = piece.map.next(Line::Bar, Ticks(line + 1)).0;
            }
        }
        let (mut whole, mut are_more) = (vec![], false);
        let is_whole = |(_, (start, since)): &(&i64, &(i64, i64))| start >= since;
        // The newest that's whole, and those right before it.
        let mut end = ends.iter().rev().find(is_whole).map(|(end, _)| *end);
        while let Some((start, since)) = end.and_then(|end| ends.get(&end)) {
            if start < since {
                are_more = *since == reach && reach > 0;
                break;
            }
            whole.push((*start, end.expect("it's in there")));
            end = Some(*start);
        }
        if end == Some(reach) {
            are_more = reach > 0;
        }
        Bars {
            pieces,
            whole,
            are_more,
        }
    }

    /// Where on the running clock these ticks of the song were last heard, if that was all of them and in one go.
    pub fn of_the_song(&self, from: Ticks, until: Ticks) -> Option<(i64, i64)> {
        let mut to = None;
        for (n, piece) in self.pieces.iter().enumerate().rev() {
            // The run that this piece is the end of, or in the middle of.
            let later = self.pieces.get(n + 1);
            let goes_on = later.is_some_and(|l| l.apart == piece.apart && l.from == piece.to);
            let end = match to {
                Some(end) if goes_on => end,
                _ => piece.to,
            };
            to = Some(end);
            let (a, b) = (from.0 + piece.apart, until.0 + piece.apart);
            if piece.from <= a && a < piece.to && b <= end {
                return Some((a, b));
            }
        }
        None
    }

    /// How many bars there are between these, by the bars they were heard in.
    pub fn count(&self, from: i64, to: i64) -> usize {
        let lines = self.pieces.iter().map(|piece| {
            // Those between the two ends, which are bar lines themselves.
            let (from, to) = (piece.from.max(from + 1), piece.to.min(to));
            let next = |at: i64| piece.map.next(Line::Bar, Ticks(at - piece.apart)).0 + piece.apart;
            let lines = std::iter::successors(Some(next(from)), |line| Some(next(line + 1)));
            lines.take_while(|line| *line < to).count()
        });
        lines.sum::<usize>() + 1
    }

    /// How much further the running clock was than the song all the time between these, if that stayed the same.
    pub fn apart(&self, from: i64, to: i64) -> Option<i64> {
        let mut all = self.pieces.iter().filter(|p| p.from < to && p.to > from);
        let first = all.next()?.apart;
        all.all(|piece| piece.apart == first).then_some(first)
    }
}

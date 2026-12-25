//! What a clip's curve comes to while the clip goes round, as a curve that doesn't go round. It's for a clip that has to be
//! written out, because its notes weren't the same in every round.
use super::NewCurve;
use crate::nodes::Scale;
use crate::{Hold, Records, Setting, Timed, Value, lookup};
use time::Ticks;

/// One round of a curve. Its points are in order, there's at least one, and some can be beyond the round's end.
struct Round<'a> {
    setting: &'a Setting,
    points: &'a [Timed],
}

impl Records {
    /// The points that do the same as this curve does from a tick of its round on, for so long, on ticks that count from there. On
    /// every tick it's the value that was there, but for the last digit where a line is cut. `None` if its node has no such setting.
    pub fn curve_written_out(
        &self,
        curve: &NewCurve,
        repeats: Ticks,
        from: Ticks,
        long: Ticks,
    ) -> Option<Vec<Timed>> {
        let setting = lookup::node(self, curve.node)?.setting(&curve.setting)?;
        let round = Round {
            setting,
            points: &curve.points,
        };
        let (from, until) = (from.0, from.0 + long.0);
        let mut all: Vec<Timed> = vec![];
        let mut began = 0;
        while began < until && !curve.points.is_empty() {
            let part = ((from - began).max(0), (until - began).min(repeats.0));
            let comes_again = began + repeats.0 < until;
            round.writes(part, comes_again, |at, value, line| {
                // One that only says that it stays as it is isn't needed.
                let stays = |last: &Timed| !last.line && !line && last.value == value;
                if !all.last().is_some_and(stays) {
                    let at = Ticks(began + at - from);
                    all.push(Timed { at, value, line });
                }
            });
            began += repeats.0;
        }
        Some(all)
    }
}

impl Round<'_> {
    fn value(&self, at: i64) -> Value {
        let next = self.points.partition_point(|point| point.at.0 <= at);
        let Some(from) = next.checked_sub(1).map(|n| &self.points[n]) else {
            return self.points[0].value.clone();
        };
        match self.points.get(next).filter(|_| from.line) {
            Some(to) => {
                let part = (at - from.at.0) as f64 / (to.at.0 - from.at.0) as f64;
                self.setting.between(&from.value, &to.value, part)
            }
            None => from.value.clone(),
        }
    }

    /// The points for a part of the round. `comes_again`: the next round follows right after it.
    fn writes(
        &self,
        (from, until): (i64, i64),
        comes_again: bool,
        mut put: impl FnMut(i64, Value, bool),
    ) {
        let mut at = from;
        let first = self.points.partition_point(|point| point.at.0 <= from);
        for next in first..=self.points.len() {
            if at >= until {
                return;
            }
            let goal = self.points.get(next);
            let end = goal.map_or(until, |goal| goal.at.0.min(until));
            let before = next.checked_sub(1).map(|n| &self.points[n]);
            let line = before.filter(|before| before.line && self.setting.scale != Scale::Never);
            match (line, goal) {
                (Some(before), Some(goal)) => {
                    // It can go on right into the next round, if that begins where it was going.
                    let arrives = goal.at.0 < until
                        || goal.at.0 == until && comes_again && goal.value == self.value(0);
                    let is_whole = arrives && before.at.0 == at;
                    if matches!(self.setting.holds, Hold::Whole { .. }) && !is_whole {
                        // A cut line would be on the way to another number, and pass the ones between at other times.
                        self.steps(at, end - 1, &mut put);
                    } else if arrives {
                        put(at, self.value(at), true);
                    } else {
                        // What comes next is a jump, so there's a point on the last tick before it.
                        put(at, self.value(at), end - 1 > at);
                        if end - 1 > at {
                            put(end - 1, self.value(end - 1), false);
                        }
                    }
                }
                _ => put(at, self.value(at), false),
            }
            at = end;
        }
    }

    /// Every whole number that a line comes to between two ticks, each on its tick.
    fn steps(&self, from: i64, last: i64, put: &mut impl FnMut(i64, Value, bool)) {
        let (mut at, mut value) = (from, self.value(from));
        let goal = self.value(last);
        put(at, value.clone(), false);
        while value != goal {
            let (mut same, mut other) = (at, last);
            while other - same > 1 {
                let middle = same + (other - same) / 2;
                match self.value(middle) == value {
                    true => same = middle,
                    false => other = middle,
                }
            }
            (at, value) = (other, self.value(other));
            put(at, value.clone(), false);
        }
    }
}

//! A few points from many values: what a knob did while it was recorded, or what was heard and is kept.
use crate::nodes::Scale;
use crate::value::rounded;
use crate::{Hold, Setting, Value};
use time::Ticks;

#[cfg(test)]
mod tests;

/// A value from one moment on. A list of these goes in, and a shorter one comes out: a curve's points, except for ids.
#[derive(Clone, Debug, PartialEq)]
pub struct Timed {
    pub at: Ticks,
    pub value: Value,
    /// Whether it goes in a line to the next one, however far off that is. If not it stays, and the next one is a jump.
    /// So a knob that rests and then moves has to say it stays, or the rest becomes a slow slide.
    pub line: bool,
}

/// The fewest points this finds that are never further from the values than `within`, at any tick. That's a share of
/// the setting's range along its scale: 0.01 of 20 Hz to 20 kHz is a tenth of an octave.
///
/// - The values are in order. Of two at one time, the later counts.
/// - They're rounded first, as the song keeps them, so the distance is between two things that can be stored.
/// - The first and the last are always there, exactly as given. No point is before, after, above or below them all.
/// - Jumps are where the values say so, and nothing else becomes one.
/// - Only numbers are ever a little off. A switch, a choice and a whole number are exact, and never a line.
pub fn few_points(setting: &Setting, values: &[Timed], within: f64) -> Vec<Timed> {
    let values = as_heard(setting, values);
    let Some(last) = values.len().checked_sub(1) else {
        return vec![];
    };
    let ys: Vec<_> = values.iter().map(|v| setting.share(&v.value)).collect();
    let there = || ys.iter().flatten().copied();
    let few = Few {
        lowest: there().fold(f64::INFINITY, f64::min),
        highest: there().fold(f64::NEG_INFINITY, f64::max),
        // A little less, so there's room for rounding a point.
        room: within * 0.99,
        within,
        ys,
        setting,
        values: &values,
    };
    let mut points = vec![values[0].clone()];
    let mut i = 0;
    while i < last {
        let from = &points[points.len() - 1].value;
        let (next, value) = if values[i].line {
            few.along(i, from)
        } else {
            let end = few.while_held(i, from);
            (end, values[end].value.clone())
        };
        points.push(Timed {
            value,
            ..values[next].clone()
        });
        i = next;
    }
    points
}

/// As the song would keep them, and with steps where a line has to go in steps.
fn as_heard(setting: &Setting, values: &[Timed]) -> Vec<Timed> {
    let mut kept: Vec<Timed> = Vec::with_capacity(values.len());
    for value in values {
        let mut value = value.clone();
        if let Value::Number(x) = &mut value.value {
            *x = rounded(*x);
        }
        kept.pop_if(|before| before.at >= value.at);
        kept.push(value);
    }
    if matches!(setting.holds, Hold::Number { .. }) {
        return kept;
    }
    let mut steps = Vec::with_capacity(kept.len());
    for (i, from) in kept.iter().enumerate() {
        let next = kept.get(i + 1).filter(|_| from.line);
        steps.push(Timed {
            line: false,
            ..from.clone()
        });
        if let Some(to) = next {
            steps_between(setting, from, to, &mut steps);
        }
    }
    steps
}

/// Each tick between these two at which a line that's always whole takes a step.
fn steps_between(setting: &Setting, from: &Timed, to: &Timed, steps: &mut Vec<Timed>) {
    let long = to.at.0 - from.at.0;
    let value = |tick| setting.between(&from.value, &to.value, tick as f64 / long as f64);
    let (mut tick, mut now) = (0, from.value.clone());
    while value(long - 1) != now {
        // It only ever goes one way, so the first tick with another value is found by halving.
        let mut other = long - 1;
        while other - tick > 1 {
            let middle = tick + (other - tick) / 2;
            if value(middle) == now {
                tick = middle;
            } else {
                other = middle;
            }
        }
        (tick, now) = (other, value(other));
        steps.push(Timed {
            at: Ticks(from.at.0 + tick),
            value: now.clone(),
            line: false,
        });
    }
}

struct Few<'a> {
    setting: &'a Setting,
    values: &'a [Timed],
    /// Where each value is in the setting's range, from 0 to 1. Nothing if it isn't a number.
    ys: Vec<Option<f64>>,
    lowest: f64,
    highest: f64,
    within: f64,
    room: f64,
}

impl Few<'_> {
    /// The value has stayed at `from` since the `i`th. Which one is the next that has to be a point.
    fn while_held(&self, i: usize, from: &Value) -> usize {
        let last = self.values.len() - 1;
        let y = self.setting.share(from);
        let near = |k: usize| match (y, self.ys[k]) {
            (Some(a), Some(b)) => (a - b).abs() <= self.within,
            _ => *from == self.values[k].value,
        };
        (i + 1..last)
            .find(|&k| self.values[k].line || !near(k))
            .unwrap_or(last)
    }

    /// How far one line can go from `from`, at the `i`th value, and what it goes to.
    ///
    /// Each value it passes leaves less room for how steep the line can be. Once there's none left, the line ends at the
    /// value before, as near to it as that room allows.
    fn along(&self, i: usize, from: &Value) -> (usize, Value) {
        let next = i + 1;
        let as_given = (next, self.values[next].value.clone());
        let Some(y) = self.setting.share(from) else {
            return as_given;
        };
        let last = self.values.len() - 1;
        let (mut least, mut most) = (f64::NEG_INFINITY, f64::INFINITY);
        let mut best = None;
        for k in next..=last {
            let Some(goal) = self.ys[k].filter(|_| self.values[k - 1].line) else {
                break;
            };
            let long = self.long(i, k);
            let steep = (goal - y) / long;
            // The very last value is kept as it is, so a line only ends there if it can hit it.
            let hits = least <= steep && steep <= most;
            // Room to spare must not take it above or below everything that was given.
            least = least.max(((goal - self.room).max(self.lowest) - y) / long);
            most = most.min(((goal + self.room).min(self.highest) - y) / long);
            if hits {
                best = Some((k, self.values[k].value.clone()));
            } else if least > most {
                break;
            } else if k < last {
                let to = y + steep.clamp(least, most) * long;
                best = Some((k, self.setting.at_share(to)));
            }
        }
        // Rounding what it goes to moves the line a little, so it's looked at as it will be kept.
        best.filter(|(k, to)| self.fits(i, from, *k, to))
            .unwrap_or(as_given)
    }

    /// Whether a line is near enough all the way. Between two values the distance changes evenly, so it's only ever
    /// largest at one of them.
    fn fits(&self, i: usize, from: &Value, end: usize, to: &Value) -> bool {
        let share = |value| self.setting.share(value);
        let (Some(a), Some(b)) = (share(from), share(to)) else {
            return false;
        };
        let all = self.long(i, end);
        (i + 1..=end).all(|k| {
            let y = a + (b - a) * self.long(i, k) / all;
            self.ys[k].is_some_and(|goal| (y - goal).abs() <= self.within)
        })
    }

    fn long(&self, from: usize, to: usize) -> f64 {
        (self.values[to].at.0 - self.values[from].at.0) as f64
    }
}

impl Setting {
    /// The value partway from one to another along this setting's scale, from 0 to 1: what a line in a curve comes to
    /// there. What can only be set stays as it was until the end.
    pub fn between(&self, from: &Value, to: &Value, part: f64) -> Value {
        if part >= 1.0 {
            return to.clone();
        }
        if part <= 0.0 || self.scale == Scale::Never {
            return from.clone();
        }
        let along = |a, b| {
            let (a, b) = (self.scale.place(a), self.scale.place(b));
            self.scale.back(a + (b - a) * part)
        };
        match (from, to) {
            (Value::Number(a), Value::Number(b)) => Value::Number(rounded(along(*a, *b))),
            (Value::Whole(a), Value::Whole(b)) => {
                Value::Whole(along(*a as f64, *b as f64).round() as i64)
            }
            _ => from.clone(),
        }
    }

    /// Where a number is in the setting's range, from 0 to 1 along its scale.
    pub fn share(&self, value: &Value) -> Option<f64> {
        let (low, high) = self.ends()?;
        Some((self.scale.place(value.number()?) - low) / (high - low))
    }

    fn at_share(&self, share: f64) -> Value {
        let (low, high) = self.ends().expect("only a number has a share");
        Value::Number(rounded(self.scale.back(low + (high - low) * share)))
    }

    /// The ends of its range on its scale, if there's anything between them.
    fn ends(&self) -> Option<(f64, f64)> {
        let Hold::Number { low, high } = self.holds else {
            return None;
        };
        let (low, high) = (self.scale.place(low), self.scale.place(high));
        (low < high).then_some((low, high))
    }
}

impl Scale {
    fn place(self, x: f64) -> f64 {
        if self == Scale::ByTimes { x.log2() } else { x }
    }

    fn back(self, x: f64) -> f64 {
        if self == Scale::ByTimes { x.exp2() } else { x }
    }
}

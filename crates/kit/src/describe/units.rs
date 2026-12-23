//! The table of units: how each is written, moved by a cable, and scaled.
use crate::{ToWide, Wide};

/// What a setting is measured in. That says everything about how it behaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Hz,
    Semitones,
    Db,
    Level,
    Percent,
    Ms,
    /// Always quarter notes.
    Beats,
    Ratio,
    Count,
    /// A note's number. 60 is C4.
    Pitch,
    Choice,
    Switch,
    Sample,
    /// Only in a list.
    Text,
}

/// How a value is moved. Knobs, ramps, automation's straight lines and cables all follow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moves {
    /// An octave is as far low down as high up.
    BySemitones,
    /// Twice as long is as far as half as long.
    ByTimes,
    Evenly,
    /// It can only be set.
    Never,
}

impl Unit {
    pub const fn moves(self) -> Moves {
        match self {
            Unit::Hz => Moves::BySemitones,
            Unit::Ms | Unit::Beats | Unit::Ratio => Moves::ByTimes,
            Unit::Semitones | Unit::Db | Unit::Level | Unit::Percent | Unit::Count => Moves::Evenly,
            Unit::Pitch | Unit::Choice | Unit::Switch | Unit::Sample | Unit::Text => Moves::Never,
        }
    }

    /// Only whole numbers.
    pub(super) const fn whole(self) -> bool {
        matches!(
            self,
            Unit::Count | Unit::Pitch | Unit::Choice | Unit::Switch
        )
    }

    /// Where a value sits on the scale it's moved along: in semitones, in doublings, or as it is.
    fn to_scale(self, x: f32) -> f32 {
        match self.moves() {
            Moves::BySemitones => 12.0 * x.log2(),
            Moves::ByTimes => x.log2(),
            Moves::Evenly | Moves::Never => x,
        }
    }

    /// And from there back to the value.
    fn back<const V: usize>(self, x: Wide<V>) -> Wide<V> {
        match self.moves() {
            Moves::BySemitones => (x / 12.0).pow2(),
            Moves::ByTimes => x.pow2(),
            Moves::Evenly | Moves::Never => x,
        }
    }

    /// A value in words, such as "1.2 kHz". A recording or some text has no number to write.
    pub fn written(self, x: f32) -> String {
        let n = digits(x as f64);
        match self {
            Unit::Hz if n >= 1000.0 => format!("{} kHz", digits(n / 1000.0)),
            Unit::Hz => format!("{n} Hz"),
            Unit::Semitones => format!("{} st", signed(x)),
            Unit::Db | Unit::Level => format!("{n} dB"),
            Unit::Percent => format!("{n} %"),
            Unit::Ms if n >= 1000.0 => format!("{} s", digits(n / 1000.0)),
            Unit::Ms => format!("{n} ms"),
            Unit::Beats if n == 1.0 => "1 beat".into(),
            Unit::Beats => format!("{n} beats"),
            Unit::Ratio => format!("{n}:1"),
            Unit::Pitch => {
                const NAMES: [&str; 12] = [
                    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
                ];
                let note = x.round() as i32;
                format!(
                    "{}{}",
                    NAMES[note.rem_euclid(12) as usize],
                    note.div_euclid(12) - 1
                )
            }
            Unit::Count | Unit::Choice | Unit::Switch => n.to_string(),
            Unit::Sample | Unit::Text => String::new(),
        }
    }
}

/// Six significant digits, as songs keep, so what's shown is what's stored. It also hides that 0.1 isn't quite 0.1.
fn digits(x: f64) -> f64 {
    let x = format!("{x:.5e}").parse().unwrap_or(x);
    if x == 0.0 { 0.0 } else { x } // never "-0"
}

fn signed(x: f32) -> String {
    let x = digits(x as f64);
    if x > 0.0 {
        format!("+{x}")
    } else {
        x.to_string()
    }
}

/// One setting, or one number that a node shows. Every number is in its real unit.
#[derive(Debug)]
pub struct Setting {
    pub id: &'static str,
    pub unit: Unit,
    pub lowest: f32,
    pub highest: f32,
    pub start: f32,
    /// The names to choose from. A choice's value is its place in here. A switch has "off" and "on".
    pub choices: &'static [&'static str],
    /// A sound can move it.
    pub fast: bool,
    pub help: &'static str,
}

impl Setting {
    /// A value in words: "1.2 kHz", "off", "Sine".
    pub fn written(&self, x: f32) -> String {
        if self.unit == Unit::Level && x <= self.lowest {
            return "off".into();
        }
        match self.choices.get(x as usize) {
            Some(name) => name.to_string(),
            None => self.unit.written(x),
        }
    }

    /// What's wrong with setting it to this, in words that stand alone.
    pub fn check(&self, x: f32) -> Result<(), String> {
        let id = self.id;
        if matches!(self.unit, Unit::Sample | Unit::Text) {
            return Err(format!("{id} isn't a number"));
        }
        let inside = (self.lowest..=self.highest).contains(&x);
        if inside && (!self.unit.whole() || x.fract() == 0.0) {
            return Ok(());
        }
        if !self.choices.is_empty() {
            return Err(format!(
                "{id} is one of {}, counted from 0, not {x}",
                self.choices.join(", ")
            ));
        }
        if inside {
            return Err(format!("{id} is a whole number, not {x}"));
        }
        let [lowest, highest] = [self.lowest, self.highest].map(|x| self.written(x));
        Err(format!(
            "{id} goes from {lowest} to {highest}, not {}",
            self.unit.written(x)
        ))
    }

    /// Where a panel draws it from: 0 if its range crosses 0, otherwise nothing.
    pub fn centre(&self) -> Option<f32> {
        (self.unit.moves() != Moves::Never && self.lowest < 0.0 && self.highest > 0.0)
            .then_some(0.0)
    }

    /// Turns a cable's amount, as it's written in a song (7 for "+7 st", 2 for "x2"), into how far it moves this along
    /// its scale when the control gives 1. Nothing if it can't be moved, or if a "times" isn't above 0.
    pub fn amount(&self, written: f32) -> Option<f32> {
        match self.unit.moves() {
            Moves::Never => None,
            Moves::ByTimes => (written > 0.0).then(|| written.log2()),
            Moves::BySemitones | Moves::Evenly => Some(written),
        }
    }

    /// A cable's amount in words: "+7 st", "x2". Nothing if this can't be moved.
    pub fn amount_written(&self, amount: f32) -> Option<String> {
        let x = signed(amount);
        Some(match self.unit {
            Unit::Hz | Unit::Semitones => format!("{x} st"),
            Unit::Db | Unit::Level => format!("{x} dB"),
            Unit::Percent => format!("{x} %"),
            Unit::Count => x,
            Unit::Ms | Unit::Beats | Unit::Ratio => format!("x{}", digits(amount as f64)),
            Unit::Pitch | Unit::Choice | Unit::Switch | Unit::Sample | Unit::Text => return None,
        })
    }

    /// Where it ends up with everything that moves it added in. `by` is each control's value times its
    /// [`amount`](Self::amount), all added up. It stays in range. With nothing to add, it's exactly as it was set.
    pub fn moved<const V: usize>(&self, set: impl ToWide<V>, by: Wide<V>) -> Wide<V> {
        let set = set.wide();
        if self.unit.moves() == Moves::Never || by == Wide::ZERO {
            return set;
        }
        let to = self.unit.back(set.map(|x| self.unit.to_scale(x)) + by);
        let to = Wide(std::array::from_fn(|v| {
            if by.0[v] == 0.0 { set.0[v] } else { to.0[v] }
        }));
        let to = to.max(self.lowest).min(self.highest);
        if self.unit.whole() {
            to.map(f32::round)
        } else {
            to
        }
    }

    /// Part of the way from one value to another, from 0 to 1: a ramp, or a straight line in automation. What can only
    /// be set changes at the end.
    pub fn between(&self, from: f32, to: f32, part: f32) -> f32 {
        if part >= 1.0 {
            return to;
        }
        if part <= 0.0 || self.unit.moves() == Moves::Never {
            return from;
        }
        let (a, b) = (self.unit.to_scale(from), self.unit.to_scale(to));
        let x = self.unit.back(Wide([a + (b - a) * part])).0[0];
        if self.unit.whole() { x.round() } else { x }
    }

    /// Where a knob points for this value, from 0 to 1.
    pub fn place(&self, x: f32) -> f32 {
        let [x, lowest, highest] = [x, self.lowest, self.highest].map(|x| self.unit.to_scale(x));
        if highest > lowest {
            ((x - lowest) / (highest - lowest)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The value a knob means when it points here.
    pub fn at_place(&self, place: f32) -> f32 {
        if self.unit.moves() == Moves::Never {
            return (self.lowest + (self.highest - self.lowest) * place.clamp(0.0, 1.0)).round();
        }
        self.between(self.lowest, self.highest, place)
    }
}

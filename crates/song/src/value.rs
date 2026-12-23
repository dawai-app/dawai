use crate::Id;
use std::fmt;
use std::sync::Arc;
use time::Ticks;

/// What one field holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Time(Ticks),
    /// A count, a pitch or a seed. Never rounded.
    Whole(i64),
    /// A setting, an amount or a curve's value.
    Number(f64),
    /// Words, or one of a list of choices.
    Text(Arc<str>),
    Switch(bool),
    /// Another record.
    Id(Id),
}

impl Value {
    pub fn id(&self) -> Option<Id> {
        if let Value::Id(id) = self {
            Some(*id)
        } else {
            None
        }
    }

    pub fn text(&self) -> Option<&str> {
        if let Value::Text(text) = self {
            Some(text)
        } else {
            None
        }
    }

    pub fn time(&self) -> Option<Ticks> {
        if let Value::Time(ticks) = self {
            Some(*ticks)
        } else {
            None
        }
    }

    pub fn whole(&self) -> Option<i64> {
        if let Value::Whole(n) = self {
            Some(*n)
        } else {
            None
        }
    }

    pub fn number(&self) -> Option<f64> {
        if let Value::Number(x) = self {
            Some(*x)
        } else {
            None
        }
    }

    pub fn switch(&self) -> Option<bool> {
        if let Value::Switch(on) = self {
            Some(*on)
        } else {
            None
        }
    }
}

/// As a person reads it. A time is in quarter notes.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Time(ticks) => write!(f, "{}", (ticks.quarters() * 1000.0).round() / 1000.0),
            Value::Whole(n) => write!(f, "{n}"),
            Value::Number(x) => write!(f, "{x}"),
            Value::Text(text) if text.chars().count() > 40 => {
                let start: String = text.chars().take(40).collect();
                write!(f, "\"{}…\"", start.escape_debug())
            }
            Value::Text(text) => write!(f, "\"{}\"", text.escape_debug()),
            Value::Switch(on) => f.write_str(if *on { "on" } else { "off" }),
            Value::Id(id) => write!(f, "{id}"),
        }
    }
}

macro_rules! from {
    ($($from:ty => $to:expr;)*) => { $(
        impl From<$from> for Value {
            fn from(x: $from) -> Value { $to(x.into()) }
        }
    )* };
}
from! {
    Ticks => Value::Time;
    i64 => Value::Whole;
    f64 => Value::Number;
    &str => Value::Text;
    String => Value::Text;
    bool => Value::Switch;
    Id => Value::Id;
}

/// Six significant digits, so what's shown is what's stored. Rounding twice changes nothing.
pub(crate) fn rounded(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0; // also for -0, which would print differently
    }
    if !x.is_finite() {
        return x;
    }
    let digits = 5 - x.abs().log10().floor() as i32;
    // Up to 10^22 a power of ten is exact, so one step from a whole number gives the number nearest
    // to those digits.
    match digits {
        0..=22 => (x * 10f64.powi(digits)).round() / 10f64.powi(digits),
        -9..=-1 => (x / 10f64.powi(-digits)).round() * 10f64.powi(-digits),
        _ => format!("{x:.5e}").parse().unwrap_or(x),
    }
}

/// The name of a field: `at`, or `set.cutoff` for a setting.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Field {
    pub(crate) setting: bool,
    pub(crate) name: &'static str,
}

impl Field {
    pub(crate) const fn own(name: &'static str) -> Field {
        Field {
            setting: false,
            name,
        }
    }

    pub(crate) const fn setting(name: &'static str) -> Field {
        Field {
            setting: true,
            name,
        }
    }

    pub(crate) fn is(self, text: &str) -> bool {
        match text.strip_prefix("set.") {
            Some(name) => self.setting && self.name == name,
            None => !self.setting && self.name == text,
        }
    }
}

impl fmt::Display for Field {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{}", if self.setting { "set." } else { "" }, self.name)
    }
}

impl fmt::Debug for Field {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_six_digits() {
        for (from, to) in [
            (800.0, 800.0),
            (1234.5678, 1234.57),
            (0.1 + 0.2, 0.3),
            (-0.000123456789, -0.000123457),
            (999999.7, 1000000.0),
            (12345678.0, 12345700.0),
            (1.0 / 3.0, 0.333333),
            (1e-30 / 3.0, 3.33333e-31),
            (2e40 / 3.0, 6.66667e39),
        ] {
            assert_eq!(rounded(from), to);
        }
        assert!(rounded(-0.0).is_sign_positive());
    }

    #[test]
    fn rounding_is_close_short_and_settles_at_once() {
        let mut dice = crate::random::Dice::new(1);
        for _ in 0..100_000 {
            let size = 10f64.powi(dice.whole(-25, 15) as i32);
            let x = dice.whole(-1_000_000_000, 1_000_000_000) as f64 * size;
            let y = rounded(x);
            assert_eq!(rounded(y), y, "{x}");
            assert!((x - y).abs() <= x.abs() * 5.000001e-6, "{x} became {y}");
            // Written with six digits, it's exactly the same number.
            let read: f64 = format!("{y:.5e}").parse().unwrap();
            assert_eq!(read, y, "{x} became {y}");
        }
    }
}

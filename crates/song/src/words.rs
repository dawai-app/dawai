//! What a person or an agent reads about how to fix a value.
use crate::{Hold, LONGEST, MODES, Value};
use std::fmt::Display;
use time::Ticks;

/// How to fix a value that isn't allowed.
pub(crate) fn may_be(hold: Hold) -> String {
    let longest = Value::Time(Ticks(LONGEST));
    match hold {
        Hold::Time { from: 0 } => format!("It's a time, from 0 to {longest}"),
        Hold::Time { .. } => format!("It's a length of time, above 0 and up to {longest}"),
        Hold::Whole { low, high } => format!("It can be a whole number from {low} to {high}"),
        Hold::OneOf(all) => one_of(all.iter()),
        Hold::Number { low, high } => format!("It can be a number from {low} to {high}"),
        Hold::Order => "It can be any number".into(),
        Hold::Text { longest, lines } => {
            let lines = if lines { "" } else { ", on one line" };
            format!("It's text of up to {longest} characters{lines}")
        }
        Hold::File => {
            "It's a file's name, not a path: letters, numbers, dashes, underscores and dots".into()
        }
        Hold::Choice(all) => one_of(all.iter()),
        Hold::Switch => "It can be on or off".into(),
        Hold::Recording => "It can be a sample, or a slice of one".into(),
        Hold::Key => format!(
            "It's a note and a mode, such as F minor. The modes are {}",
            MODES.join(", ")
        ),
        Hold::Own => "It can only be on, or left out".into(),
        Hold::Off => "It can only be off, or left out".into(),
        Hold::Names(kinds) | Hold::NamesHolder(kinds) => {
            let kinds: Vec<_> = kinds.iter().map(|k| k.with_article()).collect();
            format!("It can be {}", kinds.join(" or "))
        }
        _ => "It's a name, as text".into(),
    }
}

pub(crate) fn one_of<T: Display>(names: impl Iterator<Item = T>) -> String {
    let names: Vec<_> = names.map(|n| n.to_string()).collect();
    match &names[..] {
        [] => "Leave it out: there's nothing to choose from".into(),
        [one] => format!("It can only be {one}"),
        all => format!("It can be one of: {}", all.join(", ")),
    }
}

//! What `node!` uses to make and check a description, while building.
use super::units::{Moves, Unit};

pub trait Choices: Copy {
    const NAMES: &'static [&'static str];
    fn at(place: f32) -> Self;
}

pub fn next<'g, T>(given: &mut std::slice::Iter<'g, T>) -> &'g T {
    given
        .next()
        .expect("the engine gave fewer values than the description has")
}

pub enum Problem {
    None,
    Backwards,
    FromZero,
    StartOutside,
    NotWhole,
    NoRange,
}

/// What's wrong with a setting's range.
pub const fn problem(unit: Unit, range: &std::ops::Range<f32>, start: f32) -> Problem {
    const fn is_whole(x: f32) -> bool {
        x as i32 as f32 == x
    }
    if matches!(unit, Unit::Switch | Unit::Sample | Unit::Text) {
        Problem::NoRange
    } else if range.start >= range.end {
        Problem::Backwards
    } else if range.start <= 0.0 && matches!(unit.moves(), Moves::BySemitones | Moves::ByTimes) {
        Problem::FromZero
    } else if start < range.start || start > range.end {
        Problem::StartOutside
    } else if unit.whole() && !(is_whole(range.start) && is_whole(range.end) && is_whole(start)) {
        Problem::NotWhole
    } else {
        Problem::None
    }
}

pub const fn good_id(id: &str) -> bool {
    let id = id.as_bytes();
    let mut i = 0;
    while i < id.len() {
        if !(id[i].is_ascii_lowercase() || i > 0 && (id[i].is_ascii_digit() || id[i] == b'_')) {
            return false;
        }
        i += 1;
    }
    !id.is_empty()
}
